#!/bin/zsh
# RyuDesk whisper setup: whisper.cpp + yt-dlp + ffmpeg + large-v3-q5_0 model
set -e
echo "== checking tools =="
for t in brew ffmpeg yt-dlp whisper-cli; do
  if command -v $t >/dev/null; then echo "$t: $(command -v $t)"; else echo "$t: MISSING"; fi
done
if ! command -v brew >/dev/null; then
  echo "Homebrew missing. Install from https://brew.sh first, then rerun."
  exit 1
fi
for p in ffmpeg yt-dlp whisper-cpp; do
  brew list $p >/dev/null 2>&1 || brew install $p
done
mkdir -p ~/.cache/whisper-cpp
MODEL=~/.cache/whisper-cpp/ggml-large-v3-q5_0.bin
if [ ! -f "$MODEL" ]; then
  echo "downloading model (~1.1 GB)..."
  curl -L -o "$MODEL.part" https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin
  mv "$MODEL.part" "$MODEL"
fi
VAD=~/.cache/whisper-cpp/ggml-silero-v6.2.0.bin
if [ ! -f "$VAD" ]; then
  curl -L -o "$VAD.part" https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin || echo "VAD download failed (optional)"
  [ -f "$VAD.part" ] && mv "$VAD.part" "$VAD"
fi
ls -lh ~/.cache/whisper-cpp/
whisper-cli --help | head -3
echo "DONE whisper setup"
