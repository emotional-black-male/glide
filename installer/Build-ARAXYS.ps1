param([Parameter(Mandatory=$true)][string]$MakeNsis)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$payload=Join-Path $root 'release\Glide-Portable'
$manifest=Get-Content -Raw -LiteralPath (Join-Path $payload 'manifest.json')|ConvertFrom-Json
foreach($name in 'Glide.exe','GlidePanel.exe','WebView2Loader.dll','NativeCursor.cs','Stop-Glide.cmd','LICENSE.txt','Font-LICENSE.txt'){
    $path=Join-Path $payload $name
    $expected=$manifest.files.PSObject.Properties[$name].Value
    if(!$expected -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $expected){throw "Payload integrity check failed: $name"}
}
$signature=Get-AuthenticodeSignature -LiteralPath (Join-Path $payload 'WebView2Loader.dll')
if($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation'){throw 'WebView2 loader signature not verified'}
$out=Join-Path $root 'release\Glide-Installer'
New-Item -ItemType Directory -Path $out -Force | Out-Null
if(Test-Path -LiteralPath (Join-Path $out 'Glide-Setup.exe')){throw 'Move the prior installer out of the release folder first.'}
& $MakeNsis /V3 (Join-Path $PSScriptRoot 'glide-araxys.nsi')
if($LASTEXITCODE -ne 0){throw 'NSIS compilation failed'}
$setup=Join-Path $out 'Glide-Setup.exe'
$hash=Get-FileHash -LiteralPath $setup -Algorithm SHA256
"$($hash.Hash)  Glide-Setup.exe" | Set-Content -Encoding ASCII (Join-Path $out 'SHA256SUMS.txt')
"Payload source commit: $($manifest.commit)" | Set-Content -Encoding ASCII (Join-Path $out 'SOURCE.txt')
Write-Output "$($hash.Hash) $setup"
