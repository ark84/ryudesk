#!/bin/zsh
# Usage: transcribe.sh <youtube-url>
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
set -e
setopt NULL_GLOB 2>/dev/null || true
URL="$1"
SRT_OUT="${2:-$HOME/RyuDeskTranscripts/transcript.srt}"
SUB_LANG="${3:-ja}"
[ -z "$URL" ] && { echo "usage: transcribe.sh <url>"; exit 1; }
OUT=~/RyuDeskTranscripts
mkdir -p "$OUT"
cd "$OUT"
rm -f audio.*
# Fast path: YouTube auto-generated Japanese captions, if available.
BASE="${SRT_OUT%.srt}"
caption() { yt-dlp "$@" --skip-download --write-subs --write-auto-subs --sub-langs "$SUB_LANG" --ignore-errors --sub-format srt -o "$BASE" "$URL" >>"$OUT/transcribe.log" 2>&1; }
for LANG in "$SUB_LANG" ja en vi ko zh; do
  rm -f "$BASE.$LANG.srt"
  SUB_LANG="$LANG" caption --cookies-from-browser safari || true
  if [ -f "$BASE.$LANG.srt" ] && grep -q -- "-->" "$BASE.$LANG.srt"; then
    mv "$BASE.$LANG.srt" "$BASE.srt"
    echo "DONE auto captions ($LANG): $BASE.srt"
    exit 0
  fi
done
download() {
  yt-dlp --no-continue "$@" -x --audio-format wav --postprocessor-args "ffmpeg:-ac 1 -ar 16000" -o "audio.%(ext)s" "$URL"
}
if [ -f "$OUT/cookies.txt" ]; then
  download --cookies "$OUT/cookies.txt" || download --extractor-args "youtube:player_client=android_vr"
else
  download --cookies-from-browser safari \
    || download --extractor-args "youtube:player_client=android_vr" \
    || { echo "download failed: YouTube bot-check. Sign in to Safari once, or put cookies.txt in ~/RyuDeskTranscripts"; exit 1; }
fi
VAD_ARGS=()
[ -f ~/.cache/whisper-cpp/ggml-silero-v6.2.0.bin ] && VAD_ARGS=(--vad --vad-model ~/.cache/whisper-cpp/ggml-silero-v6.2.0.bin)
[ -f audio.wav ] || { echo "download failed for $URL"; exit 1; }
BASE="${SRT_OUT%.srt}"
whisper-cli -m ~/.cache/whisper-cpp/ggml-large-v3-q5_0.bin -f audio.wav -l ja -ml 30 -sow -mc 0 -dtw large.v3 -nfa "${VAD_ARGS[@]}" -osrt -otxt -of "$BASE"
echo "DONE transcript: $BASE.txt + $BASE.srt"
head -40 "$BASE.txt"
