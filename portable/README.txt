GLIDE - OFFLINE PORTABLE EDITION (Windows 10/11, 64-bit)

1. Double-click Start-Glide.cmd. No setup, administrator rights or reboot.
2. Ctrl+Alt+G switches between glass and the normal Windows cursor.
3. Double-click Stop-Glide.cmd or right-click the tray icon and select Quit.
4. To change settings, click the Glide tray icon. Optional badges are off by default.

This folder is portable; keep all files together. The private profile is created
here after launch. Do not share the profile folder. Start-Glide.cmd checks the
two program and Microsoft-signed WebView2 loader hashes; Stop-Glide.cmd checks its restore helper. Manifest hashes
detect unintended changes, not a maliciously replaced manifest. These are
unsigned development binaries; only use a build from a trusted source and
verify it against an independently obtained SHA-256 hash. Never disable
Defender, SmartScreen, UAC or PowerShell policy to run them.

No administrator permission, network updater, telemetry code or installer is
required. WebView2 is used for the local settings panel and is maintained by
Microsoft. The glass effect samples the display in memory; nothing is uploaded
by Glide. Optional activity badges can be enabled in the panel. Do not enable
Start with Windows when using this portable folder; use the CMD launcher after
sign-in instead. This package does not register itself at sign-in.

If a different Glide instance is already running, quit that build first.
If the layer stalls, its watchdog restores the native pointer; use the tray's
Quit or Ctrl+Alt+G if needed. No existing Windows cursor scheme is overwritten.
