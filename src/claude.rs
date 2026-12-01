//! Claude usage:
//!  * today's tokens from Claude Code's local session logs (~/.claude/projects/**/*.jsonl)
//!  * optional plan limits from a small JSON file you (or a script) keep up to date.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::Deserialize;
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::util;

#[derive(Clone, Debug, Default)]
pub struct Limits {
    pub session_pct: Option<f32>,
    pub session_note: String,
    pub weekly_pct: Option<f32>,
    pub weekly_note: String,
    pub plan: String,
}

#[derive(Clone, Debug, Default)]
pub struct ClaudeInfo {
    pub tokens_today: u64,
    pub messages_today: u32,
    pub sessions_today: u32,
    pub logs_found: bool,
    pub limits: Option<Limits>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LimitsFile {
    plan: String,
    session_percent: Option<f32>,
    session_resets: String,
    weekly_percent: Option<f32>,
    weekly_resets: String,
}

/// Per-file cache so unchanged logs are not re-read every minute.
#[derive(Default)]
pub struct Reader {
    files: HashMap<PathBuf, (u64, u64, u32, HashSet<String>)>,
    day_start: i64,
}

fn projects_dir() -> PathBuf {
    if let Some(d) = util::env("CLAUDE_CONFIG_DIR") {
        return PathBuf::from(d).join("projects");
    }
    util::home().join(".claude").join("projects")
}

/// Unix time of local midnight today.
fn local_day_start() -> i64 {
    let now = util::now_unix();
    let t = unsafe { GetLocalTime() };
    let secs_today = t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64;
    now - secs_today
}

impl Reader {
    pub fn read(&mut self, cfg: &crate::config::Claude) -> ClaudeInfo {
        let mut info = ClaudeInfo::default();
        if cfg.claude_code_logs {
            self.read_logs(&mut info);
        }
        if !cfg.limits_file.trim().is_empty() {
            let p = util::expand(cfg.limits_file.trim());
            if let Ok(text) = std::fs::read_to_string(p) {
                if let Ok(f) = serde_json::from_str::<LimitsFile>(&text) {
                    info.limits = Some(Limits {
                        session_pct: f.session_percent,
                        session_note: f.session_resets,
                        weekly_pct: f.weekly_percent,
                        weekly_note: f.weekly_resets,
                        plan: f.plan,
                    });
                }
            }
        }
        info
    }

    fn read_logs(&mut self, info: &mut ClaudeInfo) {
        let day = local_day_start();
        if day != self.day_start {
            self.files.clear();
            self.day_start = day;
        }
        let root = projects_dir();
        let Ok(projects) = std::fs::read_dir(&root) else { return };
        info.logs_found = true;
        let day_start_st = std::time::UNIX_EPOCH + std::time::Duration::from_secs(day.max(0) as u64);
        for proj in projects.flatten() {
            let Ok(entries) = std::fs::read_dir(proj.path()) else { continue };
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("jsonl") {
                    continue;
                }
                let Ok(meta) = e.metadata() else { continue };
                if meta.modified().map(|m| m < day_start_st).unwrap_or(true) {
                    continue;
                }
                let len = meta.len();
                let cached = self.files.get(&p).map(|c| c.0 == len).unwrap_or(false);
                if !cached {
                    let (tokens, msgs, ids) = scan(&p, day);
                    self.files.insert(p.clone(), (len, tokens, msgs, ids));
                }
            }
        }
        // De-duplicate messages that appear in several files (resumed sessions).
        let mut seen: HashSet<&String> = HashSet::new();
        for (_, (_, tokens, msgs, ids)) in &self.files {
            if *msgs == 0 {
                continue;
            }
            let fresh = ids.iter().filter(|id| seen.insert(*id)).count() as u64;
            let frac = if ids.is_empty() { 1.0 } else { fresh as f64 / ids.len() as f64 };
            info.tokens_today += (*tokens as f64 * frac) as u64;
            info.messages_today += (*msgs as f64 * frac) as u32;
            info.sessions_today += 1;
        }
    }
}

fn scan(p: &PathBuf, day_start: i64) -> (u64, u32, HashSet<String>) {
    let mut tokens = 0u64;
    let mut msgs = 0u32;
    let mut ids = HashSet::new();
    let Ok(text) = std::fs::read_to_string(p) else { return (0, 0, ids) };
    for line in text.lines() {
        if !line.contains("\"usage\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let ts = v.get("timestamp").and_then(|t| t.as_str()).and_then(util::parse_iso_utc).unwrap_or(0);
        if ts < day_start {
            continue;
        }
        let Some(usage) = v.pointer("/message/usage") else { continue };
        let id = format!(
            "{}:{}",
            v.pointer("/message/id").and_then(|x| x.as_str()).unwrap_or(""),
            v.get("requestId").and_then(|x| x.as_str()).unwrap_or("")
        );
        if !ids.insert(id) {
            continue;
        }
        let g = |k: &str| usage.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
        tokens += g("input_tokens") + g("output_tokens") + g("cache_creation_input_tokens") + g("cache_read_input_tokens");
        msgs += 1;
    }
    (tokens, msgs, ids)
}
