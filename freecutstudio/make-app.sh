#!/bin/bash
# Build "Freecut Studio.app", a normal macOS app you can start from Finder, Launchpad or the Dock.
#
#   ./make-app.sh            build it in target/release/bundle/
#   ./make-app.sh --install  build it and put it in ~/Applications (replacing an older one)
#
# Run it again after changing the code to update the app.
set -euo pipefail
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null; then
    # rustup from Homebrew is not on the PATH by default
    export PATH="$(brew --prefix rustup)/bin:$PATH"
fi

NAME="Freecut Studio"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP="target/release/bundle/$NAME.app"

cargo build --release

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/freecutstudio "$APP/Contents/MacOS/freecutstudio"
cp assets/icon/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>                <string>$NAME</string>
    <key>CFBundleDisplayName</key>         <string>$NAME</string>
    <key>CFBundleIdentifier</key>          <string>local.freecut-studio</string>
    <key>CFBundleExecutable</key>          <string>freecutstudio</string>
    <key>CFBundleIconFile</key>            <string>AppIcon</string>
    <key>CFBundlePackageType</key>         <string>APPL</string>
    <key>CFBundleShortVersionString</key>  <string>$VERSION</string>
    <key>CFBundleVersion</key>             <string>$VERSION</string>
    <key>LSMinimumSystemVersion</key>      <string>11.0</string>
    <key>LSApplicationCategoryType</key>   <string>public.app-category.graphics-design</string>
    <key>NSHighResolutionCapable</key>     <true/>
    <!-- No App Nap: a cut keeps streaming at full speed while the window is in the background.
         A throttled app lets the cutter's queue run dry, and then the blade lifts. -->
    <key>NSAppSleepDisabled</key>          <true/>
</dict>
</plist>
EOF

# an ad-hoc signature, so macOS runs a locally built app without complaints
codesign --force --deep --sign - "$APP" >/dev/null 2>&1

echo "Built $APP ($VERSION)"

if [[ "${1:-}" == "--install" ]]; then
    mkdir -p "$HOME/Applications"
    rm -rf "$HOME/Applications/$NAME.app"
    cp -R "$APP" "$HOME/Applications/"
    # tell Finder and the Dock about the (new) icon
    touch "$HOME/Applications/$NAME.app"
    echo "Installed in ~/Applications/$NAME.app"
fi
