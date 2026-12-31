#!/bin/zsh
# Usage: transcribe.sh <youtube-url>
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
set -e
URL="$1"
SRT_OUT="${2:-$HOME/RyuDeskTranscripts/transcript.srt}"
[ -z "$URL" ] && { echo "usage: transcribe.sh <url>"; exit 1; }
OUT=~/RyuDeskTranscripts
mkdir -p "$OUT"
cd "$OUT"
rm -f audio.wav
download() {
  yt-dlp "$@" -x --audio-format wav --postprocessor-args "ffmpeg:-ac 1 -ar 16000" -o "audio.%(ext)s" "$URL"
}
if [ -f "$OUT/cookies.txt" ]; then
  download --cookies "$OUT/cookies.txt" || download --extractor-args "youtube:player_client=android_vr"
else
  download --extractor-args "youtube:player_client=android_vr" \
    || download --cookies-from-browser safari \
    || download --cookies-from-browser firefox \
    || download --cookies-from-browser brave \
    || download --cookies-from-browser edge \
    || download --cookies-from-browser vivaldi \
    || download --cookies-from-browser chrome
fi
VAD_ARGS=()
[ -f ~/.cache/whisper-cpp/ggml-silero-v6.2.0.bin ] && VAD_ARGS=(--vad --vad-model ~/.cache/whisper-cpp/ggml-silero-v6.2.0.bin)
[ -f audio.wav ] || { echo "download failed for $URL"; exit 1; }
BASE="${SRT_OUT%.srt}"
whisper-cli -m ~/.cache/whisper-cpp/ggml-large-v3-q5_0.bin -f audio.wav -l ja -ml 30 -sow -mc 0 -dtw large.v3 -nfa "${VAD_ARGS[@]}" -osrt -otxt -of "$BASE"
echo "DONE transcript: $BASE.txt + $BASE.srt"
head -40 "$BASE.txt"
