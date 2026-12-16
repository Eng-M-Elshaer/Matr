#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked
app="dist/Matr.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/assets"
cp target/release/matr "$app/Contents/MacOS/matr"
cp assets/{matr.png,rain-mask.matr,realistic-mask.matr,rain.wav,storm-natural.wav} "$app/Contents/Resources/assets/"
cp NOTICE.txt "$app/Contents/Resources/"
iconset="dist/Matr.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" assets/matr.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" assets/matr.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Matr.icns"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Matr</string>
<key>CFBundleDisplayName</key><string>Matr</string>
<key>CFBundleIdentifier</key><string>com.matr.desktop</string>
<key>CFBundleExecutable</key><string>matr</string>
<key>CFBundleIconFile</key><string>Matr</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.4.0</string>
<key>CFBundleVersion</key><string>0.4.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --deep --sign - "$app"
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/Matr-macos-$(uname -m).zip"

