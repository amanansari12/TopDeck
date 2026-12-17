param(
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path

# Ensure MSVC / Windows SDK tools are available if not already launched from Developer PowerShell
if (-not (Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $vsRoot = "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC"
    if (Test-Path $vsRoot) {
        $msvc = (Get-ChildItem $vsRoot | Sort-Object Name -Descending | Select-Object -First 1).FullName
        $sdk = "C:\Program Files (x86)\Windows Kits\10"
        $ver = (Get-ChildItem "$sdk\bin" | Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } | Sort-Object Name -Descending | Select-Object -First 1).Name
        $env:PATH = "$msvc\bin\Hostx64\x64;$sdk\bin\$ver\x64;$env:USERPROFILE\.cargo\bin;" + $env:PATH
        $env:LIB = "$msvc\lib\x64;$sdk\Lib\$ver\um\x64;$sdk\Lib\$ver\ucrt\x64"
        $env:INCLUDE = "$msvc\include;$sdk\Include\$ver\ucrt;$sdk\Include\$ver\um;$sdk\Include\$ver\shared"
    }
}

Write-Host "==> Building TopDeck v$Version (release)..."
Push-Location $Root
cargo build --release --offline
Pop-Location

Write-Host "==> Building TopDeck Windows Setup..."
Push-Location (Join-Path $Root "installer")
cargo build --release --offline
Pop-Location

$DistDir = Join-Path $Root "dist"
$StageDir = Join-Path $DistDir "portable-staging"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
if (Test-Path $StageDir) { Remove-Item $StageDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

$SetupOut = Join-Path $DistDir "TopDeck-Setup-$Version-win64.exe"
$ZipOut   = Join-Path $DistDir "TopDeck-$Version-win64-portable.zip"

Copy-Item (Join-Path $Root "installer\target\release\topdeck-setup.exe") $SetupOut -Force
Copy-Item (Join-Path $Root "target\release\topdeck.exe") (Join-Path $StageDir "TopDeck.exe") -Force
Copy-Item (Join-Path $Root "README.md") (Join-Path $StageDir "README.md") -Force

if (Test-Path $ZipOut) { Remove-Item $ZipOut -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($StageDir, $ZipOut, [System.IO.Compression.CompressionLevel]::Optimal, $false)
Remove-Item $StageDir -Recurse -Force

Write-Host ""
Write-Host "Packaged successfully:"
Get-ChildItem $DistDir | ForEach-Object { Write-Host (" - {0} ({1:N0} KB)" -f $_.FullName, ($_.Length / 1KB)) }
