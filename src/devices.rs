//! Controller battery via XInput (works for Xbox-mode 2.4 GHz dongles that report it) and
//! headset battery via an external tool such as HeadsetControl.

use windows::Win32::UI::Input::XboxController::*;

use crate::config::Devices as Cfg;

#[derive(Clone, Debug, Default)]
pub struct DeviceInfo {
    /// None = not connected. Some(None) = connected, battery unknown/wired.
    pub controller: Option<Option<u8>>,
    pub controller_wired: bool,
    pub headset: Option<Option<u8>>,
}

pub fn controller() -> (Option<Option<u8>>, bool) {
    unsafe {
        for user in 0..4u32 {
            let mut state = XINPUT_STATE::default();
            if XInputGetState(user, &mut state) != 0 {
                continue;
            }
            let mut info = XINPUT_BATTERY_INFORMATION::default();
            if XInputGetBatteryInformation(user, BATTERY_DEVTYPE_GAMEPAD, &mut info) != 0 {
                return (Some(None), false);
            }
            if info.BatteryType == BATTERY_TYPE_WIRED {
                return (Some(None), true);
            }
            if info.BatteryType == BATTERY_TYPE_DISCONNECTED || info.BatteryType == BATTERY_TYPE_UNKNOWN {
                return (Some(None), false);
            }
            let pct = match info.BatteryLevel {
                l if l == BATTERY_LEVEL_EMPTY => 5,
                l if l == BATTERY_LEVEL_LOW => 30,
                l if l == BATTERY_LEVEL_MEDIUM => 65,
                _ => 100,
            };
            return (Some(Some(pct)), false);
        }
    }
    (None, false)
}

/// Runs the configured headset command and pulls the first percentage-like number out of it.
/// With HeadsetControl use `headsetcontrol.exe -b -o short` (prints e.g. `80`) or plain `-b`.
pub fn headset(cfg: &Cfg) -> Option<Option<u8>> {
    let cmdline = cfg.headset_command.trim();
    if cmdline.is_empty() {
        return Some(None);
    }
    let mut parts = split_args(cmdline);
    if parts.is_empty() {
        return Some(None);
    }
    let program = crate::util::expand(&parts.remove(0));
    let out = crate::util::hidden_command(&program).args(&parts).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    let low = text.to_ascii_lowercase();
    if low.contains("no supported headset") || low.contains("not connected") || low.contains("unavailable") {
        return None;
    }
    // first integer 0..=100 in the output
    let mut num = String::new();
    for ch in text.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_digit() {
            num.push(ch);
        } else if !num.is_empty() {
            if let Ok(v) = num.parse::<i32>() {
                if (0..=100).contains(&v) {
                    return Some(Some(v as u8));
                }
                if v == -1 {
                    return Some(None); // charging (HeadsetControl)
                }
            }
            num.clear();
        }
    }
    Some(None)
}

pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in s.chars() {
        match ch {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
