#!/usr/bin/env bash
# GenHub build - manual MSVC env setup (bypasses vcvarsall.bat which calls wmic.exe)
# Critical: MSVC bin MUST come before Git's /usr/bin, otherwise rustc picks GNU coreutils
# `link` (33KB, /c/Program Files/Git/usr/bin/link.exe) instead of MSVC link.exe (3.2MB)
# -> "link: missing operand after '\377\376' / Try 'link --help'" failure.
set -euo pipefail

MSVC_BIN="/c/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools/MSVC/14.44.35207/bin/HostX64/x64"
SDK_BIN="/c/Program Files (x86)/Windows Kits/10/bin/10.0.26100.0/x64"
MSVC_W='C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207'
SDK_W='C:\Program Files (x86)\Windows Kits\10'
SDKVER=10.0.26100.0

export LIB="$MSVC_W\\lib\\x64;$SDK_W\\Lib\\$SDKVER\\ucrt\\x64;$SDK_W\\Lib\\$SDKVER\\um\\x64"
export INCLUDE="$MSVC_W\\include;$SDK_W\\Include\\$SDKVER\\ucrt;$SDK_W\\Include\\$SDKVER\\um;$SDK_W\\Include\\$SDKVER\\shared;$SDK_W\\Include\\$SDKVER\\winrt"

# MSVC + SDK bin FIRST so link.exe / rc.exe / mt.exe resolve to MSVC
export PATH="$MSVC_BIN:$SDK_BIN:/e/Nodejs/nodejs:$PATH"

PROJECT_ROOT=/d/codexhubcn/cc-switch-clone
PORTABLE_DIR="$PROJECT_ROOT/GenHub-0.2.1-portable"

echo "[0/5] link.exe resolves to:"
type -a link.exe 2>/dev/null | head -1
echo "[0/5] node: $(node -v 2>/dev/null || echo MISSING)"
echo "[0/5] LIB set: ${LIB:0:60}..."
echo ""

cd "$PROJECT_ROOT"

echo "[1/5] pnpm run build (frontend)..."
pnpm run build 2>&1 | tail -5 || { echo "FRONTEND BUILD FAILED"; exit 1; }

# Auto-inject the signing key so the tauri *bundler* signs the NSIS installer.
# NOTE: the bundler only reads TAURI_SIGNING_PRIVATE_KEY (key *content*); the
# *-PATH variant is only honoured by `tauri signer sign`, not by `tauri build`.
KEY_FILE="$PROJECT_ROOT/.tauri/genhub-updater.key"
if [ -f "$KEY_FILE" ]; then
  export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY_FILE")"
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
  echo "[1.5/5] Signing key loaded from $KEY_FILE"
else
  echo "[1.5/5] WARNING: no signing key at $KEY_FILE -> installer will be UNSIGNED"
fi

echo ""
echo "[2/5] pnpm tauri build --bundles nsis (~3-5 min)..."
# Signing failure returns non-zero but the exe/NSIS are already written.
# Do NOT let `set -e` kill us here or staging below never runs.
set +e
pnpm tauri build --bundles nsis
TAURI_EXIT=$?
set -e
echo "[2/5] tauri build exit: $TAURI_EXIT"
echo ""

RELEASE_DIR="$PROJECT_ROOT/src-tauri/target/release"
# NOTE: cargo emits `app.exe` (crate name), NOT GenHub.exe. We copy it out as GenHub.exe.
APP_EXE="$RELEASE_DIR/app.exe"
APP_DLL="$RELEASE_DIR/app_lib.dll"

if [ ! -f "$APP_EXE" ] || [ ! -f "$APP_DLL" ]; then
  echo "ERROR: GenHub.exe / app_lib.dll missing at $RELEASE_DIR"
  exit 2
fi

echo "[3/5] Staging portable to $PORTABLE_DIR ..."
rm -rf "$PORTABLE_DIR"
mkdir -p "$PORTABLE_DIR"
cp "$APP_EXE" "$PORTABLE_DIR/GenHub.exe"
cp "$APP_DLL" "$PORTABLE_DIR/"

echo ""
echo "[4/5] Build artifacts:"
for f in "$PORTABLE_DIR"/*; do
  printf "  %s\n    SHA256 %s\n    %s bytes\n" "$f" "$(sha256sum "$f" | cut -d' ' -f1)" "$(stat -c %s "$f")"
done

echo ""
echo "[5/5] NSIS installer:"
# Must match the CURRENT version. A bare GenHub_*-setup.exe glob sorts
# alphabetically and picks 0.1.10 over 0.3.0 -> reports the wrong hash.
APP_VERSION=$(grep -m1 '"version"' "$PROJECT_ROOT/src-tauri/tauri.conf.json" | sed 's/.*"\([0-9][0-9.]*\)".*/\1/')
echo "      (app version: $APP_VERSION)"
NSIS_EXE=$(ls -1t "$RELEASE_DIR"/bundle/nsis/GenHub_"${APP_VERSION}"_*-setup.exe 2>/dev/null | head -1 || true)
if [ -n "$NSIS_EXE" ]; then
  printf "  %s\n    SHA256 %s\n    %s bytes\n" "$NSIS_EXE" "$(sha256sum "$NSIS_EXE" | cut -d' ' -f1)" "$(stat -c %s "$NSIS_EXE")"
else
  echo "  (none produced - signing/other step failed)"
fi

echo ""
echo "Done. Portable: $PORTABLE_DIR/GenHub.exe"
