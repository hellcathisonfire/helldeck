//! HellDeck look for the real Windows 11 taskbar.
//!
//! Restyling the taskbar itself means changing Explorer's XAML from inside explorer.exe. That's
//! what the Windhawk mod "Windows 11 Taskbar Styler" does, safely and with 350k+ users, so
//! HellDeck doesn't inject anything itself: it builds a style for that mod from your HellDeck
//! colours (one floating, centred pill holding the apps, search and the system tray) and copies it
//! for pasting into the mod's Textual mode.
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
    // A self-contained theme (no built-in theme underneath): apps, search and tray share one
    // centred floating pill. On builds where the tray is an item of the taskbar frame
    // (TrayInFrame), every item is shifted by the same offset so the frame itself stays at the
    // left edge — Explorer positions flyouts and jump lists as if it did.
    let yaml = r#"theme: ""
styleConstants:
  - HdBackground=<AcrylicBrush TintColor="@TINT@" TintOpacity="@OPACITY@" TintLuminosityOpacity="0.9" FallbackColor="@FALLBACK@" />
  - HdPad=8
  - HdTop=4
  - HdBottom=4
  - TrayInFrame=(TrayInFrameWidth==``?0:taskbarDock!=`vertical`)
  - HdOffset=max((HdContainerWidth-HdRepeaterWidth-2*$HdPad)/2,0)
controlStyles:
  - target: Taskbar.TaskbarFrame > Grid#RootGrid@DockingStates
    styles:
      - Tag=horizontal
      - Tag@DockedLeft=vertical
      - Tag@DockedRight=vertical
      - Tag=>taskbarDock
  - target: :root > ScrollViewer > ScrollContentPresenter > Border
    styles:
      - ActualWidth=>HdContainerWidth
  - target: Taskbar.TaskbarExtensionElement > ContentPresenter > SystemTray.SystemTrayFrame
    styles:
      - ActualWidth=>TrayInFrameWidth
  - target: ScrollViewer > ScrollContentPresenter > Border > Grid
    styles:
      - ColumnDefinitions:=<ColumnDefinitionCollection><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/></ColumnDefinitionCollection>
      - HorizontalAlignment=Stretch
  - target: Taskbar.TaskbarFrame
    styles:
      - Grid.Column=1
      - Width={{taskbarDock==`vertical`?skip():`Auto`}}
      - HorizontalAlignment={{taskbarDock==`vertical`?skip():$TrayInFrame?`Left`:`Right`}}
      - MinWidth={{$TrayInFrame?$HdOffset+HdRepeaterWidth+2*$HdPad:skip()}}
  - target: Taskbar.TaskbarFrame > Grid#RootGrid > Microsoft.UI.Xaml.Controls.ItemsRepeater#TaskbarFrameRepeater
    styles:
      - HorizontalAlignment={{$TrayInFrame?`Left`:skip()}}
      - Margin={{$TrayInFrame?0:`$HdPad,0,$HdPad,0`}}
      - ActualWidth=>HdRepeaterWidth
  - target: Microsoft.UI.Xaml.Controls.ItemsRepeater#TaskbarFrameRepeater > Taskbar.ExperienceToggleButton, Microsoft.UI.Xaml.Controls.ItemsRepeater#TaskbarFrameRepeater > Taskbar.TaskListButton, Microsoft.UI.Xaml.Controls.ItemsRepeater#TaskbarFrameRepeater > Taskbar.AugmentedEntryPointButton, Microsoft.UI.Xaml.Controls.ItemsRepeater#TaskbarFrameRepeater > Taskbar.TaskbarExtensionElement, Microsoft.UI.Xaml.Controls.ItemsRepeater#TaskbarFrameRepeater > Taskbar.OverflowToggleButton
    styles:
      - Margin={{$TrayInFrame?$HdPad+$HdOffset:skip()}},0,{{$TrayInFrame?-($HdPad+$HdOffset):skip()}},0
  - target: Taskbar.TaskbarFrame > Grid#RootGrid > Taskbar.TaskbarBackground > Grid
    styles:
      - Background:=$HdBackground
      - CornerRadius=14
      - BorderThickness=1
      - BorderBrush:=<SolidColorBrush Color="@BORDER@" />
      - Margin={{$TrayInFrame?$HdOffset:0}},$HdTop,0,$HdBottom
  - target: Taskbar.TaskbarFrame > Grid#RootGrid > Taskbar.TaskbarBackground > Grid > Rectangle#BackgroundFill
    styles:
      - Fill=Transparent
  - target: Rectangle#BackgroundStroke
    styles:
      - Visibility=Collapsed
  - target: StackPanel#SystemTrayFrameGrid, Grid#SystemTrayFrameGrid
    styles:
      - Background:={{$TrayInFrame?`<SolidColorBrush Color="Transparent" />`:`$HdBackground`}}
      - CornerRadius=14
      - Margin={{$TrayInFrame?0:`6,$HdTop,0,$HdBottom`}}
      - Padding={{$TrayInFrame?`0,0,4,0`:`6,0,6,0`}}
  - target: SystemTray.SystemTrayFrame
    styles:
      - Grid.Column={{$TrayInFrame?skip():2}}
      - HorizontalAlignment={{$TrayInFrame?skip():`Left`}}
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
      - Fill=@ACCENT@
      - Fill@InactiveRunningIndicator=#80A3ACBB
      - Width@ActiveRunningIndicator=16
      - RadiusX=1.5
      - RadiusY=1.5
  - target: Border#SearchPillBackgroundElement
    styles:
      - Background=#14FFFFFF
      - BorderBrush=@BORDER@
      - BorderThickness=1
      - CornerRadius=12
"#;
    yaml.replace("@TINT@", &tint)
        .replace("@OPACITY@", &format!("{opacity:.2}"))
        .replace("@FALLBACK@", &fallback)
        .replace("@ACCENT@", &accent)
        .replace("@BORDER@", border)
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
         Optional: install the mod \"Taskbar height and icon size\" and set the height to 52 for more room around the pill.\n\n\
         To undo: disable the mod in Windhawk.",
    );
    unsafe {
        MessageBoxW(None, msg.pcwstr(), w!("HellDeck taskbar style"), MB_ICONINFORMATION);
    }
}
