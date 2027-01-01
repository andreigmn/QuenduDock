#!/usr/bin/env bash
set -euo pipefail
cd desktop
mkdir -p ../dist/release stage
dest="$PWD/../dist/release"
cp ../LICENSE *-LICENSE icon.png *.desktop README.md stage/
cp "$(go env GOROOT)/LICENSE" stage/GO-LICENSE
export CGO_ENABLED=0
go test ./...
go build -trimpath -ldflags="-s -w" -o stage/quendudock .
arch=$(uname -m)
if [[ $(uname) == Linux ]]; then
  tar czf "$dest/QuenduDock-Linux-$arch.tar.gz" -C stage quendudock README.md LICENSE GO-LICENSE
  id=com.quenduhub.QuenduDock
  flatpak-builder --user --repo=repo build flatpak.yml
  flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo repo "$dest/QuenduDock-$arch.flatpak" "$id"
  flatpak install --user --noninteractive "$dest/QuenduDock-$arch.flatpak"
  flatpak run --command=sh "$id" -ec 'yt-dlp --version; ffmpeg -version; ffprobe -version; deno --version'
  export TEST_FLATPAK=1
  export PATH="$PWD/build/files/bin:$PATH"
else
  app=QuenduDock.app/Contents
  mkdir -p "$app"/{MacOS,Resources} badge.iconset
  for size in 16 32 128 256; do
    cp "../assets/badge$size.png" "badge.iconset/icon_${size}x$size.png"
  done
  iconutil -c icns badge.iconset
  cp badge.icns "$app/Resources/"
  cp stage/quendudock "$app/MacOS/"
  cp Info.plist "$app/"
  plutil -lint "$app/Info.plist"
  codesign --force --sign - QuenduDock.app
  codesign --verify --strict QuenduDock.app
  cp stage/GO-LICENSE .
  zip -qr "$dest/QuenduDock-macOS-$arch.zip" QuenduDock.app README.md ../LICENSE GO-LICENSE -x ../LICENSE
  zip -qj "$dest/QuenduDock-macOS-$arch.zip" ../LICENSE
  if [[ $arch == x86_64 ]]; then
    npm install --prefix "$PWD/test-tools" --ignore-scripts --no-audit --no-fund @ffmpeg-installer/darwin-x64@4.1.0 @ffprobe-installer/darwin-x64@5.1.0
    for tool in ffmpeg ffprobe; do
      install -m755 "test-tools/node_modules/@$tool-installer/darwin-x64/$tool" stage/
    done
  else
    command -v ffmpeg || brew install ffmpeg
  fi
  curl -fsSL https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp -o stage/yt-dlp
  echo '64dc23fcd1838b1c085d20b4e60c63add7d8847f93348f58f28dc91ddf9a07cf  stage/yt-dlp' | shasum -a 256 -c -
  chmod +x stage/yt-dlp
  export PATH="$PWD/stage:$PATH"
fi
python3 smoke.py
TEST_MEDIA=1 go test -count=1 -v ./...
