#!/bin/sh
# Build the macOS app bundle and the zip/DMG an alpha tester can install.
set -eu
cd "$(dirname "$0")/.."

VERSION=$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)
ARCH=$(uname -m)
APP="dist/SlickBI.app"

cargo build --release -p slickbi-app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/slickbi "$APP/Contents/MacOS/slickbi"

# The bundle holds one binary: the window, the CLI and (later) the MCP server. Refuse to package an
# app whose command line entry point is missing instead of shipping a second executable later.
"$APP/Contents/MacOS/slickbi" --version >/dev/null

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>SlickBI</string>
  <key>CFBundleDisplayName</key><string>SlickBI</string>
  <key>CFBundleIdentifier</key><string>com.slickbi.app</string>
  <key>CFBundleExecutable</key><string>slickbi</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>SlickBI $VERSION</string>
</dict>
</plist>
PLIST

# Ad-hoc signing is enough for an alpha; testers may still need right-click → Open.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

mkdir -p dist
ditto -c -k --keepParent "$APP" "dist/SlickBI-$VERSION-macos-$ARCH.zip"
hdiutil create -volname "SlickBI" -srcfolder "$APP" -ov -format UDZO \
    "dist/SlickBI-$VERSION-macos-$ARCH.dmg" >/dev/null

echo "Built:"
echo "  $APP"
echo "  dist/SlickBI-$VERSION-macos-$ARCH.zip"
echo "  dist/SlickBI-$VERSION-macos-$ARCH.dmg"
