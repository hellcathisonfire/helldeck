//! Downloads from Clepsidra (github.com/hellcathisonfire/Clepsidra) through its local bridge
//! on 127.0.0.1:47614. HellDeck pairs once like a browser extension (you approve it in
//! Clepsidra), then reads the read-only `/v1/transfers` list while HellDeck is on screen.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::Value;

const PORT: u16 = 47614;

#[derive(Clone, Debug, Default)]
pub struct Transfer {
    pub name: String,
    pub size: u64,
    pub downloaded: u64,
    pub progress: f32,
    pub label: Option<String>,
    /// dl | wait | ext | seed | done | paused | err
    pub state: String,
    pub status: String,
    pub down: u64,
    pub eta: Option<u64>,
    pub torbox: bool,
    pub added_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Link {
    #[default]
    Unknown,
    NotRunning,
    /// Waiting for you to click "Allow" on Clepsidra's toast.
    NeedsApproval,
    /// Clepsidra is too old to have /v1/transfers.
    NeedsUpdate,
    Ok,
}

#[derive(Clone, Debug, Default)]
pub struct Downloads {
    pub link: Link,
    pub items: Vec<Transfer>,
    pub down: u64,
}

fn request(method: &str, path: &str, client: &str, body: &str) -> Option<(u16, String)> {
    let addr = SocketAddr::from(([127, 0, 0, 1], PORT));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(250)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nX-Clepsidra: 1\r\nX-Clepsidra-Id: {client}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::new();
    let _ = s.take(4 << 20).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf).to_string();
    let code = text.split_whitespace().nth(1)?.parse().ok()?;
    let body = text.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default();
    Some((code, body))
}

/// Order: active first (downloading, extracting, waiting, paused, errors), then recently finished.
fn rank(t: &Transfer) -> u8 {
    match t.state.as_str() {
        "dl" => 0,
        "ext" => 1,
        "wait" => 2,
        "err" => 3,
        "paused" => 4,
        "done" | "seed" => 5,
        _ => 6,
    }
}

pub fn poll(client: &str) -> Downloads {
    let mut out = Downloads::default();
    let Some((code, body)) = request("GET", "/v1/transfers", client, "") else {
        out.link = Link::NotRunning;
        return out;
    };
    match code {
        200 => {}
        401 | 403 => {
            // Ask once; Clepsidra shows an "Allow HellDeck?" toast and rate-limits repeats itself.
            let _ = request("POST", "/v1/pair", client, r#"{"browser":"HellDeck"}"#);
            out.link = Link::NeedsApproval;
            return out;
        }
        404 => {
            out.link = Link::NeedsUpdate;
            return out;
        }
        _ => {
            out.link = Link::NotRunning;
            return out;
        }
    }
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    out.link = Link::Ok;
    out.down = v["down"].as_u64().unwrap_or(0);
    let now = crate::util::now_unix();
    let mut items: Vec<Transfer> = v["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| Transfer {
            name: i["name"].as_str().unwrap_or("").into(),
            size: i["size"].as_u64().unwrap_or(0),
            downloaded: i["downloaded"].as_u64().unwrap_or(0),
            progress: i["progress"].as_f64().unwrap_or(0.0) as f32,
            label: i["progress_label"].as_str().map(String::from),
            state: i["state"].as_str().unwrap_or("").into(),
            status: i["status"].as_str().unwrap_or("").into(),
            down: i["down"].as_u64().unwrap_or(0),
            eta: i["eta"].as_u64(),
            torbox: i["torbox"].as_bool().unwrap_or(false),
            added_at: i["added_at"].as_i64().unwrap_or(0),
        })
        // finished items only for a day, so the card stays about what's happening now
        .filter(|t| !matches!(t.state.as_str(), "done" | "seed") || now - t.added_at < 24 * 3600)
        .collect();
    items.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.added_at.cmp(&a.added_at)));
    out.items = items;
    out
}

/// Bring Clepsidra's window forward.
pub fn show(client: &str) {
    let client = client.to_string();
    std::thread::spawn(move || {
        let _ = request("POST", "/v1/show", &client, "{}");
    });
}

pub fn new_client_id() -> String {
    crate::localsend::new_fingerprint()
}

pub fn fmt_bytes(b: u64) -> String {
    let f = b as f64;
    if f >= 1e12 {
        format!("{:.2} TB", f / 1e12)
    } else if f >= 1e9 {
        format!("{:.2} GB", f / 1e9)
    } else if f >= 1e6 {
        format!("{:.1} MB", f / 1e6)
    } else if f >= 1e3 {
        format!("{:.0} KB", f / 1e3)
    } else {
        format!("{b} B")
    }
}

pub fn fmt_eta(s: u64) -> String {
    if s >= 86400 {
        format!("{}d {}h", s / 86400, (s % 86400) / 3600)
    } else if s >= 3600 {
        format!("{}h {}m", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{}m", s / 60)
    } else {
        format!("{s}s")
    }
}
