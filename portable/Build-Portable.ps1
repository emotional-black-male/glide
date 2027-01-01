param([string]$Name='Glide-Portable')
$ErrorActionPreference='Stop'
if($Name -notmatch '^[A-Za-z0-9][A-Za-z0-9_-]{0,60}$'){throw 'Invalid package name'}
$root=Split-Path -Parent $PSScriptRoot
$changes=@(git -C $root status --porcelain); if($LASTEXITCODE -ne 0 -or $changes.Count){throw 'Build from a clean committed checkout before packaging.'}
$release=Join-Path $root 'release'
$d=Join-Path $release $Name
if(Test-Path -LiteralPath $d){throw 'Package already exists; choose a new name to preserve the original.'}
New-Item -ItemType Directory -Path $d -Force|Out-Null
foreach($n in 'Glide.exe','GlidePanel.exe'){
  Copy-Item -LiteralPath (Join-Path $root "target\release\$n") -Destination $d
}
foreach($n in 'Start-Glide.cmd','Stop-Glide.cmd','NativeCursor.cs','README.txt'){
  Copy-Item -LiteralPath (Join-Path $PSScriptRoot $n) -Destination $d
}
$loader=Join-Path $root 'installer\WebView2Loader.dll'
$signature=Get-AuthenticodeSignature -LiteralPath $loader
if($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation'){throw 'WebView2 loader must be signed by Microsoft.'}
Copy-Item -LiteralPath $loader -Destination $d
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $d 'LICENSE.txt')
Copy-Item -LiteralPath (Join-Path $root 'assets\Onest-OFL.txt') -Destination (Join-Path $d 'Font-LICENSE.txt')
$files=[ordered]@{}
foreach($n in 'Glide.exe','GlidePanel.exe','WebView2Loader.dll','NativeCursor.cs','Start-Glide.cmd','Stop-Glide.cmd','README.txt','LICENSE.txt','Font-LICENSE.txt'){
  $files[$n]=(Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $d $n)).Hash
}
$commit=(git -C $root rev-parse HEAD).Trim()
if($LASTEXITCODE -ne 0){throw 'Cannot resolve source commit'}
[ordered]@{commit=$commit; files=$files} | ConvertTo-Json -Depth 3 | Set-Content -Encoding ASCII -LiteralPath (Join-Path $d 'manifest.json')
Write-Host "Portable package: $d"
