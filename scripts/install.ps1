# HellDeck installer: downloads the latest release, checks its SHA-256 and installs per-user.
# Usage (PowerShell):  irm https://github.com/hellcathisonfire/helldeck/releases/latest/download/install.ps1 | iex
$ErrorActionPreference = 'Stop'
$repo = 'hellcathisonfire/helldeck'

Write-Host 'HellDeck: finding the latest release...'
$rel = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'HellDeck-Installer' }
$zip = $rel.assets | Where-Object { $_.name -like '*.zip' } | Select-Object -First 1
$sha = $rel.assets | Where-Object { $_.name -eq "$($zip.name).sha256" } | Select-Object -First 1
if (-not $zip) { throw 'No zip found in the latest release.' }

$tmp = Join-Path $env:TEMP "helldeck-install"
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $tmp | Out-Null
$zipPath = Join-Path $tmp $zip.name
Write-Host "Downloading $($zip.name)..."
Invoke-WebRequest $zip.browser_download_url -OutFile $zipPath -UseBasicParsing

if ($sha) {
    # Save to a file and read it as text: Windows PowerShell 5.1 returns .sha256 downloads as raw bytes.
    $shaPath = Join-Path $tmp $sha.name
    Invoke-WebRequest $sha.browser_download_url -OutFile $shaPath -UseBasicParsing
    $expected = ((Get-Content $shaPath -Raw).Trim() -split '\s+')[0].ToLower()
    $actual = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()
    if ($expected -ne $actual) { throw "Checksum mismatch (expected $expected, got $actual)." }
    Write-Host 'Checksum OK.'
}

Expand-Archive $zipPath -DestinationPath $tmp -Force
$exe = Get-ChildItem $tmp -Recurse -Filter helldeck.exe | Select-Object -First 1
if (-not $exe) { throw 'helldeck.exe missing from the zip.' }
Unblock-File $exe.FullName
Start-Process $exe.FullName -ArgumentList '--install' -Wait
Write-Host 'Done. Tap the Windows key.'
