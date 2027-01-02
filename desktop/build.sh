#!/usr/bin/env bash
set -euo pipefail
cargo build --locked --release
cd desktop
python3 notices.py
mkdir -p ../dist/release ../dist/checks
dest="$PWD/../dist/release"
screen="$PWD/../dist/checks/window.png"
arch=$(uname -m)
id=com.quenduhub.QuenduDock
fetch(){
  curl -fsSL --retry 3 "$1" -o "$2"
  echo "$3  $2" | shasum -a 256 -c -
}
exe=../target/release/quendudock
ls -lh "$exe"
if [[ $(uname) == Darwin ]]; then
  root=QuenduDock.app/Contents
  mkdir -p "$root/MacOS" "$root/Resources" badge.iconset
  for size in 16 32 128 256; do
    cp "../assets/badge$size.png" "badge.iconset/icon_${size}x$size.png"
  done
  iconutil -c icns badge.iconset
  cp badge.icns ../LICENSE ../Third-party.txt Rust-notices.txt README.md OFL.txt "$root/Resources/"
  cp Info.plist "$root/"
  install -m755 "$exe" "$root/MacOS/QuenduDock"
  codesign --force --sign - QuenduDock.app
  codesign --verify --deep --strict QuenduDock.app
  otool -L "$root/MacOS/QuenduDock"
  QD_SMOKE=1 QD_CAPTURE="$screen" python3 -c 'import subprocess;subprocess.run(["QuenduDock.app/Contents/MacOS/QuenduDock"],timeout=60,check=True)'
  mkdir release-mac
  mv QuenduDock.app release-mac/
  cp README.md release-mac/
  ditto -c -k release-mac "$dest/QuenduDock-macOS-$arch.zip"
  bash dmg.sh "$dest/QuenduDock-macOS-$arch.zip" "$PWD/installed"
  mkdir -p swap
  cp "$dest/QuenduDock-macOS-$arch.zip" swap/test.zip
  TEST_TARGET="$PWD/installed/QuenduDock.app" TEST_PACKAGE="$PWD/swap/test.zip" cargo test --manifest-path ../Cargo.toml -p quendu-ui --release --locked swap_package -- --ignored
  QD_SMOKE=1 QD_CAPTURE="$screen" python3 -c 'import subprocess;subprocess.run(["installed/QuenduDock.app/Contents/MacOS/QuenduDock"],timeout=60,check=True)'
else
  ldd "$exe"
  mkdir -p AppDir/usr/bin AppDir/usr/share/doc/quendudock
  install -m755 "$exe" AppDir/usr/bin/
  # Bootstrap on desktops without curl. Use the host OpenSSL 3 and CA store.
  fetch https://curl.se/download/curl-8.24.0.tar.xz curl.tar.xz fc2186817a3966cc99567da5d7284bcd5ed0538d654a634f666ebeeeebe4b174
  tar -xf curl.tar.xz
  (
    cd curl-8.24.0
    ./configure --disable-shared --enable-static --with-openssl --disable-docs \
      --disable-ldap --disable-ldaps --without-libpsl --without-libidn2 \
      --without-nghttp2 --without-zstd --without-brotli --without-libssh2 \
      --without-librtmp --without-zlib --with-ca-fallback --without-ca-bundle --without-ca-path
    make -j4 -s
  )
  install -m755 curl-8.24.0/src/curl AppDir/usr/bin/
  cp curl-8.24.0/COPYING AppDir/usr/share/doc/quendudock/curl-COPYING
  AppDir/usr/bin/curl -q -fsSL https://github.com/ -o /dev/null
  cp ../LICENSE ../Third-party.txt Rust-notices.txt README.md OFL.txt *-LICENSE AppDir/usr/share/doc/quendudock/
  mkdir -p AppDir/usr/lib
  for pkg in libxkbcommon-x11-0 libxcb-xkb1; do
    lib=$(dpkg -L "$pkg" | grep -E '/[^/]+\.so\.[0-9]+$' | head -1)
    cp -L "$lib" AppDir/usr/lib/
    cp "/usr/share/doc/$pkg/copyright" "AppDir/usr/share/doc/quendudock/$pkg-copyright"
  done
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
  unzip -q deno.zip -d AppDir/usr/bin
  chmod +x appimagetool runtime
  image="$dest/QuenduDock-$arch.AppImage"
  ARCH="$arch" ./appimagetool --appimage-extract-and-run --runtime-file runtime AppDir "$image"
  cp "$image" swap.AppImage
  TEST_TARGET="$image" TEST_PACKAGE="$PWD/swap.AppImage" cargo test --manifest-path ../Cargo.toml -p quendu-ui --release --locked swap_package -- --ignored
  cp "$exe" "$dest/QuenduDock-$arch.bin"
  QD_SMOKE=1 QD_CAPTURE="$screen" timeout 60s dbus-run-session -- xvfb-run -a "$image" --appimage-extract-and-run
  # Flatpak provides curl and Python in its runtime.
  rm AppDir/usr/bin/curl
  install -m755 ../test-tools/yt-dlp AppDir/usr/bin/
  flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
  flatpak install --noninteractive --user flathub org.freedesktop.Platform//25.08 org.freedesktop.Sdk//25.08
  flatpak-builder --disable-rofiles-fuse --user --repo=repo build flatpak.yml
  flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo repo "$dest/QuenduDock-$arch.flatpak" "$id"
  flatpak install --user --noninteractive "$dest/QuenduDock-$arch.flatpak"
  flatpak run --command=sh "$id" -ec 'yt-dlp --version; deno --version; ffprobe -version; ffmpeg -hide_banner -encoders | grep libx264'
  # Run the signed upgrade test and launch the cached executable inside Flatpak.
  testbin=$(cargo test --manifest-path ../Cargo.toml -p quendu-ui --locked --release --lib --no-run --message-format=json | python3 -c 'import json,sys; print(next(o["executable"] for o in map(json.loads,sys.stdin) if o.get("executable") and o["target"]["name"]=="quendu_ui"))')
  install -Dm755 "$testbin" "$HOME/.var/app/$id/config/test-updater"
  timeout 90s xvfb-run -a flatpak run --command=sh "$id" -ec '
    test -x /usr/bin/curl
    test "$FLATPAK_ID" = com.quenduhub.QuenduDock
    export TEST_PACKAGE=/app/bin/quendudock TMPDIR="$XDG_CONFIG_HOME"
    "$XDG_CONFIG_HOME/test-updater" --ignored --nocapture swap_package
  '
  # Use the runner's existing document portal and the runtime's X11 libraries.
  if ! timeout 60s xvfb-run -a flatpak run --env=QD_SMOKE=1 "$id"; then
    timeout 90s xvfb-run -a flatpak run --devel --command=gdb --env=QD_SMOKE=1 "$id" \
      -batch -ex run -ex bt --args /app/bin/quendudock || true
    exit 1
  fi
fi
test -s "$screen"
ls -lh "$dest"
