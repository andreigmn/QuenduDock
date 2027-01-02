#!/usr/bin/env bash
set -euo pipefail
mkdir -p dist/checks
for theme in light dark; do
  capture="$PWD/dist/checks/agreement-$theme.png"
  runner=(env)
  if [[ $(uname) == Linux ]]; then runner=(xvfb-run -a); fi
  QD_SMOKE=1 QD_CAPTURE="$capture" QD_AGREEMENT_THEME="$theme" "${runner[@]}" ./target/release/quendudock
  test -s "$capture"
done
cargo test --release --locked helpers::tests::helper_install -- --ignored --nocapture
mkdir -p test-tools
if [[ $(uname) == Darwin ]]; then
  if [[ $(uname -m) == x86_64 ]]; then
    for tool in ffmpeg ffprobe; do
      curl -fsSL --retry 3 "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/$tool-darwin-x64" -o "test-tools/$tool"
    done
    echo 'ebdddc936f61e14049a2d4b549a412b8a40deeff6540e58a9f2a2da9e6b18894  test-tools/ffmpeg' | shasum -a 256 -c -
    echo 'fa3add0ce901f7241abe0dfc0155d958fc834aca3f8ce61f87cc712ae669c1e0  test-tools/ffprobe' | shasum -a 256 -c -
    chmod +x test-tools/ffmpeg test-tools/ffprobe
  else
    command -v ffmpeg || brew install ffmpeg
  fi
fi
curl -fsSL https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp -o test-tools/yt-dlp
echo '64dc23fcd1838b1c085d20b4e60c63add7d8847f93348f58f28dc91ddf9a07cf  test-tools/yt-dlp' | shasum -a 256 -c -
chmod +x test-tools/yt-dlp
export PATH="$PWD/test-tools:$PATH"
export QD_FFMPEG=$(command -v ffmpeg)
export QD_VIDEO="$PWD/test-tools/fixture.mp4" QD_DEST="$PWD/test-tools/out"
ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=24:duration=5 -f lavfi -i sine=frequency=440:duration=5 -c:a aac -c:v libx264 -preset ultrafast -crf 0 -threads 3 "$QD_VIDEO"
# The compression test requires a 19 MB input even with highly efficient encoders.
python3 -c 'import os; f=open(os.environ["QD_VIDEO"],"ab"); f.write(bytes(max(0,20000000-f.tell())))'
cargo test --release --locked -p quendu-ui native_preview -- --ignored
for test in native_workflows manual_cancel_resume preview_frames export_audio_tracks compression_limit partial_quality; do
  cargo test --release --locked "$test" -- --ignored --nocapture > "$test.log" 2>&1 || { tail -40 "$test.log"; exit 1; }
  grep '1 passed' "$test.log"
  grep 'ms: requested' "$test.log" || true
done
