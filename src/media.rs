//! "Now playing" for any app that reports to Windows media controls (SMTC):
//! browsers, YouTube Music, Spotify, HellTunes (via souvlaki), VLC, …

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;

use crate::gfx::Img;

#[derive(Clone, Debug, Default)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub pos: i64,
    pub dur: i64,
}

pub struct Media {
    mgr: Option<Manager>,
    art_for: String,
}

#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Prev,
    Toggle,
    Next,
}

fn now_filetime() -> i64 {
    unsafe {
        let ft = GetSystemTimeAsFileTime();
        ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64
    }
}

/// "Microsoft.ZuneMusic_8wekyb3d8bbwe!App" → "ZuneMusic", "C:\…\helltunes.exe" → "HellTunes".
pub fn pretty_app(aumid: &str) -> String {
    let mut s = aumid.rsplit(['\\', '/']).next().unwrap_or(aumid);
    s = s.split('!').next().unwrap_or(s);
    s = s.split('_').next().unwrap_or(s);
    let s = s.trim_end_matches(".exe").trim_end_matches(".EXE");
    let s = if s.contains('.') { s.rsplit('.').next().unwrap_or(s) } else { s };
    let known = [
        ("chrome", "Chrome"),
        ("msedge", "Edge"),
        ("helium", "Helium"),
        ("helltunes", "HellTunes"),
        ("spotify", "Spotify"),
        ("firefox", "Firefox"),
        ("vlc", "VLC"),
        ("zunemusic", "Media Player"),
        ("youtube music", "YouTube Music"),
    ];
    let low = s.to_ascii_lowercase();
    for (k, v) in known {
        if low.contains(k) {
            return v.to_string();
        }
    }
    if s.len() > 18 || s.chars().all(|c| c.is_ascii_hexdigit()) {
        return "Media".into();
    }
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => "Media".into(),
    }
}

impl Media {
    pub fn new() -> Self {
        Media { mgr: None, art_for: String::new() }
    }

    fn session(&mut self) -> Option<Session> {
        if self.mgr.is_none() {
            self.mgr = Manager::RequestAsync().ok()?.get().ok();
        }
        self.mgr.as_ref()?.GetCurrentSession().ok()
    }

    /// Returns the current track and, when the track changed, its album art.
    pub fn poll(&mut self) -> (Option<MediaInfo>, Option<Option<Img>>) {
        let Some(sess) = self.session() else { return (None, None) };
        let Ok(props) = sess.TryGetMediaPropertiesAsync().and_then(|op| op.get()) else {
            return (None, None);
        };
        let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
        if title.is_empty() {
            return (None, None);
        }
        let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
        let app = sess.SourceAppUserModelId().map(|h| pretty_app(&h.to_string())).unwrap_or_default();
        let playing = sess
            .GetPlaybackInfo()
            .and_then(|p| p.PlaybackStatus())
            .map(|s| s == Status::Playing)
            .unwrap_or(false);
        let (mut pos, mut dur) = (0i64, 0i64);
        if let Ok(tl) = sess.GetTimelineProperties() {
            let p = tl.Position().map(|t| t.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
            let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
            let mut p100 = p;
            // Many apps only update the position on events; extrapolate while playing.
            if playing {
                if let Ok(upd) = tl.LastUpdatedTime() {
                    let delta = now_filetime() - upd.UniversalTime;
                    if delta > 0 && delta < 36_000_000_000 {
                        p100 += delta;
                    }
                }
            }
            dur = (end - start) / 10_000_000;
            pos = ((p100 - start) / 10_000_000).clamp(0, dur.max(0));
        }

        let key = format!("{title}\u{1}{artist}");
        let art = if key != self.art_for {
            self.art_for = key;
            Some(read_art(&props))
        } else {
            None
        };
        (Some(MediaInfo { title, artist, app, playing, pos, dur }), art)
    }
}

fn read_art(props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Img> {
    let reference = props.Thumbnail().ok()?;
    let stream = reference.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 16 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size).ok()?.get().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    crate::shellimg::decode(&buf, 160)
}

/// Fire a transport command on a short-lived thread (WinRT calls block).
pub fn command(cmd: Cmd) {
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let Some(sess) = Manager::RequestAsync().ok().and_then(|o| o.get().ok()).and_then(|m| m.GetCurrentSession().ok())
        else {
            return;
        };
        let r = match cmd {
            Cmd::Prev => sess.TrySkipPreviousAsync(),
            Cmd::Toggle => sess.TryTogglePlayPauseAsync(),
            Cmd::Next => sess.TrySkipNextAsync(),
        };
        if let Ok(op) = r {
            let _ = op.get();
        }
    });
}
