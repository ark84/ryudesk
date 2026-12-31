# RyuDesk

Floating macOS Japanese lookup app (Rust + egui), mouse-only friendly.
Offline dictionary with Hán Việt memory hook, example sentences,
capture-region OCR, clipboard listen, silent saved-word collection,
Anki export, and a transparent subtitle bar for YouTube transcripts.

## Features and what they need

| Feature | Needs |
|---|---|
| Lookup, Hán Việt hook, examples, Save word | Nothing — works offline |
| Capture region OCR | macOS Screen Recording permission (grant once) |
| Clipboard listen (Pause/Resume button) | Nothing |
| Subtitle bar (.srt file, tap character to look up) | Nothing |
| AI chips (nuance / better example / translate), AI read region | Free Gemini API key (bring your own) |
| Transcribe YouTube link | yt-dlp; auto captions first, whisper.cpp fallback |
| Export saved words for Anki | Nothing — Settings button writes .tsv |

Save collects silently to plain files for your AI agent / automation;
there is no saved-words or practice panel to maintain.

## Build

```sh
./make-app.sh   # builds ~/Desktop/RyuDesk.app
```

First Capture click asks for Screen Recording permission; grant it,
quit and reopen once. The build script creates a stable self-signed
identity so the grant survives rebuilds.

## AI key and model (optional)

Get a free key from Google AI Studio, copy it, then in RyuDesk
Settings click "Paste API key from clipboard". No key = AI chips
simply wait; core lookup is unaffected.

Change model without rebuilding: write the model name as one line in
`~/.config/ryudesk/model.txt`, e.g. `gemini-3.5-flash-lite` (default).
Delete the file to return to default. On 429 the app shows a plain
limit message and does not auto-retry; offline lookup still works.
Free-tier note: prompts/images may be used by Google to improve its
products — do not AI-read private screenshots.

### Using another AI agent / provider instead of Gemini

Two levels:

1. **Deeper lessons, any agent, no code:** RyuDesk data is plain
   files (below). Point Muse, ChatGPT, Gemini, or any agent at them
   to build flashcards/lessons. This is the intended split: Gemini
   free tier for instant in-app nuance, your agent for study material.
2. **In-app chips with another API:** any OpenAI-compatible API
   works without rebuilding. In `~/.config/ryudesk/` write:
   - `provider.txt` — one line: `openai-compatible`
   - `api_base.txt` — e.g. `https://api.openai.com/v1` (default),
     or your provider/local server base URL
   - `model.txt` — model name at that provider
   - `api_key` — paste that provider's key via Settings button
   Delete `provider.txt` to return to Gemini.

   **Exact names matter.** `model.txt` must contain the provider's
   exact model ID, copied from its docs/console — not a nickname.
   `sonnet`, `fable`, `flash` alone will fail. Examples of the form:
   Gemini `gemini-3.5-flash-lite`; OpenAI `gpt-4o-mini`. Other
   providers use their own IDs (often with date/version suffixes);
   copy verbatim, one line, no quotes, no spaces. Wrong name =
   API error message in the card; offline lookup unaffected.
   Field manual (all files in `~/.config/ryudesk/`, one line each,
   no quotes):
   - `provider.txt`: exactly `gemini` (default; file may be absent)
     or `openai-compatible`. Anything else is treated as Gemini.
   - `model.txt`: exact model ID from provider docs, e.g.
     `gemini-3.5-flash-lite`, `gpt-4o-mini`. Absent = those defaults.
   - `api_base.txt`: base URL only, `https://api.openai.com/v1`
     (default); app appends `/chat/completions`. No trailing path,
     no key in URL. Ignored for Gemini.
   - `api_key`: the provider's key, pasted via Settings button.
     Never commit/share it.
   Example OpenAI setup: provider.txt=`openai-compatible`,
   api_base.txt=`https://api.openai.com/v1`, model.txt=`gpt-4o-mini`.
   Example Gemini setup: delete provider.txt/api_base.txt,
   model.txt=`gemini-3.5-flash-lite` (or absent).
   AI read region
   (image OCR) is Gemini-only for now ★. A provider with a
   non-OpenAI-compatible API needs a code swap in `src/queue.rs`
   behind `send(kind, body) -> id` / `poll(id)`, then rebuild.

## YouTube transcription (optional)

```sh
tools/setup-whisper.sh   # installs whisper.cpp, yt-dlp, ffmpeg, model (~1.1 GB)
```

Copy a YouTube link, pick Sub lang (ja/en/vi/ko/zh) beside
"Transcribe link", click it, choose save name. Order: selected
language captions (including auto-translate) → ja → en → vi → ko →
zh → whisper local transcription. Safari cookies need Full Disk
Access for RyuDesk and YouTube sign-in in Safari. A `cookies.txt`
in `~/RyuDeskTranscripts/` also works — treat it like a password,
never commit or share it.

## Data

Plain files you own: `~/.config/ryudesk/` (bank.tsv, settings,
practice.jsonl, cache.jsonl, flags.jsonl, api_key, model.txt),
`~/RyuDeskTranscripts/` (subtitles). Anki export: Settings →
"Export saved words for Anki (.tsv)" — Word/Reading/Hook/Meaning/
Example/Source columns with Anki import headers.

## License

Source code is MIT; bundled/derived dictionary data remains under
its upstream licenses listed below.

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
