@echo off
setlocal
set "GLIDE_PACKAGE=%~dp0"
set "PSModulePath=%SystemRoot%\System32\WindowsPowerShell\v1.0\Modules"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $d=$env:GLIDE_PACKAGE; $m=Get-Content -Raw -LiteralPath (Join-Path $d 'manifest.json') | ConvertFrom-Json; foreach($n in 'Glide.exe','GlidePanel.exe','WebView2Loader.dll') { $expected=$m.files.PSObject.Properties[$n].Value; if(!$expected -or (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $d $n)).Hash -ne $expected) { throw ('Integrity check failed: '+$n) } }; if(Get-Process Glide,GlidePanel -ErrorAction SilentlyContinue) { throw 'Glide is already running. Quit the existing copy from its tray icon first.' }; $env:APPDATA=Join-Path $d 'profile\roaming'; $env:LOCALAPPDATA=Join-Path $d 'profile\local'; $config=Join-Path $env:APPDATA 'Glide'; New-Item -ItemType Directory -Path $config,$env:LOCALAPPDATA -Force | Out-Null; $settings=Join-Path $config 'settings.txt'; if(!(Test-Path -LiteralPath $settings)) { @('on 1','material 0','bend 1','updates 0','mic 0','copied 0','lang 0','caps 0','typing 0','key_mic 0') | Set-Content -Encoding ASCII -LiteralPath $settings }; Start-Process -FilePath (Join-Path $d 'Glide.exe') -WorkingDirectory $d -ArgumentList '--quiet' -WindowStyle Normal"
if errorlevel 1 (
  echo Glide could not start. No elevation or security bypass was attempted.
  pause
  exit /b 1
)
exit /b 0
