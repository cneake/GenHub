# Build GenHub portable + NSIS installer
# Run in PowerShell from this directory:
#   .\build-portable.ps1
# Requires: E:\Nodejs\nodejs on PATH (set TAURI_SIGNING_PRIVATE_KEY if you want signed NSIS)

$ErrorActionPreference = "Stop"

$nodeDir = "E:\Nodejs\nodejs"
$projectRoot = $PSScriptRoot
$portableDir = Join-Path $projectRoot "GenHub-0.3.0-portable"

# 1. Put node on PATH for pnpm
$env:PATH = "$nodeDir;$env:PATH"
Write-Host "[1/5] Node on PATH: $(& "$nodeDir\node.exe" -v)"

# 2. Frontend bundle
Set-Location $projectRoot
Write-Host "[2/5] pnpm run build (frontend)..."
& pnpm run build
if ($LASTEXITCODE -ne 0) { throw "frontend build failed ($LASTEXITCODE)" }

# 3. Tauri build
Write-Host "[3/5] pnpm tauri build --bundles nsis (this takes ~3-5 min)..."
& pnpm tauri build --bundles nsis
$tauriExit = $LASTEXITCODE
Write-Host "tauri build exit: $tauriExit (signing may fail, exe is fine)"

# 4. Stage portable exe + dll
$releaseDir = Join-Path $projectRoot "src-tauri\target\release"
$appExe = Join-Path $releaseDir "GenHub.exe"
$appDll = Join-Path $releaseDir "app_lib.dll"

if (!(Test-Path $appExe) -or !(Test-Path $appDll)) {
    Write-Host "ERROR: GenHub.exe / app_lib.dll missing at $releaseDir" -ForegroundColor Red
    exit 2
}

if (Test-Path $portableDir) {
    Remove-Item -Recurse -Force $portableDir
}
New-Item -ItemType Directory -Path $portableDir | Out-Null
Copy-Item $appExe $portableDir -Force
Copy-Item $appDll $portableDir -Force

# 5. Print absolute paths and hashes
Write-Host "[4/5] Build artifacts:"
$items = Get-ChildItem $portableDir
foreach ($it in $items) {
    $h = (Get-FileHash $it.FullName -Algorithm SHA256).Hash
    $size = "{0:N0}" -f $it.Length
    Write-Host ("  {0}  {1}  {2} bytes" -f $it.FullName, $h, $size)
}

# NSIS installer (if produced)
$nsisExe = Get-ChildItem (Join-Path $projectRoot "src-tauri\target\release\bundle\nsis") -Filter "GenHub_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($nsisExe) {
    $h = (Get-FileHash $nsisExe.FullName -Algorithm SHA256).Hash
    $size = "{0:N0}" -f $nsisExe.Length
    Write-Host ""
    Write-Host "[5/5] NSIS installer (may be unsigned):"
    Write-Host ("  {0}  {1}  {2} bytes" -f $nsisExe.FullName, $h, $size)
} else {
    Write-Host ""
    Write-Host "[5/5] No NSIS installer produced (signing or other step failed)." -ForegroundColor Yellow
}

Write-Host ""
Write-Host "Done. Portable run: $portableDir\GenHub.exe"
