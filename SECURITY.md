# Security and privacy of the offline Glide fork

## Threat model

Glide is a normal-user Windows desktop process. Its glass effect needs to sample
a small screen region, and the panel can read a bounded local backdrop. These
operations are transient, in memory. The renderer never opens files containing
clipboard text, browses the user's files, records typed text, captures microphone
audio, opens a listening socket or implements application telemetry. The optional
badges use a clipboard sequence counter, aggregate input timestamps, layout and
mute status. Personal-activity badges and the microphone shortcut default off.
No elevation, driver, service, system-wide keyboard hook, process injection,
security-policy bypass or antivirus exclusions are part of the build.

The renderer launches only its sibling settings executable and its own watchdog.
The settings executable can launch its sibling renderer. This is a portable
user-writable folder: protect it with normal Windows permissions and never run it
from a location writable by someone you do not trust. Local attackers with
equivalent account permissions or a compromised OS are outside this trust model.

## Hardening in this fork

- Removed the original GitHub/curl updater and installer execution code from the
  app. A stored settings file cannot turn updates on. Updates must be reviewed
  and replaced manually. The original maintainer's signing/build tooling is
  developer-only, not included in the portable release.
- Panel navigation and the IPC bridge accept only exact local document origins.
  IPC commands are size-bounded and allowlisted. The exact embedded script is
  pinned by a CSP hash; non-local resources, external connections, forms and
  frames are blocked by CSP. Downloads, new windows and web permissions are
  denied; developer tools are disabled; WebView2 is configured incognito.
- The panel exposes a backdrop only to the tray view, within the local resource
  protocol, with no-store and same-origin response headers. Failed GDI captures
  do not expose a buffer. Backdrops are cleared on panel close.
- Optional clipboard/language/typing/caps checks are skipped when their badges
  are off. No clipboard contents, raw keystroke history or audio is read.
- Native-pointer fallback and watchdog remain in place. No UAC or secure desktop
  weakening. Portable launcher checks SHA-256 before launching and stop helper
  restores the configured Windows cursor scheme. The portable edition does not launch automatically; the per-user ARAXYS installer offers visible, opt-in startup at sign-in and does not require elevation. Uninstall removes only its own startup entry.
- The portable package includes the Microsoft-signed WebView2 loader required by the panel, but not the upstream installer, build tools, Git credentials, personal settings or local QA data.

## Limits and maintenance

This is a source audit and local verification, not a security certification or a
guarantee against future vulnerabilities. Rust dependencies are pinned in
Cargo.lock; run a fresh RustSec audit before each release. At the Jan 1, 2027
review, ttf-parser 0.25.1 had the unmaintained advisory RUSTSEC-2026-0192. Glide
parses only the bundled Onest font; no arbitrary font import is exposed. Plan
migration to a maintained parser before introducing untrusted fonts.

Microsoft WebView2 and Windows have independent network, security servicing and
diagnostic settings; a local CSP does not promise the entire machine is offline.
Keep Windows, WebView2 and security software up to date. Unsigned portable
binaries can be flagged by security products; never bypass Defender, SmartScreen,
or UAC. SHA-256 checks identify the exact tested build, but do not authenticate a
manifest replaced by an attacker. Obtain a trusted hash independently before
sharing or installing. Do not publish any private local profiles or QA artifacts.

## Build and run

Build from the intended clean source commit with the pinned dependencies:
cargo build --locked --release --bins
Use trusted Rust and linker tools, and remap machine-specific source paths for
distributable builds. From the repository, launch portable/Build-Portable.ps1
with PowerShell; it copies the already-built release pair into release/Glide-Portable
and generates a hash manifest. Double-click Start-Glide.cmd to apply the cursor,
Stop-Glide.cmd to restore it, or use Ctrl+Alt+G to toggle. No executable is
committed to the repository by this package builder.

For private security findings, use the repository owner's private reporting
channel rather than posting sensitive proof-of-concept or credentials publicly.
