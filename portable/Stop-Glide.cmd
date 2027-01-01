@echo off
setlocal
set "GLIDE_PACKAGE=%~dp0"
set "PSModulePath=%SystemRoot%\System32\WindowsPowerShell\v1.0\Modules"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $d=$env:GLIDE_PACKAGE; $m=Get-Content -Raw -LiteralPath (Join-Path $d 'manifest.json') | ConvertFrom-Json; $source=Join-Path $d 'NativeCursor.cs'; if((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash -ne $m.files.PSObject.Properties['NativeCursor.cs'].Value){throw 'Restore helper integrity check failed'}; Add-Type -Path $source; $engine=Join-Path $d 'Glide.exe'; $panel=Join-Path $d 'GlidePanel.exe'; $all=@(Get-Process Glide,GlidePanel -ErrorAction SilentlyContinue); if(@($all|Where-Object {$_.Path -notin @($engine,$panel)}).Count){throw 'Another Glide copy is running; quit it from its own tray icon.'}; foreach($cls in 'GlideWindow','GlidePanel','GlideCursor'){ $h=[NativeCursor]::FindWindowW($cls,$null); if($h -ne [IntPtr]::Zero){[uint32]$owner=0; [NativeCursor]::GetWindowThreadProcessId($h,[ref]$owner)|Out-Null; $p=Get-Process -Id $owner -ErrorAction SilentlyContinue; if($p -and $p.Path -in @($engine,$panel)){[NativeCursor]::PostMessageW($h,16,[IntPtr]::Zero,[IntPtr]::Zero)|Out-Null}}}; $until=[DateTime]::UtcNow.AddSeconds(12); do{Start-Sleep -Milliseconds 200; $left=@(Get-Process Glide,GlidePanel -ErrorAction SilentlyContinue)}while($left.Count -and [DateTime]::UtcNow -lt $until); if($left.Count){throw 'Glide is still running. Use Ctrl+Alt+G or right-click the Glide tray icon and choose Quit.'}; if(![NativeCursor]::Restore()){throw 'Windows cursor restoration could not be verified. Use Windows Mouse Settings to reload the cursor scheme.'}; Write-Host 'Native Windows cursor restored.'"
if errorlevel 1 (
  pause
  exit /b 1
)
exit /b 0
