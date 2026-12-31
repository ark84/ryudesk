#!/bin/zsh
# Usage: transcribe.sh <youtube-url>
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
set -e
setopt NULL_GLOB 2>/dev/null || true
URL="$1"
SRT_OUT="${2:-$HOME/RyuDeskTranscripts/transcript.srt}"
[ -z "$URL" ] && { echo "usage: transcribe.sh <url>"; exit 1; }
OUT=~/RyuDeskTranscripts
mkdir -p "$OUT"
cd "$OUT"
rm -f audio.*
# Fast path: YouTube auto-generated Japanese captions, if available.
BASE="${SRT_OUT%.srt}"
caption() { yt-dlp "$@" --skip-download --write-auto-subs --sub-langs "ja.*" --sub-format srt -o "$BASE" "$URL" >>"$OUT/transcribe.log" 2>&1; }
if { caption --cookies-from-browser safari || caption || caption --cookies-from-browser chrome || caption --extractor-args "youtube:player_client=android_vr"; } && ls "$BASE".*.srt >/dev/null 2>&1; then
  mv "$(ls "$BASE".*.srt | head -1)" "$BASE.srt"
  echo "DONE auto captions: $BASE.srt"
  exit 0
fi
download() {
  yt-dlp --no-continue "$@" -x --audio-format wav --postprocessor-args "ffmpeg:-ac 1 -ar 16000" -o "audio.%(ext)s" "$URL"
}
if [ -f "$OUT/cookies.txt" ]; then
  download --cookies "$OUT/cookies.txt" || download --extractor-args "youtube:player_client=android_vr"
else
  download --cookies-from-browser safari \
    || download --extractor-args "youtube:player_client=android_vr" \
    || download --cookies-from-browser firefox \
    || download --cookies-from-browser brave \
    || download --cookies-from-browser edge \
    || download --cookies-from-browser vivaldi \
    || download --cookies-from-browser chrome \
    || { echo "download failed: YouTube bot-check. Sign in to Safari once, or put cookies.txt in ~/RyuDeskTranscripts"; exit 1; }
fi
VAD_ARGS=()
[ -f ~/.cache/whisper-cpp/ggml-silero-v6.2.0.bin ] && VAD_ARGS=(--vad --vad-model ~/.cache/whisper-cpp/ggml-silero-v6.2.0.bin)
[ -f audio.wav ] || { echo "download failed for $URL"; exit 1; }
BASE="${SRT_OUT%.srt}"
whisper-cli -m ~/.cache/whisper-cpp/ggml-large-v3-q5_0.bin -f audio.wav -l ja -ml 30 -sow -mc 0 -dtw large.v3 -nfa "${VAD_ARGS[@]}" -osrt -otxt -of "$BASE"
echo "DONE transcript: $BASE.txt + $BASE.srt"
head -40 "$BASE.txt"
