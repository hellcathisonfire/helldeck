//! User configuration (config.json) and small persisted state (state.json),
//! both in %APPDATA%\HellDeck.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::SystemTime;

use crate::util;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub trigger: Trigger,
    pub theme: Theme,
    pub language: String,
    pub clock_24h: bool,
    pub apps: Vec<AppEntry>,
    pub wallpapers: Wallpapers,
    pub devices: Devices,
    pub claude: Claude,
    pub iphone: Iphone,
    pub clepsidra: Clepsidra,
    pub updates: Updates,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Clepsidra {
    /// Show Clepsidra's downloads (github.com/hellcathisonfire/Clepsidra).
    pub enabled: bool,
    /// Where Clepsidra.exe is, to open it from the card when it isn't running.
    /// Empty = look for a "Clepsidra" shortcut like the pinned apps do.
    pub path: String,
}

impl Default for Clepsidra {
    fn default() -> Self {
        Self { enabled: true, path: String::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Trigger {
    /// "replace_start": a lone Win key tap (or clicking Start) opens HellDeck instead of Start.
    /// "beside_start": Start opens normally and HellDeck shows its side panels next to it.
    /// "hotkey_only": only the hotkey opens HellDeck.
    pub mode: String,
    pub hotkey: String,
    /// Win+Space opens Hellight (HellDeck's search) instead of switching keyboard layout.
    pub hellight: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Theme {
    pub accent: String,
    pub panel: String,
    pub panel_alpha: f32,
    pub acrylic: bool,
    /// Extra UI scale on top of Windows display scaling.
    pub scale: f32,
    /// "rise" (grows out of the Start button), "fade" or "none".
    pub animation: String,
    pub animation_ms: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AppEntry {
    pub name: String,
    /// Name of a shortcut to look for in Start menu / taskbar / desktop folders.
    pub find: Option<String>,
    /// Explicit path to an .exe, .lnk, .url or `shell:AppsFolder\<AUMID>`. Wins over `find`.
    pub path: Option<String>,
    pub args: Option<String>,
    /// Custom icon (.png, .ico, .exe, .lnk). 256 px PNG recommended.
    pub icon: Option<String>,
    /// Tile tint, e.g. "#58bcff". Picked automatically when empty.
    pub color: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Wallpapers {
    pub folder: String,
    /// fill | fit | stretch | center | span | tile
    pub fit: String,
    /// 0 disables shuffle.
    pub shuffle_minutes: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Devices {
    pub controller: bool,
    pub controller_name: String,
    pub headset: bool,
    pub headset_name: String,
    /// Path to HeadsetControl (github.com/Sapd/HeadsetControl) or another tool that prints a battery %.
    pub headset_command: String,
    /// Devices shown as plain "Wired" tiles.
    pub wired: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Claude {
    pub enabled: bool,
    /// Read Claude Code's local session logs for today's token totals.
    pub claude_code_logs: bool,
    /// Optional JSON file with plan limits, see README ("Claude usage").
    pub limits_file: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Iphone {
    pub enabled: bool,
    /// iphone | ipad | android | android_tablet (only changes how the card looks and reads).
    pub device: String,
    /// Name shown on the card, whatever the phone calls itself in LocalSend.
    pub display_name: String,
    /// Your iPhone's wallpaper, shown on the little phone (click the phone to pick it).
    pub wallpaper: String,
    /// Name this PC shows up as in LocalSend on the iPhone.
    pub pc_name: String,
    /// Only talk to this LocalSend device (your iPhone's name in LocalSend). Empty = first phone found.
    pub phone_alias: String,
    pub receive_folder: String,
    /// Only accept files from `phone_alias` (recommended once you set it).
    pub only_from_phone: bool,
    /// Put text sent from the phone straight into the clipboard.
    pub text_to_clipboard: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Updates {
    pub check: bool,
    pub auto_install: bool,
    pub repo: String,
}

impl Default for Trigger {
    fn default() -> Self {
        Self { mode: "replace_start".into(), hotkey: "Ctrl+Alt+Space".into(), hellight: true }
    }
}
impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: "#4f9cff".into(),
            panel: "#12161f".into(),
            panel_alpha: 0.78,
            acrylic: true,
            scale: 1.0,
            animation: "rise".into(),
            animation_ms: 260,
        }
    }
}
impl Default for Wallpapers {
    fn default() -> Self {
        Self {
            folder: util::home().join("Pictures\\Wallpapers").to_string_lossy().into(),
            fit: "fill".into(),
            shuffle_minutes: 0,
        }
    }
}
impl Default for Devices {
    fn default() -> Self {
        Self {
            controller: true,
            controller_name: "GameSir T4n Lite".into(),
            headset: true,
            headset_name: "Headset".into(),
            headset_command: String::new(),
            wired: vec!["Keyboard".into(), "Mouse".into()],
        }
    }
}
impl Default for Claude {
    fn default() -> Self {
        Self { enabled: true, claude_code_logs: true, limits_file: String::new() }
    }
}
impl Default for Iphone {
    fn default() -> Self {
        Self {
            enabled: true,
            device: "iphone".into(),
            display_name: "iPhone 14".into(),
            wallpaper: String::new(),
            pc_name: util::env("COMPUTERNAME").unwrap_or_else(|| "HellDeck PC".into()),
            phone_alias: String::new(),
            receive_folder: util::home().join("Pictures\\iPhone").to_string_lossy().into(),
            only_from_phone: false,
            text_to_clipboard: true,
        }
    }
}
impl Default for Updates {
    fn default() -> Self {
        Self { check: true, auto_install: false, repo: "hellcathisonfire/helldeck".into() }
    }
}

fn app(name: &str, find: &str) -> AppEntry {
    AppEntry { name: name.into(), find: Some(find.into()), ..Default::default() }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trigger: Trigger::default(),
            theme: Theme::default(),
            language: "en".into(),
            clock_24h: true,
            apps: vec![
                app("Helium", "Helium"),
                AppEntry {
                    name: "Explorer".into(),
                    path: Some("explorer.exe".into()),
                    ..Default::default()
                },
                app("Hell's Temptation", "Hell's Temptation"),
                app("Sunbird", "Sunbird"),
                app("TikTok", "TikTok"),
                app("LiteChat", "LiteChat"),
                app("HellTunes", "HellTunes"),
                app("Claude", "Claude"),
            ],
            wallpapers: Wallpapers::default(),
            devices: Devices::default(),
            claude: Claude::default(),
            iphone: Iphone::default(),
            clepsidra: Clepsidra::default(),
            updates: Updates::default(),
        }
    }
}

pub fn config_path() -> PathBuf {
    util::appdata_dir().join("config.json")
}

impl Iphone {
    /// The phone wallpaper file, if one is set and still exists.
    pub fn wallpaper_path(&self) -> Option<String> {
        let p = util::expand(self.wallpaper.trim());
        (!p.is_empty() && std::path::Path::new(&p).is_file()).then_some(p)
    }
}

impl Config {
    /// Load config.json, creating it with defaults on first run.
    pub fn load() -> (Config, Option<SystemTime>) {
        let path = config_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(c) => (c, mtime(&path)),
                Err(e) => {
                    crate::logf!("config.json is invalid ({e}); using defaults for this session");
                    (Config::default(), mtime(&path))
                }
            },
            Err(_) => {
                let c = Config::default();
                c.save();
                (c, mtime(&path))
            }
        }
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(config_path(), text);
        }
    }
}

pub fn mtime(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Task {
    pub text: String,
    pub done: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct State {
    pub tasks: Vec<Task>,
    pub current_wallpaper: String,
    pub last_update_check: i64,
    pub localsend_fingerprint: String,
    pub clepsidra_id: String,
    /// "Clear" on Recent from phone: pictures received before this (unix time) aren't shown.
    pub recent_cleared_at: i64,
}

impl State {
    pub fn load() -> State {
        std::fs::read_to_string(util::appdata_dir().join("state.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(util::appdata_dir().join("state.json"), text);
        }
    }
}
