//! HellDeck look for the real Windows 11 taskbar.
//!
//! Restyling the taskbar itself means changing Explorer's XAML from inside explorer.exe. That's
//! what the Windhawk mod "Windows 11 Taskbar Styler" does, safely and with 350k+ users, so
//! HellDeck doesn't inject anything itself: it builds a style for that mod from your HellDeck
//! colours (a floating, centred dock based on the mod's DockLike theme) and copies it for pasting.
//!
//! `helldeck.exe --taskbar-style`

use windows::core::w;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION};

use crate::config::Config;
use crate::util::{parse_hex, Wide};

/// "#rrggbb" + alpha 0..1 → XAML "#AARRGGBB".
fn argb(hex: &str, alpha: f32, fallback: [u8; 4]) -> String {
    let c = parse_hex(hex).unwrap_or(fallback);
    format!("#{:02X}{:02X}{:02X}{:02X}", (alpha.clamp(0.0, 1.0) * 255.0).round() as u8, c[0], c[1], c[2])
}

pub fn style_yaml(cfg: &Config) -> String {
    let panel = &cfg.theme.panel;
    let tint = argb(panel, 1.0, [18, 22, 31, 255]);
    let fallback = argb(panel, 0.95, [18, 22, 31, 255]);
    let opacity = cfg.theme.panel_alpha.clamp(0.3, 1.0);
    let accent = argb(&cfg.theme.accent, 1.0, [79, 156, 255, 255]);
    let border = "#1FFFFFFF";
    format!(
        r#"theme: DockLike
styleConstants:
  - DockTopGap=1
  - DockBottomGap=3
  - DockBackground=<AcrylicBrush TintColor="{tint}" TintOpacity="{opacity:.2}" TintLuminosityOpacity="0.9" FallbackColor="{fallback}" />
controlStyles:
  - target: Taskbar.TaskbarFrame > Grid#RootGrid > Taskbar.TaskbarBackground > Grid
    styles:
      - CornerRadius=14
      - BorderThickness=1
      - BorderBrush:=<SolidColorBrush Color="{border}" />
  - target: StackPanel#SystemTrayFrameGrid, Grid#SystemTrayFrameGrid
    styles:
      - Margin=-4,-11,-4,-9
      - CornerRadius=14
      - BorderThickness=1
      - BorderBrush:=<SolidColorBrush Color="{border}" />
  - target: Taskbar.ExperienceToggleButton
    styles:
      - CornerRadius=10
  - target: Taskbar.TaskListButton
    styles:
      - CornerRadius=10
  - target: Grid#IconPanel@CommonStates > Border#BackgroundElement, Taskbar.TaskListLabeledButtonPanel@CommonStates > Border#BackgroundElement
    styles:
      - CornerRadius=10
      - Background@InactivePointerOver=#14FFFFFF
      - Background@ActiveNormal=#1AFFFFFF
      - Background@ActivePointerOver=#26FFFFFF
  - target: Taskbar.TaskListButtonPanel@CommonStates > Grid > Border#BackgroundElement, Taskbar.TaskListButtonPanel@CommonStates > Border#BackgroundElement
    styles:
      - CornerRadius=10
      - Background@InactivePointerOver=#14FFFFFF
  - target: Grid#IconPanel@RunningIndicatorStates > Rectangle#RunningIndicator, Taskbar.TaskListLabeledButtonPanel@RunningIndicatorStates > Rectangle#RunningIndicator
    styles:
      - Fill={accent}
      - Fill@InactiveRunningIndicator=#80A3ACBB
      - Width@ActiveRunningIndicator=16
      - RadiusX=1.5
      - RadiusY=1.5
  - target: Border#SearchPillBackgroundElement
    styles:
      - Background=#14FFFFFF
      - BorderBrush={border}
      - BorderThickness=1
      - CornerRadius=12
"#
    )
}

/// Copy the style to the clipboard and explain the two Windhawk steps.
pub fn run() {
    let (cfg, _) = Config::load();
    let yaml = style_yaml(&cfg);
    crate::clipboard::set_text(&yaml);
    let _ = std::fs::write(crate::util::appdata_dir().join("taskbar-style.yaml"), &yaml);
    let msg = Wide::new(
        "The HellDeck taskbar style is on your clipboard (also saved as taskbar-style.yaml in %APPDATA%\\HellDeck).\n\n\
         1. Install Windhawk from windhawk.net.\n\
         2. In Windhawk, install the mod \"Windows 11 Taskbar Styler\".\n\
         3. Open its Settings tab, choose \"Textual mode\", replace everything with the clipboard, and click Save.\n\n\
         Optional, for the floating look: install the mod \"Taskbar height and icon size\" and set the taskbar height to 52.\n\n\
         To undo: disable the mod in Windhawk.",
    );
    unsafe {
        MessageBoxW(None, msg.pcwstr(), w!("HellDeck taskbar style"), MB_ICONINFORMATION);
    }
}
