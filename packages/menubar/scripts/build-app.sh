#!/usr/bin/env bash
set -euo pipefail

package_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$package_dir"

# Build config: `debug` (default, fast) or `release` (smaller, for installing).
config="${1:-debug}"
swift build -c "$config"

app_name="Tokens"
app_dir="$package_dir/.build/$app_name.app"
contents_dir="$app_dir/Contents"
macos_dir="$contents_dir/MacOS"
resources_dir="$contents_dir/Resources"

rm -rf "$app_dir"
mkdir -p "$macos_dir" "$resources_dir"
cp "$package_dir/.build/$config/tokens-menubar" "$macos_dir/tokens-menubar"

# Generate AppIcon.icns from the source PNG into the app bundle, so the repo only
# carries the small source image (not a ~1.4MB .icns binary).
iconset="$(mktemp -d)/AppIcon.iconset"
mkdir -p "$iconset"
icon_src="$package_dir/Resources/AppIcon-source.png"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$icon_src" --out "$iconset/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size * 2))" "$((size * 2))" "$icon_src" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$resources_dir/AppIcon.icns"

# Note: no LSUIElement key. The app sets its activation policy to .accessory at
# launch (see TokensMenuBarApp), which keeps it out of the Dock *and* still lets
# Spotlight/Finder find it — LSUIElement would hide it from Spotlight entirely.
cat >"$contents_dir/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleExecutable</key>
  <string>tokens-menubar</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>ci.tokens.menubar</string>
  <key>CFBundleName</key>
  <string>Tokens</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
PLIST

echo "$app_dir"

# Install into /Applications so this menu bar app is reachable from Spotlight/
# Finder and can be reopened after Quit, and so launch-at-login registers a stable
# path. Skipped when /Applications isn't writable (e.g. CI).
install_dir="/Applications/$app_name.app"
if [ -w /Applications ]; then
  rm -rf "$install_dir"
  cp -R "$app_dir" "$install_dir"
  echo "Installed to $install_dir"
else
  echo "Skipped /Applications install (/Applications not writable)"
fi
