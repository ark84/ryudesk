//! Swappable AI transport. Interface: send(kind, body) -> id,
//! poll(id) -> Option<answer>. Implementations:
//! - LocalFiles: ~/RyuDeskQueue/{outbox,inbox}/<id>.md
//! - Gemini direct API with user's own free key (primary)
//! Later: local model, hosted API — same interface.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn queue_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("RyuDeskQueue")
}

fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = c.len();
        let v = ((c[0] as u32) << 16) | ((*c.get(1).unwrap_or(&0) as u32) << 8) | (*c.get(2).unwrap_or(&0) as u32);
        out.push(T[(v >> 18) as usize & 63] as char);
        out.push(T[(v >> 12) as usize & 63] as char);
        out.push(if n > 1 { T[(v >> 6) as usize & 63] as char } else { '=' });
        out.push(if n > 2 { T[v as usize & 63] as char } else { '=' });
    }
    out
}

fn cache_path(kind: &str, body: &str) -> Option<PathBuf> {
    if kind != "explain-nuance" && kind != "better-example" {
        return None;
    }
    let word = body.lines().find_map(|l| l.strip_prefix("word: "))?;
    let word = word.split_whitespace().next()?;
    // context-scoped key: word + hash of full body (reading/sentence)
    let mut hash: u64 = 1469598103934665603;
    for b in body.bytes() { hash ^= b as u64; hash = hash.wrapping_mul(1099511628211); }
    let dir = crate::bank::config_dir().join("cache");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join(format!("{word}-{kind}-{hash:x}.md")))
}

pub fn send_force(kind: &str, body: &str) -> Result<String, String> {
    if let Some(cp) = cache_path(kind, body) {
        let _ = std::fs::remove_file(cp);
    }
    send(kind, body)
}

pub fn send(kind: &str, body: &str) -> Result<String, String> {
    let out = queue_dir().join("outbox");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(queue_dir().join("inbox")).map_err(|e| e.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let id = format!("{stamp}-{kind}");
    let text = format!("kind: {kind}\nstate: Queued\n\n{body}\n");
    std::fs::write(out.join(format!("{id}.md")), &text).map_err(|e| e.to_string())?;
    if kind != "make-practice" {
        if let Some(cp) = cache_path(kind, body) {
            if let Ok(cached) = std::fs::read_to_string(&cp) {
                if !cached.trim().is_empty() {
                    let _ = std::fs::write(queue_dir().join("inbox").join(format!("{id}.md")), cached);
                    return Ok(id);
                }
            }
        }
    }
    if has_api_key() {
        let (id2, kind2, body2) = (id.clone(), kind.to_string(), body.to_string());
        std::thread::spawn(move || gemini_answer(&id2, &kind2, &body2));
    }
    Ok(id)
}

pub fn poll(id: &str) -> Option<String> {
    std::fs::read_to_string(queue_dir().join("inbox").join(format!("{id}.md"))).ok()
}

// ---- Gemini direct API engine (BYO free key, swappable) ----
fn api_key_path() -> PathBuf {
    crate::bank::config_dir().join("api_key")
}
pub fn has_api_key() -> bool {
    std::fs::read_to_string(api_key_path())
        .map(|t| t.trim().len() > 10)
        .unwrap_or(false)
}
pub fn save_api_key(t: &str) -> Result<(), String> {
    let _ = std::fs::create_dir_all(crate::bank::config_dir());
    std::fs::write(api_key_path(), t.trim()).map_err(|e| e.to_string())
}

fn json_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => {}
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(n) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(n) {
                            out.push(ch);
                        }
                    }
                }
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn gemini_answer(id: &str, kind: &str, body: &str) {
    let key = match std::fs::read_to_string(api_key_path()) {
        Ok(k) => k.trim().to_string(),
        Err(_) => return,
    };
    let task = match kind {
        "better-example" => "Give 3 NEW simple real-life example sentences using this word, different from the example given. Each: Japanese sentence, then English in parentheses. Short, everyday, no unknown-heavy vocabulary. No nuance essay.",
        "make-practice" => "Make ONE 4-choice fill-in-the-blank quiz for this word. Output EXACTLY these lines, nothing else:\nQ: <Japanese sentence with ＿＿ where the word goes>\n1: <choice>\n2: <choice>\n3: <choice>\n4: <choice>\nA: <number of correct choice>\nChoices are similar words; correct one is this word. Do not reveal the answer elsewhere.",
        "translate-sentence" => "Translate the sentence to natural English first. Then key words with Hán Việt hook and meaning, one line each.",
        _ => "Explain the nuance: meaning in this sentence, how it differs from near-synonyms, register (formal/casual/who uses it), one simple example with English.",
    };
    let prompt = format!(
        "You answer inside RyuDesk, a Japanese lookup card for a Vietnamese-speaking learner. Explanations in English. Hán Việt reading is only a memory hook, never a quiz. Concise plain text, no markdown headers. First line: \"word reading — hook → simple Vietnamese\".\n\nTask: {task}\n\n{body}"
    );
    let cfg = |name: &str| std::fs::read_to_string(crate::bank::config_dir().join(name)).map(|m| m.trim().to_string()).ok().filter(|m| !m.is_empty());
    let provider = cfg("provider.txt").unwrap_or_else(|| "gemini".into());
    let openai_compat = provider == "openai-compatible";
    let model = cfg("model.txt").unwrap_or_else(|| if openai_compat { "gpt-4o-mini".into() } else { "gemini-3.5-flash-lite".into() });
    let (url, payload, auth) = if openai_compat {
        let base = cfg("api_base.txt").unwrap_or_else(|| "https://api.openai.com/v1".into());
        (
            format!("{}/chat/completions", base.trim_end_matches('/')),
            serde_json::json!({"model": model, "messages": [{"role": "user", "content": prompt}]}).to_string(),
            format!("Authorization: Bearer {key}"),
        )
    } else {
        (
            format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"),
            format!("{{\"contents\":[{{\"parts\":[{{\"text\":\"{}\"}}]}}]}}", json_escape(&prompt)),
            format!("x-goog-api-key: {key}"),
        )
    };
    let out = std::process::Command::new("curl")
        .args(["-s", "-X", "POST", &url, "-H", "Content-Type: application/json", "-H", &auth, "-d", &payload])
        .output();
    let text = match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(e) => {
            crate::bank::log(&format!("gemini curl failed: {e}"));
            return;
        }
    };
    // extract first "text": "..." value
    let answer = (|| -> Option<String> {
        let start = text.find("\"content\":").map(|i| i + 10).or_else(|| text.find("\"text\":").map(|i| i + 7))?;
        let rest = text[start..].trim_start();
        let rest = rest.strip_prefix('"')?;
        let mut end = 0;
        let bytes = rest.as_bytes();
        while end < bytes.len() {
            if bytes[end] == b'\\' {
                end += 2;
                continue;
            }
            if bytes[end] == b'"' {
                break;
            }
            end += 1;
        }
        Some(json_unescape(&rest[..end]))
    })();
    match answer {
        Some(a) if !a.trim().is_empty() => {
            if kind != "make-practice" {
                if let Some(cp) = cache_path(kind, body) {
                    let _ = std::fs::write(cp, &a);
                }
                // structured cache store for building data / future lookup
                let field = |p: &str| body.lines().find_map(|l| l.strip_prefix(p)).unwrap_or("").trim().to_string();
                let rec = serde_json::json!({
                    "word": field("word: ").split_whitespace().next().unwrap_or(""),
                    "kind": kind, "hook": field("hook: "), "gloss": field("gloss: "),
                    "sentence": field("sentence: "), "answer": a,
                    "created": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
                }).to_string() + "\n";
                let jpath = crate::bank::config_dir().join("cache.jsonl");
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&jpath) {
                    let _ = f.write_all(rec.as_bytes());
                }
            }
            let _ = std::fs::write(queue_dir().join("inbox").join(format!("{id}.md")), a);
        }
        _ => {
            crate::bank::log(&format!(
                "gemini no answer: {}",
                text.chars().take(300).collect::<String>()
            ));
            let _ = std::fs::write(
                queue_dir().join("inbox").join(format!("{id}.md")),
                if text.contains("429") || text.contains("RESOURCE_EXHAUSTED") {
                    "★ AI limit hit (429) — wait or daily cap resets midnight Pacific. Offline lookup still works. No auto-retry."
                } else {
                    "★ AI API error — check key/quota/provider.txt/model.txt in ~/.config/ryudesk. Offline lookup still works."
                },
            );
        }
    }
}

/// AI OCR fallback for stylized text Apple Vision mangles (thumbnail gold
/// font, 2026-12-31). Sends capture image to Gemini, answer lands in inbox.
pub fn send_ai_read(png_path: &str) -> Result<String, String> {
    if !has_api_key() {
        return Err("AI read needs Gemini API key in Settings.".into());
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let id = format!("{stamp}-ai-read");
    let (id2, path2) = (id.clone(), png_path.to_string());
    std::thread::spawn(move || {
        let key = match std::fs::read_to_string(api_key_path()) { Ok(k) => k.trim().to_string(), Err(_) => return };
        let img = match std::fs::read(&path2) { Ok(b) => b, Err(_) => return };
        let prompt = "Transcribe ALL Japanese text in this image exactly, top to bottom. Include stylized thumbnail text. Join a number and its counter split across lines (e.g. 250万人 is one unit, never duplicate 万). Do not repeat any character. Output only the Japanese text, nothing else.";
        let payload = format!(
            "{{\"contents\":[{{\"parts\":[{{\"text\":\"{}\"}},{{\"inline_data\":{{\"mime_type\":\"image/png\",\"data\":\"{}\"}}}}]}}],\"generationConfig\":{{\"thinkingConfig\":{{\"thinkingLevel\":\"minimal\"}}}}}}",
            json_escape(prompt), b64(&img)
        );
        let model = std::fs::read_to_string(crate::bank::config_dir().join("model.txt")).map(|m| m.trim().to_string()).ok().filter(|m| !m.is_empty()).unwrap_or_else(|| "gemini-3.5-flash-lite".into());
    let url = format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent");
        let out = std::process::Command::new("curl")
            .args(["-s","-X","POST",&url,"-H","Content-Type: application/json","-H",&format!("x-goog-api-key: {key}"),"-d",&payload])
            .output();
        if let Ok(o) = out {
            let text = String::from_utf8_lossy(&o.stdout).to_string();
            if let Some(start) = text.find("\"text\":") {
                let rest = text[start+7..].trim_start().trim_start_matches('"');
                let mut end = 0; let bytes = rest.as_bytes();
                while end < bytes.len() {
                    if bytes[end] == b'\\' { end += 2; continue; }
                    if bytes[end] == b'"' { break; }
                    end += 1;
                }
                let answer = json_unescape(&rest[..end]);
                let _ = std::fs::create_dir_all(queue_dir().join("inbox"));
                let _ = std::fs::write(queue_dir().join("inbox").join(format!("{id2}.md")), answer);
            } else {
                crate::bank::log(&format!("ai-read error: {}", text.chars().take(300).collect::<String>()));
            }
        }
    });
    Ok(id)
}
