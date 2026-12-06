#!/bin/zsh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VERSION="$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)"
if [[ -z "$VERSION" ]]; then
  echo "cannot read package version from Cargo.toml" >&2
  exit 1
fi

echo "Building Jarvis $VERSION"
cargo build --release --target x86_64-apple-darwin --bin jarvis
cargo build --release --target aarch64-apple-darwin --bin jarvis

APP="$ROOT/dist/Jarvis.app"
DMG="$ROOT/dist/Jarvis.dmg"
rm -rf "$APP" "$DMG"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

lipo -create \
  "$ROOT/target/x86_64-apple-darwin/release/jarvis" \
  "$ROOT/target/aarch64-apple-darwin/release/jarvis" \
  -output "$APP/Contents/MacOS/jarvis"
chmod +x "$APP/Contents/MacOS/jarvis"
cp "$ROOT/assets/jarvis-logo.png" "$APP/Contents/Resources/Jarvis.png"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE"
cp "$ROOT/THIRD_PARTY_NOTICES.txt" "$APP/Contents/Resources/THIRD_PARTY_NOTICES.txt"

ICONSET="$ROOT/dist/Jarvis.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$ROOT/assets/jarvis-logo.png" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$ROOT/assets/jarvis-logo.png" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/Jarvis.icns"
rm -rf "$ICONSET"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>zh_CN</string>
  <key>CFBundleDisplayName</key><string>贾维斯</string>
  <key>CFBundleExecutable</key><string>jarvis</string>
  <key>CFBundleIconFile</key><string>Jarvis.icns</string>
  <key>CFBundleIdentifier</key><string>com.jarvis.desktop</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>贾维斯</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppleEventsUsageDescription</key><string>贾维斯需要读取并控制 Apple Music、Spotify 等播放器。</string>
</dict>
</plist>
PLIST

codesign --force --deep --sign - --identifier com.jarvis.desktop -r='designated => identifier "com.jarvis.desktop"' "$APP" >/dev/null
hdiutil create -volname "贾维斯" -srcfolder "$APP" -ov -format UDZO "$DMG" >/dev/null
echo "$APP"
echo "$DMG"
