<div align="center">

<img src="res/icon.png" width="96" alt="HellDeck icon">

# HellDeck

**A tiny native Start-menu mod for Windows 11.**
Tap the Windows key and get your apps, an AirDrop-style iPhone card, whatever's playing, your Claude usage, a wallpaper picker, a clock and a calendar.

One small `.exe`. No Electron, no Python, no runtime. It sleeps when it's not on screen.

</div>

---

## What you get

| Left | Center | Right |
|---|---|---|
| **iPhone**: send files to your phone and receive them, AirDrop-style (LocalSend, same Wi-Fi) | **Your apps**: a grid of the apps *you* pick, with crisp icons | **Claude usage**: today's Claude Code tokens + optional plan limits |
| **Devices**: controller & headset battery, wired keyboard/mouse | **Search**: type to filter, Enter to launch, `+ text` adds a task | **Wallpapers**: browse a folder as a grid, click to apply, optional shuffle |
| **Now playing**: *any* app that uses media keys (YouTube Music, a video in your browser, Spotify, HellTunes, VLC…) | **Clock + calendar** | **Downloads**: what [Clepsidra](https://github.com/hellcathisonfire/Clepsidra) is downloading, with size, speed, % and time left · **Today**: a tiny task list |
| **System**: CPU / GPU / RAM | | |
| **Running apps**: what's open, how much memory it uses, and an end-task button | | |

Plus **Hellight** (Win+Space): one search box for every app, your files (Windows search index), quick math and web search.

## Why it's light

HellDeck is written in Rust and talks to Windows directly:

- **Event-driven, not polling.** A low-level keyboard hook and a window-cloak hook tell it when to open. While hidden, nothing is sampled, rendered or animated.
- **Drops its memory on close.** Fonts, rendered panels, icons and thumbnails are freed every time it hides, then the working set is trimmed. Only the hooks and (if enabled) the small LocalSend listener stay alive.
- **Uses Windows for the heavy lifting.** Icons and thumbnails come from the Windows shell cache, album art is decoded by WIC, downloads use the `curl.exe` and `tar.exe` that ship with Windows. No codecs or browser engines are bundled.
- **Software-rendered in a few milliseconds** with tiny-skia and Windows' own Segoe fonts, behind real DWM acrylic.

## Install

**Setup:** download **[HellDeck-Setup.exe](https://github.com/hellcathisonfire/helldeck/releases/latest/download/HellDeck-Setup.exe)** and double-click it. If HellDeck is already installed (any version, even one running as admin), Setup closes it, removes the old files and shortcuts, and installs the new one. Your settings are kept. Windows SmartScreen may warn the first time because the exe isn't signed: **More info › Run anyway**.

**Or one line** (PowerShell):

```powershell
irm https://github.com/hellcathisonfire/helldeck/releases/latest/download/install.ps1 | iex
```

**Or manually:** download the zip from [Releases](https://github.com/hellcathisonfire/helldeck/releases), unzip it, and run `helldeck.exe --install`.

Installing is per-user (no admin):

- copies the exe to `%LOCALAPPDATA%\Programs\HellDeck`
- starts it with Windows (registry `Run` key)
- adds **Send to › iPhone (HellDeck)** to Explorer's right-click menu
- asks once (UAC) to open port 53317 on *private* networks for LocalSend, only if that rule doesn't exist yet. You can say no; receiving from the phone then won't work until you allow it.
- lists HellDeck in **Settings › Apps**, with a working Uninstall button
- always starts HellDeck as you, never as admin, even if Setup itself was run as admin

**Uninstall:** **Settings › Apps › Installed apps › HellDeck › Uninstall** (or `helldeck.exe --uninstall`). Your Start menu goes straight back to normal.

## Using it

- **Win key (tap)**: open/close HellDeck. Win+E, Win+D and every other Win shortcut still work.
- **Clicking the Start button** opens HellDeck too. The click is caught before it reaches the taskbar, so the old menu never shows.
- It **rises out of the Start button** and sinks back into it when it closes (`theme.animation`: `rise`, `fade` or `none`; `theme.animation_ms` for the speed).
- **Ctrl+Alt+Space** works too (configurable).
- **Esc** or clicking anywhere else closes it.
- **Type** to filter your apps, **Enter** launches the first match. If nothing matches, Enter searches Windows.
- **`+ buy milk` then Enter** adds a task.
- **Right-click an app tile** to open the settings and change it.

Prefer the normal Start menu with HellDeck's side panels next to it? Set `"mode": "beside_start"`. Want it only on a hotkey? Use `"hotkey_only"`.

## Settings

Click **⚙** in HellDeck (or right-click an app tile) to open the settings page:

- **Your device**: iPhone, iPad, Android phone or Android tablet. The card draws the right shape (notch, punch-hole camera, tablet) and wording.
- **Name**: click the field and type. Enter saves, Esc cancels.
- **Wallpaper**: the picture shown on the little device. HellDeck keeps its own copy.
- **PC wallpapers**: the folder the wallpaper grid shows.
- **Pinned apps**: reorder with ↑ ↓, remove with ✕, **+ Add app…** to pin any exe or shortcut, and click an app's icon to give it your own (a 256 px PNG looks best).

Everything is saved to **`%APPDATA%\HellDeck\config.json`**. **Open config.json** at the top of the settings page has every option, including the ones below. A full example is in [`config.example.json`](config.example.json).

### Hellight (Win+Space)

Press **Win+Space** anywhere. Type to search:

- **Apps**: everything installed, including Store apps (the same list the Start menu uses). Matches on start of name, start of any word, or initials (`vsc` → Visual Studio Code).
- **Files and folders**: from the Windows search index, so nothing extra is crawled or stored.
- **Math**: `12*8+4`, `(3,5+2)^2`. Enter copies the result.
- **Web**: the last row searches the web.

↑ ↓ to move, Enter to open, Esc to clear or close. Typing in HellDeck's own search box and pressing Enter with no pinned match also opens Hellight with your text. Win+Space normally switches keyboard layouts; turn Hellight off with `"trigger": { "hellight": false }` to get that back.

### Running apps

Below the PC stats: every program with a window, sorted by memory. Click **✕** once, it turns into a red **End** button, click again to end the task. That's the same as Task Manager's End task, so unsaved work in that app is lost. Apps running as administrator can't be ended from here. **Task Manager** at the top opens the real one.

### Recent from your phone

**Clear** hides the pictures currently shown there. Nothing is deleted; new pictures show up as they arrive.

### Apps

```json
"apps": [
  { "name": "Helium", "find": "Helium" },
  { "name": "Explorer", "path": "explorer.exe" },
  { "name": "HellTunes", "find": "HellTunes", "icon": "C:\\icons\\helltunes.png", "color": "#ff8a8f" }
]
```

- `find`: HellDeck looks for a shortcut with that name in your taskbar pins, Start menu folders and desktop. Web apps installed from a browser (like a TikTok PWA) have shortcuts there too.
- `path`: an `.exe`, `.lnk`, `.url`, a folder, or `shell:AppsFolder\<AppUserModelID>` for Store apps. Takes priority over `find`.
- `icon`: optional custom icon (`.png`, `.ico`, `.exe`, `.lnk`). **Use a 256×256 PNG with transparency** for the sharpest result. Otherwise the shortcut's own icon is used, read from Windows at the size it's drawn.
- `color`: tile tint (hex). Left out, a palette color is picked.
- `args`: optional command-line arguments.

A tile that says *not found* means no shortcut matched. Set `path` for it.

### iPhone (AirDrop-style)

Apple doesn't let Windows talk to an iPhone the way Android allows ADB, so HellDeck uses **[LocalSend](https://localsend.org)**, a free, open-source app (App Store) that speaks an open protocol over your Wi-Fi.

1. Install **LocalSend** on the iPhone. Phone and PC must be on the same network.
2. **PC → iPhone:** drop files on the iPhone card, click **Send files**, or right-click any file › **Send to › iPhone (HellDeck)**. Keep LocalSend open on the phone (iOS pauses it in the background) and accept there.
3. **iPhone → PC:** in any app tap **Share › LocalSend ›** your PC's name. Files land in `iphone.receive_folder` (default `Pictures\iPhone`) and appear under *Recent from iPhone*.
4. **Clipboard:** the **Clipboard** button sends your PC clipboard text to the phone. Text shared from the phone goes straight into the PC clipboard.

The card always shows `display_name` (default **iPhone 14**), whatever the phone calls itself in LocalSend. **Click the little phone** to pick your iPhone's wallpaper (send it over from the phone first): it shows behind the lock-screen clock. HellDeck keeps its own copy in `%APPDATA%\HellDeck`.

Recommended once it works: set `"phone_alias"` to your phone's name in LocalSend and `"only_from_phone": true`, so nobody else on the network can send you files.

Not possible on iPhone: screen mirroring and reading SMS/2FA codes. Battery level over the network is planned for a later version (it needs pairing over USB first).

### Now playing

Works with anything that shows up in Windows' media flyout (System Media Transport Controls). HellTunes already reports there through `souvlaki`.

### Devices

- **Controller**: read through XInput. If your controller's 2.4 GHz dongle doesn't report battery to Windows (many third-party ones don't), the tile shows *On* instead of a percentage.
- **Headset**: Windows has no general battery API for USB-dongle headsets, so HellDeck runs a command you choose and reads the first percentage it prints. [HeadsetControl](https://github.com/Sapd/HeadsetControl) supports many Logitech, SteelSeries, HyperX, Corsair and Razer headsets:
  ```json
  "headset_command": "C:\\Tools\\headsetcontrol.exe -b"
  ```
  It runs every 30 seconds, only while HellDeck is open.
- **Wired**: names listed in `"wired"` show as plain *Wired* tiles.

### Claude usage

- **Today's tokens** come from Claude Code's local logs (`%USERPROFILE%\.claude\projects`, or `CLAUDE_CONFIG_DIR`). Nothing is sent anywhere.
- **Plan limits** (session and weekly %): there's no official public API for these, so HellDeck reads them from a small JSON file you can keep updated however you like (a script, a scheduled task, by hand):
  ```json
  {
    "plan": "Max",
    "session_percent": 41,
    "session_resets": "resets in 2h 18m",
    "weekly_percent": 63,
    "weekly_resets": "resets Thu 14:00"
  }
  ```
  Point `"claude": { "limits_file": "C:\\path\\to\\claude-limits.json" }` at it.

### Clepsidra downloads

The bottom-right card has two tabs, **Downloads** and **Today**. It switches to Downloads by itself while something is downloading. Each row shows the name, a progress bar, the percentage, downloaded / total size, speed and time left. Torbox jobs get a small **TB** tag. Click a row to bring Clepsidra up.

The first time, Clepsidra shows a notification asking **"Show your downloads in HellDeck?"**. Click Allow once. HellDeck only reads the list; it can't add, pause or delete anything. This needs a Clepsidra build with the `/v1/transfers` bridge endpoint (Clepsidra PR #1). Older versions show *Update Clepsidra* on the card.

`"clepsidra": { "enabled": true, "path": "" }`. Set `path` to `Clepsidra.exe` if you want the card to open Clepsidra when it isn't running and HellDeck can't find a shortcut for it.

### Wallpapers

Click the folder button to pick your wallpaper folder. Click a thumbnail to apply it to every monitor. `fit` is one of `fill`, `fit`, `stretch`, `center`, `span`, `tile`. The *Shuffle* chip cycles off → 15 min → 30 min → 1 h → 3 h.

### Look

`theme.accent`, `theme.panel` (panel color), `theme.panel_alpha` (lower = more blur shows through), `theme.acrylic`, `theme.scale` (on top of Windows display scaling), `theme.animation` / `theme.animation_ms`, `language` (`en` or `pt`), `clock_24h`.

## Taskbar style

To give the real Windows taskbar the HellDeck look (one floating, centred, rounded pill holding your apps, search and the tray, in HellDeck's colours, with accent-coloured running indicators):

1. Install [Windhawk](https://windhawk.net), then the mod **Windows 11 Taskbar Styler** inside it.
2. Run **HellDeck taskbar style** from the Start menu folder (or `helldeck.exe --taskbar-style`). It copies a style built from *your* `theme.accent` / `theme.panel` colours.
3. In the mod's **Settings** tab choose **Textual mode**, replace everything with the clipboard and click **Save settings**.
4. Optional: install the mod **Taskbar height and icon size** and set the height to 52 for more room around the pill.

The style is self-contained (it doesn't use one of the mod's built-in themes). A copy with the default colours is in [`docs/taskbar-style.yaml`](docs/taskbar-style.yaml). To undo it, disable the mod.

HellDeck doesn't modify Explorer itself: restyling the taskbar means running code inside explorer.exe, and Windhawk is the safe, well-tested way to do that.

## Updates

HellDeck checks GitHub Releases about once a day (one small request, nothing else is sent). When there's a new version, an **Update available** chip appears. Click it and HellDeck downloads the zip, **verifies its SHA-256**, swaps the exe and restarts itself. Set `"auto_install": true` to skip the click, or `"check": false` to turn checks off.

## Building

```powershell
cargo build --release
# target\release\helldeck.exe
```

Requires Rust 1.80+ with the MSVC toolchain.

**Releasing:** bump `version` in `Cargo.toml`, push, then either open **Actions › Release › Run workflow**, or push a matching tag (`git tag v0.1.1 && git push origin v0.1.1`). The workflow builds, zips, checksums and publishes the release that the updater and installer use.

## Troubleshooting

- **Logs:** `%APPDATA%\HellDeck\helldeck.log`
- **Win key opens the normal Start menu:** another tool (StartAllBack, Start11, Open-Shell, PowerToys remaps) may be handling the key first. Use `beside_start` or `hotkey_only`, or turn the other tool's Win-key option off.
- **iPhone shows Offline:** open LocalSend on the phone, check both devices are on the same Wi-Fi, and check the firewall rule *HellDeck LocalSend* exists (re-run `--install` to recreate it).

## Credits

Inspired by **[StartHub](https://github.com/Alexsander720/starthub)** by Alexsander720, a 3-panel Python dashboard around the Windows 11 Start menu. HellDeck is an independent rewrite in Rust with its own design, widgets and code. No StartHub code is used. Thanks for the idea!

Also built on [tiny-skia](https://github.com/RazrFalcon/tiny-skia), [fontdue](https://github.com/mooman219/fontdue), [windows-rs](https://github.com/microsoft/windows-rs) and the [LocalSend protocol](https://github.com/localsend/protocol).

## License

MIT
