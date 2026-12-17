# Build, check, test and package Shop Sheets on Windows.
#   .\build.ps1            build dist\shop-sheets\ and dist\shop-sheets-<version>.zip, then check and test
#   .\build.ps1 -NoTest    build and package only
# Needs: Rust with the wasm32-unknown-unknown target, wasm-tools, and SolidCraft (for solidcraft-cli).
param([switch]$NoTest)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$cli = $env:SOLIDCRAFT_CLI
if (-not $cli) { $cli = (Get-Command solidcraft-cli -ErrorAction SilentlyContinue).Source }
if (-not $cli) { $cli = "C:\Program Files\SolidCraft\solidcraft-cli.exe" }
$version = (Get-Content package\plugin.json -Raw | ConvertFrom-Json).version

cargo test --quiet
if ($LASTEXITCODE) { throw "unit tests failed" }
cargo build --release --target wasm32-unknown-unknown
if ($LASTEXITCODE) { throw "cargo build failed" }

$pkg = "dist\shop-sheets"
if (Test-Path $pkg) { Remove-Item -Recurse -Force $pkg }
New-Item -ItemType Directory -Force $pkg | Out-Null
wasm-tools component new target\wasm32-unknown-unknown\release\shop_sheets.wasm -o "$pkg\shop-sheets.wasm"
if ($LASTEXITCODE) { throw "wasm-tools failed" }
Copy-Item package\plugin.json $pkg
Copy-Item -Recurse package\tests "$pkg\tests"
Copy-Item -Recurse icons "$pkg\icons"

& $cli plugin check $pkg
if ($LASTEXITCODE) { throw "plugin check failed" }
if (-not $NoTest) {
  & $cli plugin test $pkg --require-cases
  if ($LASTEXITCODE) { throw "plugin test failed" }
}

$zip = "dist\shop-sheets-$version.zip"
if (Test-Path $zip) { Remove-Item $zip }
# Windows PowerShell's Compress-Archive writes backslashes into entry names, which SolidCraft
# refuses, so the zip is written entry by entry with forward slashes.
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::Open((Join-Path $PSScriptRoot $zip), "Create")
try {
  foreach ($name in @("plugin.json", "shop-sheets.wasm")) {
    [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $PSScriptRoot (Join-Path $pkg $name)), $name)
  }
  foreach ($icon in Get-ChildItem "$pkg\icons" -Filter *.svg) {
    [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $icon.FullName, "icons/$($icon.Name)")
  }
} finally { $archive.Dispose() }
Write-Host "built $zip"
