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

rm -rf "$app_dir"
mkdir -p "$macos_dir"
cp "$package_dir/.build/$config/tokens-menubar" "$macos_dir/tokens-menubar"

cat >"$contents_dir/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleExecutable</key>
  <string>tokens-menubar</string>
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
  <key>LSUIElement</key>
  <true/>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
PLIST

echo "$app_dir"

# Install into /Applications so this menu bar app (no Dock icon) is reachable from
# Spotlight/Finder and can be reopened after Quit, and so launch-at-login registers
# a stable path. Skipped when /Applications isn't writable (e.g. CI).
install_dir="/Applications/$app_name.app"
if [ -w /Applications ]; then
  rm -rf "$install_dir"
  cp -R "$app_dir" "$install_dir"
  echo "Installed to $install_dir"
else
  echo "Skipped /Applications install (/Applications not writable)"
fi
