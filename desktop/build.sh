#!/usr/bin/env bash
set -euo pipefail
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cargo build --locked --release
cd desktop
mkdir -p ../dist/release
dest="$PWD/../dist/release"
arch=$(uname -m)
id=com.quenduhub.QuenduDock
platform=$(uname | tr '[:upper:]' '[:lower:]')
cpu=arm64
if [[ $arch == x86_64 ]]; then cpu=x64; fi
fetch(){
  curl -fsSL --retry 3 "$1" -o "$2"
  echo "$3  $2" | shasum -a 256 -c -
}
case "$platform-$cpu" in
darwin-arm64) sum=84f1ec67f762bcdefc201c230cbbf289259e9e095ff7327094f6a3c9776a9cb2;;
darwin-x64) sum=f95e531c5e2c6ecc4f867b9b8f3e5d636115e4f4cd55b34acc74ff43e6119a5b;;
linux-arm64) sum=25f49e194042f771abd72b5524ed4750112d4da7101a3ee35f788c8ddbe1f447;;
linux-x64) sum=274b637d90afc70e027efac2423161769b4ccc953c3af248d0287af6e6fe5d4c;;
esac
fetch "https://github.com/electron/electron/releases/download/v45.8.3/electron-v45.8.3-$platform-$cpu.zip" electron.zip "$sum"
if [[ $platform == linux ]]; then
  root=AppDir/opt/quendudock
  mkdir -p "$root"
  unzip -q electron.zip -d "$root"
  resources="$root/resources"
  install -m755 AppRun AppDir/
  cp ../assets/badge256.png AppDir/quendudock.png
  sed 's/^Icon=.*/Icon=quendudock/' "$id.desktop" > AppDir/quendudock.desktop
  if [[ $arch == x86_64 ]]; then
    tool=e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03
    runtime=617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46
    deno=8ce63c0f2940d01c56d01c24669876398f2308ace98791f0648e882e09cb2b63
  else
    tool=d6a061996de690434996c2a523eafedd0a23780aaf02d69ce364537e71607e94
    runtime=9a72a744d221576c9347ec074243acc5c3c7568896b12714e0e82e9f0bf47900
    deno=1bd35139f9c0834e9b79d251584109cbe645954262f6378de313dae527d98e2c
  fi
  fetch "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$arch.AppImage" appimagetool "$tool"
  fetch "https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-$arch" runtime "$runtime"
  fetch "https://github.com/denoland/deno/releases/download/v2.9.10/deno-$arch-unknown-linux-gnu.zip" deno.zip "$deno"
else
  ditto -x -k electron.zip bundle
  mv bundle/Electron.app QuenduDock.app
  root=QuenduDock.app/Contents
  resources="$root/Resources"
  mkdir badge.iconset
  for size in 16 32 128 256; do
    cp "../assets/badge$size.png" "badge.iconset/icon_${size}x$size.png"
  done
  iconutil -c icns badge.iconset
  cp badge.icns "$resources/electron.icns"
  cp bundle/LICENSE "$resources/Electron-LICENSE"
  cp bundle/LICENSES.chromium.html "$resources/"
  plutil -replace CFBundleName -string QuenduDock "$root/Info.plist"
  plutil -replace CFBundleDisplayName -string QuenduDock "$root/Info.plist"
  plutil -replace CFBundleIdentifier -string "$id" "$root/Info.plist"
  plutil -replace CFBundleShortVersionString -string 0.2.0 "$root/Info.plist"
  plutil -replace CFBundleVersion -string 2 "$root/Info.plist"
  plutil -replace CFBundleIconFile -string electron.icns "$root/Info.plist"
fi
mkdir -p "$resources/app" "$resources/tools"
rm -f "$resources/default_app.asar"
cp index.html style.css ui.js main.cjs preload.cjs package.json icon.png ../assets/{lake,icons}.png "$resources/app/"
cp ../LICENSE ../Third-party.txt README.md OFL.txt "$resources/app/"
install -m755 ../target/release/quendudock "$resources/tools/engine"
if [[ $platform == darwin ]]; then
  codesign --force --deep --sign - QuenduDock.app
  codesign --verify --deep --strict QuenduDock.app
  QD_TEST=1 python3 -c 'import subprocess;subprocess.run(["QuenduDock.app/Contents/MacOS/Electron"],timeout=60,check=True)'
  mkdir release-mac
  mv QuenduDock.app release-mac/
  cp README.md release-mac/
  ditto -c -k release-mac "$dest/QuenduDock-macOS-$arch.zip"
else
  install -m755 ../test-tools/yt-dlp "$resources/tools/"
  unzip -q deno.zip -d "$resources/tools"
  cp *-LICENSE "$resources/tools/"
  chmod +x appimagetool runtime
  image="$dest/QuenduDock-$arch.AppImage"
  ARCH="$arch" ./appimagetool --appimage-extract-and-run --runtime-file runtime AppDir "$image"
  chmod +x "$image"
  # GitHub Ubuntu restricts user namespaces. Only this offline test invocation on a disposable runner uses the flag.
  QD_TEST=1 timeout 60s dbus-run-session -- xvfb-run -a "$image" --appimage-extract-and-run --disable-gpu --no-sandbox
  flatpak-builder --disable-rofiles-fuse --user --repo=repo build flatpak.yml
  flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo repo "$dest/QuenduDock-$arch.flatpak" "$id"
  flatpak install --user --noninteractive "$dest/QuenduDock-$arch.flatpak"
  timeout 60s dbus-run-session -- xvfb-run -a flatpak run --env=QD_TEST=1 "$id" --disable-gpu
fi
