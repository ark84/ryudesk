# RyuDesk — agent notes

- Mouse-only Mac: no keyboard/mic. Every action needs a mouse route; paste-from-clipboard for keys/URLs.
- Offline first: Hán Việt hook + example instant from bundled DB; AI is slow lane only.
- Hán Việt: merge hanviet wordlist + variant map + Unihan fallback. Unihan alone covered only 58.4% — never ship Unihan-only hooks. Word overrides win.
- Engine swappable behind src/queue.rs (send/poll). Model name editable in ~/.config/ryudesk/model.txt, default gemini-3.5-flash-lite. No auto-retry on 429.
- make-app.sh stable self-signed identity: Screen Recording / Full Disk Access grants survive rebuilds. Never fall back to ad-hoc silently.
- Data plain files in ~/.config/ryudesk/: bank.tsv, practice.jsonl, cache.jsonl, flags.jsonl. Save collects silently; no Saved/practice display panels.
- Secrets never in repo/log: api_key, cookies.txt (treat as password).
- Free app, BYOK only, no hosted proxy.
