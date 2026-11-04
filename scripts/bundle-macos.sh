#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Build the macOS app on a Mac." >&2
  exit 1
fi
cargo build --release --locked
APP="dist/Tackle.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/tackle "$APP/Contents/MacOS/tackle"
cp assets/Info.plist "$APP/Contents/Info.plist"
cp assets/fonts/PlusJakartaSans-OFL.txt "$APP/Contents/Resources/PlusJakartaSans-OFL.txt"
cp assets/fonts/JetBrainsMono-OFL.txt "$APP/Contents/Resources/JetBrainsMono-OFL.txt"
cp assets/Tackle.icns "$APP/Contents/Resources/Tackle.icns"
# Keep using the same certificate across builds to preserve Keychain approvals.
# Ad-hoc signatures identify the binary by its hash, which changes on rebuild.
CODESIGN_IDENTITY="${TACKLE_CODESIGN_IDENTITY:--}"
codesign --force --deep --sign "$CODESIGN_IDENTITY" "$APP"
codesign --verify --deep --strict "$APP"
touch "$APP"
ditto -c -k --sequesterRsrc --keepParent "$APP" dist/Tackle-macOS.zip
echo "Built $APP and dist/Tackle-macOS.zip"
echo "Launch with: open dist/Tackle.app"
if [[ "$CODESIGN_IDENTITY" == "-" ]]; then
  echo "Ad-hoc signed: rebuilds may prompt for Keychain access again."
  echo "Set TACKLE_CODESIGN_IDENTITY to a stable code-signing identity to retain approvals."
fi
