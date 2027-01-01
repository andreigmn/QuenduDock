#!/usr/bin/env bash
set -euo pipefail
mkdir -p test-tools
if [[ $(uname) == Darwin ]]; then
  if [[ $(uname -m) == x86_64 ]]; then
    npm install --prefix "$PWD/test-tools" --ignore-scripts --no-audit --no-fund @ffmpeg-installer/darwin-x64@4.1.0 @ffprobe-installer/darwin-x64@5.1.0
    for tool in ffmpeg ffprobe; do
      install -m755 "test-tools/node_modules/@$tool-installer/darwin-x64/$tool" test-tools/
    done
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
ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=24:duration=5 -c:v libx264 -preset ultrafast -crf 0 -threads 3 "$QD_VIDEO"
# The compression test requires a 19 MB input even with highly efficient encoders.
python3 -c 'import os; f=open(os.environ["QD_VIDEO"],"ab"); f.write(bytes(max(0,20000000-f.tell())))'
for test in manual_cancel_resume preview_frames export_audio_tracks compression_limit partial_quality; do
  cargo test --locked "$test" -- --ignored --nocapture > "$test.log" 2>&1 || { tail -40 "$test.log"; exit 1; }
  grep '1 passed' "$test.log"
  grep 'ms: requested' "$test.log" || true
done
