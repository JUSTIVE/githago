#!/bin/sh
# Builds githago.app: the release binary, its Info.plist and its icon
# (rendered from assets/icon.svg), signed so it launches on this Mac.
#
#   scripts/bundle.sh            # -> target/bundle/githago.app
#   open target/bundle/githago.app
#
# Environment:
#   BUNDLE_ID      CFBundleIdentifier (default dev.githago.app)
#   BUNDLE_DIR     where githago.app goes (default <repo>/target/bundle)
#   SIGN_IDENTITY  codesign identity (default "-": ad-hoc, this Mac only).
#                  A "Developer ID Application: ..." identity signs for
#                  distribution, with the hardened runtime; notarization
#                  (docs/quality.md H2) is not done here.
#   CARGO_TARGET_DIR is honoured for the build.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
bundle_id=${BUNDLE_ID:-dev.githago.app}
out=${BUNDLE_DIR:-$here/target/bundle}
identity=${SIGN_IDENTITY:--}
target=${CARGO_TARGET_DIR:-$here/target}

# The minimum nsh-platform-macos supports (its README: macOS 14+).
min_macos=14.0
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$here/Cargo.toml" | head -n 1)
# The version is semver (Cargo.toml) and is the build number too: every
# fix bumps the patch, so no two installed builds share one.
build=$version
year=$(date +%Y)

cargo build --release --manifest-path "$here/Cargo.toml"

app=$out/githago.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/githago" "$app/Contents/MacOS/githago"

# The icon: assets/icon.svg at each iconset size, then one .icns.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
iconset=$work/githago.iconset
mkdir "$iconset"
swiftc -O -o "$work/render-icon" "$here/scripts/render-icon.swift"
for size in 16 32 128 256 512; do
  "$work/render-icon" "$here/assets/icon.svg" "$iconset/icon_${size}x${size}.png" "$size"
  "$work/render-icon" "$here/assets/icon.svg" "$iconset/icon_${size}x${size}@2x.png" $((size * 2))
done
iconutil -c icns -o "$app/Contents/Resources/githago.icns" "$iconset"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDisplayName</key>
	<string>githago</string>
	<key>CFBundleExecutable</key>
	<string>githago</string>
	<key>CFBundleIconFile</key>
	<string>githago</string>
	<key>CFBundleIdentifier</key>
	<string>$bundle_id</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>githago</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>CFBundleVersion</key>
	<string>$build</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.developer-tools</string>
	<key>LSMinimumSystemVersion</key>
	<string>$min_macos</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSPrincipalClass</key>
	<string>NSApplication</string>
	<key>NSHumanReadableCopyright</key>
	<string>Copyright © $year githago contributors. MIT License.</string>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist" >/dev/null

# Ad-hoc ("-") unless SIGN_IDENTITY names a real identity, which also
# gets the hardened runtime that notarization requires. The bundle holds
# one executable and no nested code, so a real identity signs it alone:
# --deep is not for distribution signing (Apple, TN2206).
if [ "$identity" = "-" ]; then
  codesign --force --deep -s - "$app"
else
  codesign --force --options runtime --timestamp -s "$identity" "$app"
fi
codesign -v "$app"

echo "$app ($version, $bundle_id)"
