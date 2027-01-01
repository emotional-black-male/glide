<div align="center">

<p><img src="docs/hero.png" width="100%" alt="Glide. A liquid glass mouse cursor for Windows that glides."></p>

[![Latest version](https://img.shields.io/github/v/release/fr4gout/glide?style=flat-square&label=version&labelColor=1b1f28&color=56617a)](https://github.com/fr4gout/glide/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-56617a?style=flat-square&labelColor=1b1f28)
![Made with Rust](https://img.shields.io/badge/made%20with-Rust-56617a?style=flat-square&labelColor=1b1f28)
[![MIT licence](https://img.shields.io/badge/licence-MIT-56617a?style=flat-square&labelColor=1b1f28)](LICENSE)

Your normal cursor jumps. Glide flows, with a soft, springy motion,<br>and your clicks still land exactly where you point.

<a href="https://github.com/fr4gout/glide/releases/latest"><img src="docs/download.png" width="220" alt="Download Glide"></a>

[Features](#features) · [Install](#install) · [Shortcuts](#shortcuts) · [Privacy](#privacy) · [Build it yourself](#build-it-yourself)

<img src="docs/glide.webp" width="100%" alt="The cursor gliding around, changing shape and material, with a focus timer and badges">

</div>

## Features

### Four materials

Glass bends what is behind it. Glass clicks now send a small refracting water-drop wave, with a returning trough and a soft directional relief if no safe capture is available. Metal uses the sculpted wave; Ink, Clay and High Contrast retain their distinctive click effects. Badges and the focus timer still match the chosen material.

<img src="docs/cards.png" width="100%" alt="The cursor in glass, metal, ink and clay">

### Every cursor glides

Not only the arrow. The hand, text, loading, zoom, grab, move and resize cursors are all redrawn.

<img src="docs/cursors.png" width="100%" alt="Arrow, hand, text, loading, done, zoom in and out, open and grabbing hand, move, resize, not allowed, crosshair, help and up arrow in glass">

### Easy to see

**High contrast** is a black and white cursor with a thick edge that shows on anything. It turns around by itself over dark things.

<img src="docs/contrast.png" width="100%" alt="High contrast cursors on something light and something dark">

**Real mouse position** puts a small dot on the exact spot while the cursor catches up. **Badges** tell you things right beside it.

<img src="docs/dot.png" width="100%" alt="A dot ahead of the glass cursor, and the Typing badge beside the text cursor">

### And the small things

| Feature | What it does |
|:--|:--|
| **Three feels** | Crisp, Smooth or Liquid, with a slider for how much it glides |
| **Any size** | From 50% to 300% |
| **Badges** | Typing, Caps Lock, copied, keyboard language and your mic, even when you are muted in Discord and other call apps |
| **Focus timer** | A drop of water next to the cursor that slowly empties |
| **Scroll bead** | The cursor stretches and a small bead rolls beside it |
| **Zoom&nbsp;and&nbsp;grab** | A magnifier over pictures you can zoom, and a hand over maps you can drag, in Chrome and Edge |
| **Shake to find** | Lost the cursor? Shake the mouse |
| **Calm** | It breathes when it rests, and fades away while a video plays |

### Light and dark

One window with every option, and a small panel near the clock. Both follow Windows, or the look you choose.

<img src="docs/panel.png" width="100%" alt="The app window in dark and light, and the small panel near the clock">

## Install

1. Download `Glide_..._setup.exe` from the [latest release](https://github.com/fr4gout/glide/releases/latest).
2. Run it. It installs just for you and needs no administrator.
3. Click the Glide icon near the clock for the small panel. For the app window, right-click the icon and choose **Settings**.

> [!NOTE]
> Windows may say "Windows protected your PC", because the installer is not code-signed. Choose **More info**, then **Run anyway**.

**You need** 64-bit Windows 10 or 11. The panel uses Microsoft Edge WebView2, which Windows 11 already has.

**This fork is offline-only.** It never downloads or launches an upstream installer. Obtain a reviewed build from the fork and verify its published hashes before replacing the local binaries.

## Shortcuts

| Keys | What they do |
|:--|:--|
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>G</kbd> | Glide on or off |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>+</kbd> or <kbd>-</kbd> | Bigger or smaller |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>F</kbd> | Start or stop the focus timer |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>M</kbd> | Mute or unmute the microphone |

You can switch off each of them, or all at once, in the app window under **App**.

On some keyboards one of these types a letter or a common sign, such as <kbd>AltGr</kbd> + <kbd>+</kbd> for `]` in Italian. Glide leaves that shortcut to your keyboard. Everything here except the microphone is also in the menu of the icon near the clock.

## Privacy

Nothing about you leaves your PC.

- **Microphone:** Glide never listens to it. While an app uses it, Glide looks for that app's mute button, the way screen readers do, and reads only whether it is on. You can turn this off under Badges.
- **Keyboard:** the typing badge only knows that keys are being pressed, not which ones. Glide never reads what you copy.
- **Screen:** the glass looks at the screen around the cursor only to draw itself. Nothing is saved.
- **Internet:** this fork has no application updater, analytics, external panel content or upload functionality. The panel uses bundled assets and denies external navigation, downloads and web permissions. Microsoft WebView2 and Windows have their own servicing/diagnostics policies; this is not an OS-wide network block.
- **Optional badges:** microphone status, keyboard activity, caps, language, clipboard change and microphone shortcut are off by default. The glass effect processes screen pixels in memory. It does not save or transmit screenshots.

## Good to know

<details>
<summary><b>Why do some virus scanners flag Glide?</b></summary>
<br>

On 31 December 2026, 3 of 70 scanners on VirusTotal flagged the 1.2.0 installer: Arctic Wolf, Bkav Pro and SecureAge. The others, including Microsoft, Kaspersky, Bitdefender and ESET, found nothing. [See the report](https://www.virustotal.com/gui/file/1d2dbd746842240bcc1b5e43895ba2411b1c33d94639b2c88dec5d18195acf9b).

I believe these are false alarms. Glide is new and not code-signed, and it does things that scanners are careful about: it replaces the Windows cursors, notices mouse and key presses, looks at the screen around the cursor, and (in upstream builds) can update itself. [Privacy](#privacy) says what it does with each of them.

You do not have to take my word for it. All the code is here, and you can [build it yourself](#build-it-yourself). To check that your download is the real one, run this in PowerShell, in the folder you saved it to:

```powershell
Get-FileHash .\Glide_*_setup.exe
```

It should show the same letters and numbers as the `sha256` next to that file on its [release page](https://github.com/fr4gout/glide/releases). Please keep your antivirus on, and download Glide only from this page.

</details>

<details>
<summary><b>Does it show in screenshots, recordings and screen sharing?</b></summary>
<br>

Glide can appear in full-screen recordings and screen sharing. The normal cursor is kept as a real, nonblank system cursor for safety, so a recorder that independently draws it may also show the normal pointer. If you share just one window, choose **One window** in the app window under App. People then see a still Glide cursor, because an app window is recorded without anything on top of it.

</details>

<details>
<summary><b>When do I see my normal cursor?</b></summary>
<br>

In fullscreen games, over unsupported cursors made by other apps, during secure-desktop administrator prompts and other inaccessible desktops, and whenever Glide cannot safely present a replacement. Glide never draws on or attempts to access the secure desktop. A native pointer is also retained during idle video playback instead of fading both pointers to nothing.

Over the Start menu, snap layouts, a taskbar that hides itself and other Windows menus, Glide uses a still picture when it can identify a supported cursor and safely replace it. Otherwise, it leaves the native cursor. Windows keeps those menus above normal apps like Glide.

</details>

<details>
<summary><b>What if Glide crashes?</b></summary>
<br>

Glide requires its independent cursor guard to report ready before concealing the normal pointer. The guard restores the configured Windows cursor when Glide exits or crashes, and also attempts restoration if the renderer stops sending heartbeats while it owns the cursor. If Windows temporarily rejects restoration, the guard retries. Glide does not disable UAC or change the configured cursor scheme to a blank cursor.

</details>

<details>
<summary><b>Does the muted badge work in my language?</b></summary>
<br>

It knows the mute button in English and many other languages, but not every call app has been tested. If the badge does not show in yours, please [open an issue](https://github.com/fr4gout/glide/issues) and say what the button is called.

</details>

## Build it yourself

You need Rust (`x86_64-pc-windows-gnu`), MinGW and NSIS. Then, in Git Bash:

```sh
sh installer/build.sh
```

The installer appears in `release/`.

<details>
<summary><b>What is in each file</b></summary>
<br>

| File | What it holds |
|:--|:--|
| `src/main.rs` | The cursor program |
| `src/glide.rs` | The motion |
| `src/shape.rs` | Cursor outlines, the four materials and high contrast |
| `src/fx.rs` | Tail, clicks, scroll bead, badges and focus drop |
| `src/overlay.rs` | The see-through windows and the screen reader for the glass |
| `src/mic.rs` | Whether you are muted, in Windows or in a call |
| `src/sense.rs` | Browser cursors, typing, Caps Lock, language and copy signals, click sounds |
| `src/settings.rs` | Every setting |
| `src/panel.rs`, `ui/panel.html` | The panel near the clock and the app window |
| `src/panel.rs` | Local settings panel with restricted navigation, IPC and resource permissions |
| `examples/art.rs` | Draws the cursor pictures (`cargo run --release --example art`) |
| `examples/icon.rs` | Draws the app icon |
| `design/readme.html` | The banner, the cards and the button on this page |

</details>

---

<div align="center">

[Report a problem](https://github.com/fr4gout/glide/issues) · [All releases](https://github.com/fr4gout/glide/releases) · [MIT licence](LICENSE)

<sub>The font is Onest, under the SIL Open Font License.</sub>

</div>

## Windows installer (ARAXYS fork)

For an installed version instead of a portable session, use the verified
payload in release/Glide-Portable and build the per-user setup with
installer/Build-ARAXYS.ps1 -MakeNsis <path-to-makensis.exe>. This produces
release/Glide-Installer/Glide-Setup.exe with its SHA-256 and source manifest.
Install for the current user only, with no elevation; the startup component
starts Glide when you sign in. Disable it in the Glide panel or Windows Startup
Apps. Uninstall Glide ARAXYS in Windows Settings > Apps > Installed apps;
the native cursor returns and preferences are retained. Quit other Glide
copies first. The setup is an unsigned development build: do not bypass
Windows security warnings or settings.
