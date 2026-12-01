//! AirDrop-style transfers with the iPhone using the open LocalSend protocol (v2).
//! The iPhone runs the free LocalSend app; this PC appears in its device list.
//!
//! * discovery: UDP multicast 224.0.0.167:53317
//! * receiving: a tiny HTTP server on TCP 53317 (we announce protocol "http")
//! * sending:   curl.exe (ships with Windows) to the phone's HTTPS endpoint (self-signed cert)
//!
//! Spec: https://github.com/localsend/protocol

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::{json, Value};

use crate::config::Iphone as Cfg;
use crate::live::{self, Shared};
use crate::util;

const PORT: u16 = 53317;
const MCAST: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);

#[derive(Clone, Debug, Default)]
pub struct Peer {
    pub alias: String,
    pub ip: String,
    pub port: u16,
    pub protocol: String,
    pub device_type: String,
    pub fingerprint: String,
    pub seen: i64,
}

struct Ctx {
    cfg: Mutex<Cfg>,
    fingerprint: String,
    live: Shared,
    sessions: Mutex<HashMap<String, Session>>,
}

struct Session {
    sender: String,
    files: HashMap<String, (String, String)>, // fileId -> (token, fileName)
}

static CTX: OnceLock<Ctx> = OnceLock::new();

fn our_info(c: &Ctx, announce: Option<bool>) -> Value {
    let cfg = c.cfg.lock().unwrap();
    let mut v = json!({
        "alias": cfg.pc_name,
        "version": "2.1",
        "deviceModel": "Windows",
        "deviceType": "desktop",
        "fingerprint": c.fingerprint,
        "port": PORT,
        "protocol": "http",
        "download": false,
    });
    if let Some(a) = announce {
        v["announce"] = json!(a);
    }
    v
}

fn random_id() -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(format!("{:?}{}", std::time::SystemTime::now(), std::process::id()).as_bytes());
    h.update(format!("{:p}", &h).as_bytes());
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

pub fn new_fingerprint() -> String {
    random_id()
}

pub fn update_config(cfg: &Cfg) {
    if let Some(c) = CTX.get() {
        *c.cfg.lock().unwrap() = cfg.clone();
    }
}

pub fn start(cfg: &Cfg, fingerprint: String, live: Shared) {
    if CTX.get().is_some() {
        return;
    }
    let _ = CTX.set(Ctx {
        cfg: Mutex::new(cfg.clone()),
        fingerprint,
        live,
        sessions: Mutex::new(HashMap::new()),
    });
    std::thread::spawn(udp_loop);
    std::thread::spawn(tcp_loop);
}

fn upsert_peer(v: &Value, ip: String) {
    let Some(c) = CTX.get() else { return };
    let fp = v["fingerprint"].as_str().unwrap_or_default().to_string();
    if fp.is_empty() || fp == c.fingerprint {
        return;
    }
    let peer = Peer {
        alias: v["alias"].as_str().unwrap_or("Device").to_string(),
        ip,
        port: v["port"].as_u64().unwrap_or(PORT as u64) as u16,
        protocol: v["protocol"].as_str().unwrap_or("https").to_string(),
        device_type: v["deviceType"].as_str().unwrap_or("").to_string(),
        fingerprint: fp,
        seen: util::now_unix(),
    };
    let mut l = c.live.lock().unwrap();
    l.peers.retain(|p| p.fingerprint != peer.fingerprint);
    l.peers.push(peer);
    drop(l);
    live::redraw();
}

fn udp_loop() {
    let Some(c) = CTX.get() else { return };
    let sock = (|| -> std::io::Result<UdpSocket> {
        use socket2::{Domain, Protocol, Socket, Type};
        let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        s.set_reuse_address(true)?;
        s.bind(&SocketAddr::from(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT)).into())?;
        s.join_multicast_v4(&MCAST, &Ipv4Addr::UNSPECIFIED)?;
        Ok(s.into())
    })();
    let sock = match sock {
        Ok(s) => s,
        Err(e) => {
            crate::logf!("localsend udp: {e}");
            return;
        }
    };
    announce();
    let mut buf = [0u8; 4096];
    loop {
        let Ok((n, from)) = sock.recv_from(&mut buf) else {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        let Ok(v) = serde_json::from_slice::<Value>(&buf[..n]) else { continue };
        if v["fingerprint"].as_str() == Some(c.fingerprint.as_str()) {
            continue;
        }
        upsert_peer(&v, from.ip().to_string());
        if v["announce"].as_bool().unwrap_or(false) {
            let reply = our_info(c, Some(false)).to_string();
            let _ = sock.send_to(reply.as_bytes(), SocketAddrV4::new(MCAST, PORT));
        }
    }
}

/// Shout "I'm here" so open LocalSend apps answer (and list this PC).
pub fn announce() {
    let Some(c) = CTX.get() else { return };
    if let Ok(s) = UdpSocket::bind("0.0.0.0:0") {
        let msg = our_info(c, Some(true)).to_string();
        let _ = s.send_to(msg.as_bytes(), SocketAddrV4::new(MCAST, PORT));
    }
}

fn tcp_loop() {
    let listener = match TcpListener::bind(("0.0.0.0", PORT)) {
        Ok(l) => l,
        Err(e) => {
            crate::logf!("localsend tcp: {e}");
            return;
        }
    };
    for stream in listener.incoming().flatten() {
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
            if let Err(e) = handle(stream) {
                crate::logf!("localsend http: {e}");
            }
        });
    }
}

fn respond(s: &mut TcpStream, code: u16, body: &str) -> std::io::Result<()> {
    let reason = match code {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Error",
    };
    write!(
        s,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn query(q: &str) -> HashMap<String, String> {
    q.split('&')
        .filter_map(|kv| {
            let mut it = kv.splitn(2, '=');
            Some((it.next()?.to_string(), pct_decode(it.next().unwrap_or(""))))
        })
        .collect()
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into()
}

fn pct_encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// Body reader honouring Content-Length or chunked encoding.
fn body_reader<'a>(r: &'a mut BufReader<TcpStream>, headers: &HashMap<String, String>) -> Box<dyn Read + 'a> {
    if headers.get("transfer-encoding").map(|v| v.contains("chunked")).unwrap_or(false) {
        Box::new(Chunked { r, left: 0, done: false })
    } else {
        let len = headers.get("content-length").and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
        Box::new(r.take(len))
    }
}

struct Chunked<'a> {
    r: &'a mut BufReader<TcpStream>,
    left: usize,
    done: bool,
}

impl Read for Chunked<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.done {
            return Ok(0);
        }
        if self.left == 0 {
            let mut line = String::new();
            self.r.read_line(&mut line)?;
            if line.trim().is_empty() {
                line.clear();
                self.r.read_line(&mut line)?;
            }
            let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or("0"), 16).unwrap_or(0);
            if size == 0 {
                self.done = true;
                return Ok(0);
            }
            self.left = size;
        }
        let n = buf.len().min(self.left);
        let got = self.r.read(&mut buf[..n])?;
        self.left -= got;
        Ok(got)
    }
}

fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let clean: String = base.chars().map(|c| if "<>:\"|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    let clean = clean.trim().trim_start_matches('.').to_string();
    if clean.is_empty() { "file".into() } else { clean }
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = Path::new(name).extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    (1..1000).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|p| !p.exists()).unwrap_or(p)
}

fn shown_name(cfg: &Cfg) -> String {
    if cfg.display_name.trim().is_empty() { "iPhone".into() } else { cfg.display_name.clone() }
}

fn set_event(text: String) {
    if let Some(c) = CTX.get() {
        let mut l = c.live.lock().unwrap();
        l.phone_event = text;
        if let Ok(cfg) = c.cfg.lock() {
            let after = l.recent_cleared_at;
            l.recent_photos = util::newest_images_after(Path::new(&util::expand(&cfg.receive_folder)), 4, after);
        }
    }
    live::redraw();
}

fn handle(stream: TcpStream) -> std::io::Result<()> {
    let Some(c) = CTX.get() else { return Ok(()) };
    let peer_ip = stream.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let mut out = stream.try_clone()?;
    let mut r = BufReader::new(stream);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let (path, q) = target.split_once('?').unwrap_or((&target, ""));
    let q = query(q);
    let read_json = |r: &mut BufReader<TcpStream>| -> Value {
        let mut s = String::new();
        let _ = body_reader(r, &headers).take(1 << 20).read_to_string(&mut s);
        serde_json::from_str(&s).unwrap_or(Value::Null)
    };

    match (method.as_str(), path.trim_end_matches('/')) {
        ("GET", "/api/localsend/v2/info") | ("GET", "/api/localsend/v1/info") => {
            respond(&mut out, 200, &our_info(c, None).to_string())
        }
        ("POST", "/api/localsend/v2/register") | ("POST", "/api/localsend/v1/register") => {
            let v = read_json(&mut r);
            upsert_peer(&v, peer_ip);
            respond(&mut out, 200, &our_info(c, None).to_string())
        }
        ("POST", "/api/localsend/v2/prepare-upload") => {
            let v = read_json(&mut r);
            let sender = v["info"]["alias"].as_str().unwrap_or("Device").to_string();
            upsert_peer(&v["info"], peer_ip);
            let cfg = c.cfg.lock().unwrap().clone();
            if cfg.only_from_phone && !cfg.phone_alias.is_empty() && !sender.eq_ignore_ascii_case(&cfg.phone_alias) {
                return respond(&mut out, 403, "{}");
            }
            let files = v["files"].as_object().cloned().unwrap_or_default();
            // Text-only message: copy it, no transfer needed.
            let texts: Vec<String> = files
                .values()
                .filter(|f| f["fileType"].as_str().unwrap_or("").starts_with("text/") && f["preview"].is_string())
                .map(|f| f["preview"].as_str().unwrap_or("").to_string())
                .collect();
            if !files.is_empty() && texts.len() == files.len() {
                let text = texts.join("\n");
                if cfg.text_to_clipboard {
                    crate::clipboard::set_text(&text);
                    set_event(format!("Text from {} copied to clipboard", shown_name(&cfg)));
                } else {
                    set_event(format!("Text: {}", text.chars().take(60).collect::<String>()));
                }
                return respond(&mut out, 204, "");
            }
            let session_id = random_id();
            let mut tokens = serde_json::Map::new();
            let mut map = HashMap::new();
            for (id, f) in &files {
                let tok = random_id();
                tokens.insert(id.clone(), json!(tok));
                map.insert(id.clone(), (tok, f["fileName"].as_str().unwrap_or("file").to_string()));
            }
            c.sessions.lock().unwrap().insert(session_id.clone(), Session { sender: sender.clone(), files: map });
            set_event(format!("Receiving {} file(s) from {}…", files.len(), shown_name(&cfg)));
            respond(&mut out, 200, &json!({ "sessionId": session_id, "files": tokens }).to_string())
        }
        ("POST", "/api/localsend/v2/upload") => {
            let sid = q.get("sessionId").cloned().unwrap_or_default();
            let fid = q.get("fileId").cloned().unwrap_or_default();
            let tok = q.get("token").cloned().unwrap_or_default();
            let entry = {
                let s = c.sessions.lock().unwrap();
                s.get(&sid).and_then(|sess| {
                    sess.files.get(&fid).filter(|(t, _)| *t == tok).map(|(_, n)| (n.clone(), sess.sender.clone()))
                })
            };
            let Some((name, _sender)) = entry else { return respond(&mut out, 403, "{}") };
            let dir = PathBuf::from(util::expand(&c.cfg.lock().unwrap().receive_folder));
            let _ = std::fs::create_dir_all(&dir);
            let dest = unique_path(&dir, &safe_name(&name));
            let mut file = std::fs::File::create(&dest)?;
            let n = std::io::copy(&mut body_reader(&mut r, &headers), &mut file)?;
            drop(file);
            if let Some(sess) = c.sessions.lock().unwrap().get_mut(&sid) {
                sess.files.remove(&fid);
            }
            set_event(format!(
                "Received {} · {}",
                dest.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                crate::clepsidra::fmt_bytes(n)
            ));
            respond(&mut out, 200, "{}")
        }
        ("POST", "/api/localsend/v2/cancel") => {
            if let Some(sid) = q.get("sessionId") {
                c.sessions.lock().unwrap().remove(sid);
            }
            respond(&mut out, 200, "{}")
        }
        _ => respond(&mut out, 404, "{}"),
    }
}

/// The phone to talk to: the configured alias, else the most recently seen mobile device.
pub fn target_phone(live: &crate::live::Live, alias: &str) -> Option<Peer> {
    let fresh = |p: &&Peer| util::now_unix() - p.seen < 15 * 60;
    if !alias.is_empty() {
        return live.peers.iter().filter(fresh).find(|p| p.alias.eq_ignore_ascii_case(alias)).cloned();
    }
    let mut v: Vec<&Peer> = live.peers.iter().filter(fresh).collect();
    v.sort_by_key(|p| (p.device_type == "mobile", p.seen));
    v.last().map(|p| (*p).clone())
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("heic") => "image/heic",
        Some("webp") => "image/webp",
        Some("mp4") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("mp3") => "audio/mpeg",
        Some("pdf") => "application/pdf",
        Some("txt") => "text/plain",
        Some("zip") => "application/zip",
        _ => "application/octet-stream",
    }
}

fn curl(args: &[String], stdin: Option<String>) -> Option<(u16, String)> {
    let mut cmd = util::hidden_command(&util::system32("curl.exe"));
    cmd.args(["-k", "-s", "-w", "\n%{http_code}"]).args(args);
    cmd.stdin(if stdin.is_some() { std::process::Stdio::piped() } else { std::process::Stdio::null() });
    cmd.stdout(std::process::Stdio::piped());
    let mut child = cmd.spawn().ok()?;
    if let (Some(text), Some(mut si)) = (stdin, child.stdin.take()) {
        let _ = si.write_all(text.as_bytes());
    }
    let out = child.wait_with_output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = s.rsplit_once('\n').unwrap_or(("", &s));
    Some((code.trim().parse().unwrap_or(0), body.to_string()))
}

/// What to send: files, or a text message.
pub enum Payload {
    Files(Vec<PathBuf>),
    Text(String),
}

/// Blocking send (call from a worker thread). Returns a status line for the UI.
pub fn send(peer: &Peer, payload: Payload) -> String {
    let Some(c) = CTX.get() else { return "LocalSend not running".into() };
    let name = shown_name(&c.cfg.lock().unwrap());
    let base = format!("{}://{}:{}/api/localsend/v2", peer.protocol, peer.ip, peer.port);
    let mut files = serde_json::Map::new();
    let mut paths: HashMap<String, PathBuf> = HashMap::new();
    match &payload {
        Payload::Files(list) => {
            for (i, p) in list.iter().enumerate() {
                let Ok(meta) = std::fs::metadata(p) else { continue };
                if !meta.is_file() {
                    continue;
                }
                let id = format!("f{i}");
                files.insert(
                    id.clone(),
                    json!({
                        "id": id,
                        "fileName": p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                        "size": meta.len(),
                        "fileType": mime(p),
                    }),
                );
                paths.insert(id, p.clone());
            }
        }
        Payload::Text(t) => {
            files.insert(
                "t0".into(),
                json!({ "id": "t0", "fileName": "clipboard.txt", "size": t.len(), "fileType": "text/plain", "preview": t }),
            );
        }
    }
    if files.is_empty() {
        return "Nothing to send".into();
    }
    let req = json!({ "info": our_info(c, None), "files": files }).to_string();
    let Some((code, body)) = curl(
        &[
            "-m".into(),
            "120".into(),
            "-X".into(),
            "POST".into(),
            "-H".into(),
            "Content-Type: application/json".into(),
            "--data-binary".into(),
            "@-".into(),
            format!("{base}/prepare-upload"),
        ],
        Some(req),
    ) else {
        return "curl.exe not found".into();
    };
    match code {
        204 => return format!("Sent to {name}"),
        200 => {}
        403 => return format!("{name} declined"),
        0 => return format!("Couldn't reach {name} — is LocalSend open?"),
        _ => return format!("{name} answered {code}"),
    }
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let sid = v["sessionId"].as_str().unwrap_or("").to_string();
    let tokens = v["files"].as_object().cloned().unwrap_or_default();
    let mut sent = 0;
    for (id, path) in &paths {
        let Some(tok) = tokens.get(id).and_then(|t| t.as_str()) else { continue };
        let url = format!("{base}/upload?sessionId={}&fileId={}&token={}", pct_encode(&sid), pct_encode(id), pct_encode(tok));
        let r = curl(
            &[
                "-X".into(),
                "POST".into(),
                "-H".into(),
                "Content-Type: application/octet-stream".into(),
                "--data-binary".into(),
                format!("@{}", path.to_string_lossy()),
                url,
            ],
            None,
        );
        if matches!(r, Some((200, _))) {
            sent += 1;
        }
    }
    format!("Sent {sent}/{} to {name}", paths.len())
}
