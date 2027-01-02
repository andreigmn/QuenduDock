#!/usr/bin/env bash
# Package the updater's exact bundle, then exercise a Finder-style install.
set -euo pipefail
zip=$1
install_dir=$2
arch=$(uname -m)
test "$(basename "$zip")" = "QuenduDock-macOS-$arch.zip"
dmg="${zip%.zip}.dmg"
tmp=$(mktemp -d)
mkdir "$tmp/image" "$tmp/mount" "$install_dir"
ditto -x -k "$zip" "$tmp/unpacked"
app=QuenduDock.app
bin=$app/Contents/MacOS/QuenduDock
mv "$tmp/unpacked/$app" "$tmp/image/"
ln -s /Applications "$tmp/image/Applications"
hdiutil create -quiet -volname QuenduDock -fs HFS+ -srcfolder "$tmp/image" -format UDZO "$dmg"
hdiutil verify "$dmg"
hdiutil attach -readonly -nobrowse -mountpoint "$tmp/mount" "$dmg"
trap 'hdiutil detach "$tmp/mount"' EXIT
test "$(readlink "$tmp/mount/Applications")" = /Applications
ditto "$tmp/mount/$app" "$install_dir/$app"
hdiutil detach "$tmp/mount"
trap - EXIT
cmp "$tmp/image/$bin" "$install_dir/$bin"
test "$(lipo -archs "$install_dir/$bin")" = "$arch"
codesign --verify --deep --strict "$install_dir/$app"
QD_SMOKE=1 QD_CAPTURE="$tmp/window.png" python3 -c 'import subprocess,sys; subprocess.run([sys.argv[1]],timeout=60,check=True)' "$install_dir/$bin"
test -s "$tmp/window.png"
echo "Verified DMG install and launch on $arch"
