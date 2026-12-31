# RyuDesk

Floating macOS Japanese lookup app (Rust + egui), mouse-only friendly.
Offline dictionary with Hán Việt memory hook, example sentences,
capture-region OCR, clipboard listen, saved words, practice quizzes,
and a transparent subtitle bar for YouTube transcripts.

## Features and what they need

| Feature | Needs |
|---|---|
| Lookup, Hán Việt hook, examples, saved words | Nothing — works offline |
| Capture region OCR | macOS Screen Recording permission (grant once) |
| Clipboard listen | Nothing |
| Subtitle bar (.srt file) | Nothing |
| AI chips (nuance / example / practice / translate), AI read region | Free Gemini API key (bring your own) |
| Transcribe YouTube link | whisper.cpp + yt-dlp + ffmpeg + model (~1.1 GB), see below |

## Build

```sh
./make-app.sh   # builds ~/Desktop/RyuDesk.app
```

First Capture click asks for Screen Recording permission; grant it,
quit and reopen once. The build script creates a stable self-signed
identity so the grant survives rebuilds.

## AI key (optional)

Get a free key from Google AI Studio, copy it, then in RyuDesk
Settings click "Paste API key from clipboard". No key = AI chips
simply wait; core lookup is unaffected. The engine is swappable in
`src/queue.rs`.

## YouTube transcription (optional)

```sh
tools/setup-whisper.sh   # installs whisper.cpp, yt-dlp, ffmpeg, model
```

Then copy a YouTube link and click "Transcribe link" in RyuDesk.
YouTube may demand sign-in cookies; the script tries android_vr,
then Safari/Firefox/Brave/Edge/Vivaldi/Chrome cookies. Safari
cookies need Full Disk Access for RyuDesk. A `cookies.txt` in
`~/RyuDeskTranscripts/` also works — treat it like a password.

## Data

Plain files you own: `~/.config/ryudesk/` (bank, settings, practice,
cache, flags), `~/RyuDeskTranscripts/` (subtitles).

## License

Source code is MIT; bundled/derived dictionary data remains under its upstream licenses listed below.
s / attribution

- JMdict (EDRDG), CC BY-SA 4.0
- Tatoeba example sentences, CC BY 2.0 FR
- Unicode Unihan, Unicode License v3
- hanviet-pinyin-wordlist (Phong Phan), MIT
- Noto fonts, SIL OFL 1.1
- Generated 10K explain/example layer: AI-generated, verify before trusting

## Build your own flashcards / lessons with an AI agent

RyuDesk collects data; your AI agent turns it into study material.
Point your agent (Muse, ChatGPT, Gemini, etc.) at these plain files:

- `~/.config/ryudesk/bank.tsv` — saved words, tab-separated:
  `word \t reading \t state(Seen|Fuzzy|Solid) \t seen_count \t source_sentence`
- `~/.config/ryudesk/practice.jsonl` — one JSON object per line:
  `word, reading, hook, question, choices[4], answer(1-4), source_sentence, created`
- `~/.config/ryudesk/cache.jsonl` — AI answers already generated:
  `word, kind, hook, gloss, sentence, answer, created`
- `~/.config/ryudesk/flags.jsonl` — entries the user flagged wrong:
  `word, reading, sentence`

Suggested prompt for your agent:

> Read ~/.config/ryudesk/bank.tsv, practice.jsonl and cache.jsonl.
> Prioritize Fuzzy words and high seen_count. Group them by theme and
> confusable pairs. Build flashcards with varied angles (meaning→word,
> word→reading, blank in a NEW sentence, Hán Việt hook recall) and a
> short lesson explaining differences. Do not reuse the same source
> sentence as the question. Skip Solid words. Respect flagged entries
> in flags.jsonl as known errors to fix, not teach.

No schedule or streaks required — regenerate whenever enough new
Fuzzy words have piled up.
