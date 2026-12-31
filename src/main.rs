mod bank;
mod deinflect;
mod dict;
mod ocr;
mod queue;

use bank::Saved;
use dict::{Dict, Entry};
use eframe::egui;
use std::sync::mpsc::{channel, Receiver};

struct Settings {
    font_size: f32,
    always_on_top: bool,
    clipboard_listen: bool,
    show_hook: bool,
    lang_vn: bool,
    expanded_w: f32,
    expanded_h: f32,
    collapsed_w: f32,
    collapsed_h: f32,
    sub_style: usize,
    sub_w: f32,
    sub_h: f32,
    sub_font: f32,
    sub_path: String,
    sub_pos: f64,
    sub_offset: f64,
    sub_lang: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { font_size: 17.0, always_on_top: true, clipboard_listen: true, show_hook: true, lang_vn: false, expanded_w: 440.0, expanded_h: 600.0, collapsed_w: 320.0, collapsed_h: 58.0, sub_style: 0, sub_w: 1100.0, sub_h: 150.0, sub_font: 29.0, sub_path: String::new(), sub_pos: 0.0, sub_offset: 0.0, sub_lang: "ja".into() }
    }
}

fn load_settings() -> Settings {
    let mut s = Settings::default();
    if let Ok(text) = std::fs::read_to_string(bank::config_dir().join("settings.txt")) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k {
                    "font_size" => s.font_size = v.parse().unwrap_or(17.0),
                    "always_on_top" => s.always_on_top = v == "1",
                    "clipboard_listen" => s.clipboard_listen = v == "1",
                    "show_hook" => s.show_hook = v == "1",
                    "lang_vn" => s.lang_vn = v == "1",
                    "expanded_w" => s.expanded_w = v.parse().unwrap_or(440.0),
                    "expanded_h" => s.expanded_h = v.parse().unwrap_or(600.0),
                    "collapsed_w" => s.collapsed_w = v.parse().unwrap_or(320.0),
                    "collapsed_h" => s.collapsed_h = v.parse().unwrap_or(58.0),
                    "sub_style" => s.sub_style = v.parse().unwrap_or(0),
                    "sub_w" => s.sub_w = v.parse().unwrap_or(1100.0),
                    "sub_h" => s.sub_h = v.parse().unwrap_or(150.0),
                    "sub_font" => s.sub_font = v.parse().unwrap_or(29.0),
                    "sub_path" => s.sub_path = v.to_string(),
                    "sub_pos" => s.sub_pos = v.parse().unwrap_or(0.0),
                    "sub_offset" => s.sub_offset = v.parse().unwrap_or(0.0),
                    "sub_lang" => s.sub_lang = v.to_string(),
                    _ => {}
                }
            }
        }
    }
    s
}

fn save_settings(s: &Settings) {
    let _ = std::fs::create_dir_all(bank::config_dir());
    let _ = std::fs::write(
        bank::config_dir().join("settings.txt"),
        format!(
            "font_size={}\nalways_on_top={}\nclipboard_listen={}\nshow_hook={}\nlang_vn={}\nexpanded_w={}\nexpanded_h={}\ncollapsed_w={}\ncollapsed_h={}\nsub_style={}\nsub_w={}\nsub_h={}\nsub_font={}\nsub_path={}\nsub_pos={}\nsub_offset={}\nsub_lang={}\n",
            s.font_size,
            if s.always_on_top { 1 } else { 0 },
            if s.clipboard_listen { 1 } else { 0 },
            if s.show_hook { 1 } else { 0 },
            if s.lang_vn { 1 } else { 0 },
            s.expanded_w, s.expanded_h, s.collapsed_w, s.collapsed_h, s.sub_style, s.sub_w, s.sub_h, s.sub_font, s.sub_path, s.sub_pos, s.sub_offset, s.sub_lang
        ),
    );
}

struct App {
    dict: Option<Dict>,
    status: String,
    sentence: String,
    hits: Vec<Entry>,
    selected: usize,
    saved: Vec<Saved>,
    collapsed: bool,
    show_saved: bool,
    last_click: usize,
    show_settings: bool,
    settings: Settings,
    queue_id: Option<String>,
    queue_state: String,
    answer: Option<String>,
    ocr_rx: Option<Receiver<Result<String, String>>>,
    last_clip: String,
    last_clip_check: std::time::Instant,
    size_grace_until: std::time::Instant,
    last_clip_count: i64,
    segments_cache: (String, Vec<(String, String, String)>),
    history: Vec<(String, usize, String)>,
    history_pos: usize,
    navigating: bool,
    queue_kind: String,
    show_practice: bool,
    practice_idx: usize,
    practice_pick: Option<usize>,
    queue_word: String,
    transcribe_rx: Option<Receiver<Result<String, String>>>,
    show_subs: bool,
    subs: Vec<(f64, f64, String)>,
    sub_pos: f64,
    sub_playing: bool,
    sub_last: std::time::Instant,
    sub_offset: f64,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::ThemePreference::Light);
        // Muse Dash design language (2026-12-31): screentone paper,
        // white panels, ink borders, square corners, red in small doses.
        let mut ink = egui::Visuals::light();
        let paper = egui::Color32::from_rgb(0xe9, 0xe9, 0xe6);
        let ink_black = egui::Color32::from_rgb(0x1a, 0x1a, 0x1a);
        let red = egui::Color32::from_rgb(0xc0, 0x39, 0x2b);
        ink.panel_fill = paper;
        ink.window_fill = paper;
        ink.extreme_bg_color = egui::Color32::WHITE;
        ink.faint_bg_color = egui::Color32::from_rgb(0xf4, 0xf4, 0xf0);
        ink.override_text_color = Some(ink_black);
        ink.hyperlink_color = red;
        ink.selection.bg_fill = egui::Color32::from_rgb(0xf5, 0xe6, 0xa8);
        ink.selection.stroke = egui::Stroke::new(1.0, ink_black);
        for w in [
            &mut ink.widgets.noninteractive,
            &mut ink.widgets.inactive,
            &mut ink.widgets.hovered,
            &mut ink.widgets.active,
            &mut ink.widgets.open,
        ] {
            w.corner_radius = egui::CornerRadius::same(3);
            w.bg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x44, 0x44, 0x44));
            w.fg_stroke = egui::Stroke::new(1.0, ink_black);
        }
        ink.widgets.inactive.bg_fill = egui::Color32::WHITE;
        ink.widgets.inactive.weak_bg_fill = egui::Color32::WHITE;
        ink.widgets.hovered.bg_fill = egui::Color32::from_rgb(0xf0, 0xee, 0xe4);
        ink.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(0xf0, 0xee, 0xe4);
        // NOT ink-black invert: egui .strong() takes active fg colour,
        // which turned the word heading white (2026-12-31)
        ink.widgets.active.bg_fill = egui::Color32::from_rgb(0xf5, 0xe6, 0xa8);
        ink.widgets.active.weak_bg_fill = egui::Color32::from_rgb(0xf5, 0xe6, 0xa8);
        ink.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, ink_black);
        cc.egui_ctx.style_mut(|style| {
            style.spacing.button_padding = egui::vec2(8.0, 3.0);
            style.spacing.item_spacing = egui::vec2(5.0, 4.0);
        });
        cc.egui_ctx.set_visuals_of(egui::Theme::Light, ink.clone());
        cc.egui_ctx.set_visuals_of(egui::Theme::Dark, ink);
        let (dict, status) = match Dict::open() {
            Ok(d) => {
                let s = format!("Dictionary ready: {}", d.path.display());
                bank::log(&s);
                (Some(d), s)
            }
            Err(e) => {
                bank::log(&format!("Dictionary failed: {e}"));
                (None, format!("★ {e}"))
            }
        };
        Self {
            dict,
            status,
            sentence: String::new(),
            hits: Vec::new(),
            selected: 0,
            saved: bank::load(),
            collapsed: false,
            show_saved: false,
            last_click: 0,
            show_settings: false,
            settings: load_settings(),
            queue_id: None,
            queue_state: String::new(),
            answer: None,
            ocr_rx: None,
            last_clip: clipboard_text(),
            last_clip_check: std::time::Instant::now(),
            size_grace_until: std::time::Instant::now(),
            last_clip_count: ocr::clipboard_image().0,
            segments_cache: (String::new(), Vec::new()),
            history: Vec::new(),
            history_pos: 0,
            navigating: false,
            queue_kind: String::new(),
            show_practice: false,
            practice_idx: 0,
            practice_pick: None,
            queue_word: String::new(),
            transcribe_rx: None,
            show_subs: false,
            subs: Vec::new(),
            sub_pos: 0.0,
            sub_playing: false,
            sub_last: std::time::Instant::now(),
            sub_offset: 0.0,
        }
    }

    fn load_subs(&mut self) {
        let path = if self.settings.sub_path.is_empty() {
            std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default())
                .join("RyuDeskTranscripts/transcript.srt")
        } else {
            std::path::PathBuf::from(&self.settings.sub_path)
        };
        let raw = std::fs::read_to_string(&path).unwrap_or_default();
        let parse_t = |t: &str| -> f64 {
            let t = t.trim().replace(',', ".");
            let parts: Vec<&str> = t.split(':').collect();
            if parts.len() == 3 {
                parts[0].parse::<f64>().unwrap_or(0.0) * 3600.0
                    + parts[1].parse::<f64>().unwrap_or(0.0) * 60.0
                    + parts[2].parse::<f64>().unwrap_or(0.0)
            } else { 0.0 }
        };
        let mut out = Vec::new();
        for block in raw.split("\n\n") {
            let lines: Vec<&str> = block.lines().collect();
            if let Some(ti) = lines.iter().position(|l| l.contains("-->")) {
                let mut it = lines[ti].split("-->");
                let start = parse_t(it.next().unwrap_or(""));
                let end = parse_t(it.next().unwrap_or(""));
                let text = lines[ti + 1..].join(" ");
                if !text.trim().is_empty() { out.push((start, end, text)); }
            }
        }
        self.status = format!("Subtitles: {} lines from {}", out.len(), path.display());
        self.subs = out;
        self.sub_pos = self.settings.sub_pos;
        self.sub_offset = self.settings.sub_offset;
        self.sub_playing = false;
    }

    fn lookup_at(&mut self, click: usize) {
        self.last_click = click;
        if has_japanese(&self.sentence) {
            bank::log(&format!(
            "lookup click={} sentence={:?} codepoints={}",
            click,
            self.sentence,
            self.sentence.chars().map(|c| format!("U+{:04X}", c as u32)).collect::<Vec<_>>().join(" ")
            ));
        }
        if !self.navigating {
            let entry = (self.sentence.clone(), click, String::new());
            if self.history.last().map(|(a, b, _)| (a.clone(), *b)) != Some((entry.0.clone(), entry.1)) {
                self.history.truncate(self.history_pos);
                self.history.push(entry);
                if self.history.len() > 50 {
                    self.history.remove(0);
                }
                self.history_pos = self.history.len();
            }
        }
        if let Some(d) = &self.dict {
            self.hits = d.lookup(&self.sentence.clone(), click);
            self.selected = 0;
            if !self.navigating && self.history_pos >= 1 && self.history_pos <= self.history.len() {
                if let Some(h) = self.hits.first() {
                    self.history[self.history_pos - 1].2 = h.word.clone();
                }
            }
            if self.hits.is_empty() {
                self.status = "No dictionary hit there — try another character.".into();
            } else {
                self.status = format!(
                    "{} → {}",
                    self.hits[0].surface, self.hits[0].word
                );
            }
        }
    }

    fn paste(&mut self) {
        match std::process::Command::new("pbpaste").env("LANG", "en_US.UTF-8").env("LC_ALL", "en_US.UTF-8").output() {
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if text.is_empty() {
                    self.status = "Clipboard empty (image? use Capture).".into();
                } else {
                    self.sentence = clean_japanese_spaces(&text);
                    self.lookup_at(0);
                }
            }
            Err(e) => self.status = format!("★ pbpaste failed: {e}"),
        }
    }

    fn capture(&mut self) {
        let (tx, rx) = channel();
        self.ocr_rx = Some(rx);
        self.status = "Drag a region to capture…".into();
        std::thread::spawn(move || {
            let path = "/tmp/ryudesk-capture.png";
            let _ = std::fs::remove_file(path);
            let run = std::process::Command::new("screencapture")
                .args(["-i", "-x", path])
                .status();
            let result = match run {
                Ok(_) if std::path::Path::new(path).exists() => ocr::recognise(path),
                Ok(_) => Err("Capture cancelled.".into()),
                Err(e) => Err(format!("screencapture failed: {e}")),
            };
            let _ = tx.send(result);
        });
    }

    fn capture_ai(&mut self) {
        let (tx, rx) = channel();
        self.ocr_rx = Some(rx);
        self.status = "Drag a region for AI read…".into();
        std::thread::spawn(move || {
            let path = "/tmp/ryudesk-capture.png";
            let _ = std::fs::remove_file(path);
            let run = std::process::Command::new("screencapture").args(["-i", "-x", path]).status();
            let result = match run {
                Ok(_) if std::path::Path::new(path).exists() => {
                    match queue::send_ai_read(path) {
                        Ok(id) => {
                            // wait for inbox answer up to ~60s
                            let mut ans = Err("★ AI read timed out.".to_string());
                            for _ in 0..360 {
                                if let Some(a) = queue::poll(&id) { ans = Ok(a); break; }
                                std::thread::sleep(std::time::Duration::from_millis(500));
                            }
                            ans
                        }
                        Err(e) => Err(e),
                    }
                }
                Ok(_) => Err("Capture cancelled.".into()),
                Err(e) => Err(format!("screencapture failed: {e}")),
            };
            let _ = tx.send(result);
        });
    }

    fn save_current(&mut self) {
        let Some(e) = self.hits.get(self.selected).cloned() else {
            return;
        };
        if let Some(s) = self
            .saved
            .iter_mut()
            .find(|s| s.word == e.word && s.reading == e.reading)
        {
            s.count += 1;
            if !self.sentence.is_empty() {
                s.source = self.sentence.clone();
            }
            self.status = format!("Seen again ×{}: {}", s.count, e.word);
        } else {
            self.saved.push(Saved {
                word: e.word.clone(),
                reading: e.reading.clone(),
                state: "Seen".into(),
                count: 1,
                source: self.sentence.clone(),
            });
            self.status = format!("Saved: {}", e.word);
        }
        bank::save_all(&self.saved);
    }

    fn ask(&mut self, kind: &str) { self.ask_inner(kind, false); }
    fn ask_inner(&mut self, kind: &str, force: bool) {
        let Some(e) = self.hits.get(self.selected).cloned() else {
            self.status = "Look up a word first.".into();
            return;
        };
        let body = format!(
            "word: {} ({})\nsurface: {}\nsentence: {}\nhook: {}\ngloss: {}\nexample: {}",
            e.word,
            e.reading,
            e.surface,
            self.sentence,
            e.hook.clone().unwrap_or_else(|| "none".into()),
            e.gloss,
            e.example_jp.clone().unwrap_or_else(|| "none".into()),
        );
        match if force { queue::send_force(kind, &body) } else { queue::send(kind, &body) } {
            Ok(id) => {
                self.queue_state = format!("Queued ({kind}) — waiting…");
                self.queue_kind = kind.to_string();
                self.queue_word = format!("{}\t{}\t{}\t{}", e.word, e.reading, e.hook.clone().unwrap_or_default(), self.sentence);
                self.queue_id = Some(id);
                self.answer = None;
            }
            Err(err) => self.status = format!("★ Queue failed: {err}"),
        }
    }
}

fn clipboard_text() -> String {
    std::process::Command::new("pbpaste").env("LANG", "en_US.UTF-8").env("LC_ALL", "en_US.UTF-8")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}


/// OCR inserts spaces inside Japanese words (兵 器, 2026-12-31); strip
/// spaces flanked by Japanese characters.
fn clean_japanese_spaces(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let jp = |c: char| ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c);
    // OCR variant kanji -> standard (噐 U+5650 -> 器, 2026-12-31)
    let chars: Vec<char> = chars
        .iter()
        .map(|c| match c {
            '噐' => '器',
            '髙' => '高',
            '﨑' => '崎',
            '芦' => '芦',
            '舘' => '館',
            '遙' => '遥',
            '凛' => '凜',
            other => *other,
        })
        .collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if (*c == ' ' || *c == '　')
            && i > 0
            && i + 1 < chars.len()
            && jp(chars[i - 1])
            && jp(chars[i + 1])
        {
            continue;
        }
        out.push(*c);
    }
    out
}

fn has_japanese(text: &str) -> bool {
    text.chars().any(|c| {
        ('\u{3040}'..='\u{30ff}').contains(&c)
            || ('\u{4e00}'..='\u{9fff}').contains(&c)
            || c == '々'
    })
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Fallback chain: Hiragino for Japanese, Arial Unicode for Vietnamese
    // diacritics (Hiragino lacks them: hậu rendered h□u, 2026-12-31).
    let family = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    // Hiragino first for Japanese. Arial Unicode first broke Japanese
    // (??????, 2026-12-31); Vietnamese hook text uses its own family below
    // because Hiragino's partial Vietnamese glyphs render misplaced.
    for (name, path) in [
        ("hiragino", "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc"),
        ("arial-unicode", "/System/Library/Fonts/Supplemental/Arial Unicode.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                name.into(),
                egui::FontData::from_owned(bytes).into(),
            );
            family.push(name.into());
            bank::log(&format!("Font loaded: {path}"));
        }
    }
    // move loaded system fonts ahead of egui defaults
    let loaded: Vec<String> = family
        .iter()
        .filter(|n| *n == "hiragino" || *n == "arial-unicode")
        .cloned()
        .collect();
    family.retain(|n| n != "hiragino" && n != "arial-unicode");
    for (i, name) in loaded.into_iter().enumerate() {
        family.insert(i, name);
    }
    // Embedded Noto Sans for Vietnamese: system fonts rendered stacked
    // diacritics misplaced in egui (hậu/thực, 2026-12-31). OFL licensed.
    fonts.font_data.insert(
        "noto-vn".into(),
        egui::FontData::from_static(include_bytes!("../assets/NotoSans.ttf")).into(),
    );
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/ヒラギノ明朝 ProN.ttc") {
        fonts.font_data.insert(
            "mincho".into(),
            egui::FontData::from_owned(bytes).into(),
        );
        fonts.families.insert(
            egui::FontFamily::Name("mincho".into()),
            vec!["mincho".into(), "hiragino".into()],
        );
    }
    fonts.families.insert(
        egui::FontFamily::Name("vn".into()),
        vec!["noto-vn".into()],
    );
    // Latin from Noto (Hiragino Latin metrics sit misaligned in egui
    // buttons, 2026-12-31); Japanese glyphs fall through to Hiragino.
    // Symbols from embedded Noto Sans Symbols 2: fallback-font glyphs
    // (★ ◀ ▶) rendered misaligned (2026-12-31). Root fix, not deletion.
    fonts.font_data.insert(
        "noto-symbols".into(),
        egui::FontData::from_static(include_bytes!("../assets/NotoSansSymbols2.ttf")).into(),
    );
    // Japanese from embedded Noto Sans JP Regular: Hiragino glyphs sit
    // misaligned in egui buttons (history chips, 2026-12-31)
    fonts.font_data.insert(
        "noto-jp".into(),
        egui::FontData::from_static(include_bytes!("../assets/NotoSansJP.ttf")).into(),
    );
    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.insert(0, "noto-vn".into());
        prop.insert(1, "noto-symbols".into());
        prop.insert(2, "noto-jp".into());
    }
    ctx.set_fonts(fonts);
}

impl eframe::App for App {

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {

        if self.show_subs {
            if self.sub_playing {
                self.sub_pos += self.sub_last.elapsed().as_secs_f64();
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            self.sub_last = std::time::Instant::now();
            let fs = self.settings.font_size;
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("ryudesk-subs"),
                egui::ViewportBuilder::default()
                    .with_title("RyuDesk Subs")
                    .with_inner_size([self.settings.sub_w, self.settings.sub_h])
                    .with_min_inner_size([400.0, 90.0])
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_always_on_top(),
                |ctx, _class| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
                        .show(ctx, |ui| {
                            let bg = ui.interact(ui.max_rect(), egui::Id::new("subs-drag"), egui::Sense::drag());
                            if bg.dragged() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                            let t = self.sub_pos + self.sub_offset;
                            let total = self.subs.last().map(|x| x.1).unwrap_or(0.0);
                            let fmt_t = |x: f64| format!("{}:{:02}", (x / 60.0) as i64, (x % 60.0) as i64);
                            let (sub_text_color, sub_box_alpha, sub_outline) = match self.settings.sub_style % 4 {
                                1 => (egui::Color32::from_rgb(0xff, 0xe6, 0x6b), 45u8, true),
                                2 => (egui::Color32::WHITE, 190u8, false),
                                3 => (egui::Color32::WHITE, 0u8, true),
                                _ => (egui::Color32::WHITE, 45u8, true),
                            };
                            let sub_fs = self.settings.sub_font;
                            ui.vertical_centered(|ui| {
                                egui::Frame::NONE
                                    .fill(egui::Color32::from_black_alpha(sub_box_alpha))
                                    .corner_radius(8.0)
                                    .inner_margin(egui::Margin::symmetric(18, 8))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        if self.subs.is_empty() {
                                            ui.label(egui::RichText::new("No subtitles — run transcribe.sh first").size(fs + 8.0).color(egui::Color32::WHITE));
                                        } else {
                                            let cur = self.subs.iter().position(|x| t >= x.0 && t <= x.1)
                                                .or_else(|| self.subs.iter().rposition(|x| x.0 <= t));
                                            let line = cur.map(|ci| self.subs[ci].2.clone()).unwrap_or_else(|| self.subs[0].2.clone());
                                            let avail = ui.available_width();
                                            let mut rows: Vec<Vec<(usize, char)>> = vec![Vec::new()];
                                            let mut row_w = 0.0f32;
                                            for (i, ch) in line.chars().enumerate() {
                                                let w = if (ch as u32) < 128 { sub_fs * 0.55 } else { sub_fs };
                                                if row_w + w > avail - 16.0 && !rows.last().unwrap().is_empty() {
                                                    rows.push(Vec::new());
                                                    row_w = 0.0;
                                                }
                                                rows.last_mut().unwrap().push((i, ch));
                                                row_w += w;
                                            }
                                            for row in rows {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 0.0;
                                                    let est: f32 = row.iter().map(|(_, c)| if (*c as u32) < 128 { sub_fs * 0.55 } else { sub_fs }).sum();
                                                    let spacer = ((ui.available_width() - est) / 2.0).max(0.0);
                                                    ui.add_space(spacer);
                                                    for (i, ch) in row {
                                                        let w = if (ch as u32) < 128 { sub_fs * 0.55 } else { sub_fs };
                                                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, sub_fs + 6.0), egui::Sense::click());
                                                        let font = egui::FontId::proportional(sub_fs);
                                                        if sub_outline {
                                                            for (dx, dy) in [(1.5, 0.0), (-1.5, 0.0), (0.0, 1.5), (0.0, -1.5), (1.1, 1.1), (-1.1, 1.1), (1.1, -1.1), (-1.1, -1.1)] {
                                                                ui.painter().text(rect.center() + egui::vec2(dx, dy), egui::Align2::CENTER_CENTER, ch.to_string(), font.clone(), egui::Color32::from_black_alpha(200));
                                                            }
                                                        }
                                                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, ch.to_string(), font, sub_text_color);
                                                        if resp.clicked() {
                                                            self.sentence = line.clone();
                                                            self.lookup_at(i);
                                                        }
                                                    }
                                                });
                                            }
                                        }
                                    });
                                ui.horizontal(|ui| {
                                    ui.add_space(((ui.available_width() - 560.0) / 2.0).max(0.0));
                                    if (self.settings.sub_pos - self.sub_pos).abs() > 1.0 || (self.settings.sub_offset - self.sub_offset).abs() > 0.01 {
                                        self.settings.sub_pos = self.sub_pos;
                                        self.settings.sub_offset = self.sub_offset;
                                        save_settings(&self.settings);
                                    }
                                    if ui.button(if self.sub_playing { "Pause" } else { "Play" }).clicked() {
                                        self.sub_playing = !self.sub_playing;
                                        self.sub_last = std::time::Instant::now();
                                    }
                                    if ui.button("Restart").clicked() { self.sub_pos = 0.0; }
                                    if ui.button("◀").clicked() {
                                        if let Some(prev) = self.subs.iter().rev().find(|x| x.0 < t - 0.5) {
                                            self.sub_pos = (prev.0 - self.sub_offset).max(0.0);
                                        }
                                    }
                                    if ui.button("▶").clicked() {
                                        if let Some(next) = self.subs.iter().find(|x| x.0 > t + 0.1) {
                                            self.sub_pos = (next.0 - self.sub_offset).max(0.0);
                                        }
                                    }
                                    if ui.button("-0.5s").clicked() { self.sub_offset -= 0.5; }
                                    if ui.button("+0.5s").clicked() { self.sub_offset += 0.5; }
                                    ui.label(egui::RichText::new(format!("{} / {}  {:+.1}s", fmt_t(t.max(0.0)), fmt_t(total), self.sub_offset)).color(egui::Color32::WHITE));
                                    if ui.button("Close subs").clicked() { self.show_subs = false; }
                                    if ui.button("Open sub file").clicked() {
                                        if let Ok(out) = std::process::Command::new("osascript")
                                            .args(["-e", "POSIX path of (choose file with prompt \"Open subtitle file\" of type {\"srt\", \"vtt\", \"txt\"})"])
                                            .output()
                                        {
                                            let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                                            if !picked.is_empty() {
                                                self.settings.sub_path = picked;
                                                save_settings(&self.settings);
                                                self.load_subs();
                                            }
                                        }
                                    }
                                    let style_name = ["Classic", "Cinema", "Manga box", "No box"][self.settings.sub_style % 4];
                                    if ui.button(format!("Style: {style_name}")).clicked() {
                                        self.settings.sub_style = (self.settings.sub_style + 1) % 4;
                                        save_settings(&self.settings);
                                    }
                                    if ui.button("A-").clicked() { self.settings.sub_font = (self.settings.sub_font - 2.0).max(16.0); save_settings(&self.settings); }
                                    if ui.button("A+").clicked() { self.settings.sub_font = (self.settings.sub_font + 2.0).min(48.0); save_settings(&self.settings); }
                                    let cur_size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
                                    if let Some(sz) = cur_size {
                                        if (sz.x - self.settings.sub_w).abs() > 2.0 || (sz.y - self.settings.sub_h).abs() > 2.0 {
                                            self.settings.sub_w = sz.x;
                                            self.settings.sub_h = sz.y;
                                            save_settings(&self.settings);
                                        }
                                    }
                                });
                            });
                        });
                },
            );
        }

        // fast repaint while OCR runs, slow otherwise (capture lag fix)
        ctx.request_repaint_after(std::time::Duration::from_millis(
            if self.ocr_rx.is_some() { 50 } else { 700 },
        ));
        if self.settings.clipboard_listen
            && self.last_clip_check.elapsed() >= std::time::Duration::from_millis(700)
        {
            self.last_clip_check = std::time::Instant::now();
            let (count, image) = ocr::clipboard_image();
            let clip_changed = count != self.last_clip_count;
            if clip_changed {
                self.last_clip_count = count;
                if let Some(png) = image {
                    let path = "/tmp/ryudesk-clipboard.png";
                    if std::fs::write(path, &png).is_ok() {
                        match ocr::recognise(path) {
                            Ok(text) if has_japanese(&text) => {
                                self.sentence = clean_japanese_spaces(text.trim());
                                self.collapsed = false;
                                self.size_grace_until = std::time::Instant::now() + std::time::Duration::from_millis(600);
                                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(self.settings.expanded_w, self.settings.expanded_h)));
                                self.lookup_at(0);
                                self.status = "OCR from clipboard image — tap a character.".into();
                            }
                            Ok(_) => {}
                            Err(e) => self.status = format!("★ {e}"),
                        }
                    }
                }
            }
            // pbpaste spawns a process: only when pasteboard actually changed
            let clip = if clip_changed { clipboard_text() } else { self.last_clip.clone() };
            if clip != self.last_clip {
                bank::log(&format!(
                    "clipboard change: {} chars, japanese={}",
                    clip.chars().count(),
                    has_japanese(&clip)
                ));
                self.last_clip = clip.clone();
                if has_japanese(&clip) && clip.chars().count() <= 500 {
                    self.sentence = clean_japanese_spaces(&clip);
                    self.collapsed = false;
                    self.size_grace_until = std::time::Instant::now() + std::time::Duration::from_millis(600);
                                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(self.settings.expanded_w, self.settings.expanded_h)));
                    self.lookup_at(0);
                    self.status = "From clipboard — tap a character.".into();
                }
            }
        }

        if let Some(rx) = &self.ocr_rx {
            if let Ok(result) = rx.try_recv() {
                self.ocr_rx = None;
                match result {
                    Ok(text) if !text.trim().is_empty() => {
                        self.sentence = clean_japanese_spaces(text.trim());
                        self.collapsed = false;
                        self.size_grace_until = std::time::Instant::now() + std::time::Duration::from_millis(600);
                                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(self.settings.expanded_w, self.settings.expanded_h)));
                        self.status = "OCR done — tap a word.".into();
                        self.lookup_at(0);
                    }
                    Ok(_) => self.status = "★ OCR found no text. Raw crop kept at /tmp/ryudesk-capture.png".into(),
                    Err(e) => self.status = format!("★ {e}"),
                }
            }
        }
        if let Some(rx) = &self.transcribe_rx {
            if let Ok(result) = rx.try_recv() {
                self.transcribe_rx = None;
                match result {
                    Ok(msg) => {
                        let (msg, path) = match msg.split_once('\t') {
                            Some((m, p)) => (m.to_string(), p.to_string()),
                            None => (msg, String::new()),
                        };
                        self.settings.sub_path = path;
                        self.settings.sub_pos = 0.0;
                        self.settings.sub_offset = 0.0;
                        save_settings(&self.settings);
                        self.load_subs();
                        self.show_subs = true;
                        self.status = msg;
                    }
                    Err(e) => self.status = format!("★ Transcribe failed: {e}"),
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        if let Some(id) = &self.queue_id {
            if let Some(answer) = queue::poll(id) {
                if self.queue_kind == "make-practice" && answer.contains("Q:") {
                    let path = bank::config_dir().join("practice.txt");
                    let mut prev = std::fs::read_to_string(&path).unwrap_or_default();
                    prev.push_str(&answer);
                    prev.push_str("\n---\n");
                    let _ = std::fs::write(&path, prev);
                    // structured store for later test/flashcard generation
                    let get = |p: &str| answer.lines().find_map(|l| l.strip_prefix(p)).unwrap_or("").trim().to_string();
                    let parts: Vec<&str> = self.queue_word.split('\t').collect();
                    let (w, r, h, src) = (parts.first().copied().unwrap_or(""), parts.get(1).copied().unwrap_or(""), parts.get(2).copied().unwrap_or(""), parts.get(3).copied().unwrap_or(""));
                    let rec = serde_json::json!({
                        "word": w, "reading": r, "hook": h, "question": get("Q:"),
                        "choices": [get("1:"), get("2:"), get("3:"), get("4:")],
                        "answer": get("A:").parse::<usize>().unwrap_or(0),
                        "source_sentence": src,
                        "created": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
                    }).to_string() + "\n";
                    let jpath = bank::config_dir().join("practice.jsonl");
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&jpath) {
                        let _ = f.write_all(rec.as_bytes());
                    }
                    self.answer = Some("Saved to practice data (~/.config/ryudesk/practice.jsonl).".into());
                } else {
                    self.answer = Some(answer);
                }
                self.queue_state = "Done".into();
                self.queue_id = None;
            }
        }
        // dropped files: text or image
        let dropped: Vec<_> = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            if let Some(path) = &f.path {
                let p = path.to_string_lossy().to_string();
                if p.ends_with(".txt") || p.ends_with(".md") {
                    if let Ok(t) = std::fs::read_to_string(path) {
                        self.sentence = clean_japanese_spaces(t.trim());
                        self.lookup_at(0);
                    }
                } else {
                    match ocr::recognise(&p) {
                        Ok(t) => {
                            self.sentence = clean_japanese_spaces(t.trim());
                            self.lookup_at(0);
                        }
                        Err(e) => self.status = format!("★ {e}"),
                    }
                }
            }
        }

        // remember window size per mode (2026-12-31)
        if std::time::Instant::now() >= self.size_grace_until {
        if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
            let (w, h) = (rect.width(), rect.height());
            let changed = if self.collapsed {
                (self.settings.collapsed_w - w).abs() > 1.0 || (self.settings.collapsed_h - h).abs() > 1.0
            } else {
                (self.settings.expanded_w - w).abs() > 1.0 || (self.settings.expanded_h - h).abs() > 1.0
            };
            if changed && w > 50.0 && h > 30.0 {
                if self.collapsed {
                    self.settings.collapsed_w = w;
                    self.settings.collapsed_h = h;
                } else {
                    self.settings.expanded_w = w;
                    self.settings.expanded_h = h;
                }
                save_settings(&self.settings);
            }
        }
        }
        let fs = self.settings.font_size;
        egui::CentralPanel::default().show(ctx, |ui| {
            // whole background drags the window (buttons on top still click)
            {
                let bg = ui.interact(ui.max_rect(), egui::Id::new("collapsed-drag"), egui::Sense::drag());
                if bg.dragged() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }
            // drag strip: full-width handle (title-bar drag v1 did not take)
            let (drag_rect, drag_resp) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 0.0),
                egui::Sense::drag(),
            );
            // halftone header: white panel, ink border, screentone dots
            if false {
            ui.painter().rect_filled(drag_rect, 0.0, egui::Color32::WHITE);
            let dot = egui::Color32::from_rgb(0xc9, 0xc9, 0xc4);
            if !self.collapsed {
            let mut y = drag_rect.top() + 4.0;
            while y < drag_rect.bottom() - 2.0 {
                let mut x = drag_rect.left() + 4.0;
                while x < drag_rect.right() - 2.0 {
                    ui.painter().circle_filled(egui::pos2(x, y), 1.1, dot);
                    x += 7.0;
                }
                y += 7.0;
            }
            }
            ui.painter().rect_stroke(
                drag_rect,
                0.0,
                egui::Stroke::new(2.0, egui::Color32::from_rgb(0x1a, 0x1a, 0x1a)),
                egui::StrokeKind::Inside,
            );
            // small red stamp, colour in a small dose
            if !self.collapsed && drag_rect.width() > 300.0 {
            let stamp = egui::Rect::from_min_size(
                egui::pos2(drag_rect.right() - 34.0, drag_rect.top() + 5.0),
                egui::vec2(26.0, 20.0),
            );
            ui.painter().rect_filled(stamp, 0.0, egui::Color32::from_rgb(0xc0, 0x39, 0x2b));
            ui.painter().text(
                stamp.center(),
                egui::Align2::CENTER_CENTER,
                "辞書",
                egui::FontId::proportional(11.0),
                egui::Color32::WHITE,
            );
            }
            ui.painter().text(
                drag_rect.left_center() + egui::vec2(8.0, 0.0),
                egui::Align2::LEFT_CENTER,
                if self.collapsed { "RyuDesk" } else { "RyuDesk  ·  drag here" },
                egui::FontId::proportional(fs),
                ui.visuals().text_color(),
            );
            }
            if drag_resp.dragged() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(if self.collapsed { "Expand" } else { "Collapse" }).clicked() {
                    self.collapsed = !self.collapsed;
                    let size = if self.collapsed {
                        egui::vec2(self.settings.collapsed_w, self.settings.collapsed_h)
                    } else {
                        egui::vec2(self.settings.expanded_w, self.settings.expanded_h)
                    };
                    self.size_grace_until = std::time::Instant::now() + std::time::Duration::from_millis(600);
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                }
                if !self.collapsed {
                    if ui.button("Subs").clicked() {
                        self.show_subs = !self.show_subs;
                        if self.show_subs { self.load_subs(); }
                    }
                    if ui.button("Settings").clicked() {
                        self.show_settings = !self.show_settings;
                    }
                }
                if self.collapsed && ui.button("Capture").clicked() {
                    self.capture();
                }
                if ui.button("Quit").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            if self.collapsed {
                return;
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.button(egui::RichText::new("Paste text").size(fs)).clicked() {
                    self.paste();
                }
                if ui.button(if self.settings.clipboard_listen { "Pause clipboard" } else { "Resume clipboard" }).clicked() {
                    self.settings.clipboard_listen = !self.settings.clipboard_listen;
                    save_settings(&self.settings);
                }
                if ui.button(egui::RichText::new("Capture region").size(fs)).clicked() {
                    self.capture();
                }
                if ui.button(egui::RichText::new("AI read region").size(fs)).clicked() {
                    self.capture_ai();
                }
            });
            ui.horizontal_wrapped(|ui| {
                    ui.label("Sub lang:");
                    for lang in ["ja", "en", "vi", "ko", "zh"] {
                        if ui.selectable_label(self.settings.sub_lang == lang, lang).clicked() {
                            self.settings.sub_lang = lang.to_string();
                            save_settings(&self.settings);
                        }
                    }
                    if ui.button(if self.transcribe_rx.is_some() { "Transcribing…" } else { "Transcribe link" }).clicked() && self.transcribe_rx.is_none() {
                        let url = clipboard_text().trim().to_string();
                        if url.contains("youtube.com") || url.contains("youtu.be") {
                            let sub_lang = self.settings.sub_lang.clone();
                            let picked = std::process::Command::new("osascript")
                                .args(["-e", "POSIX path of (choose file name with prompt \"Save subtitle as\" default name \"transcript.srt\")"])
                                .output()
                                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                                .unwrap_or_default();
                            if picked.is_empty() {
                                self.status = "Transcribe cancelled.".into();
                            } else {
                            let (tx, rx) = channel();
                            self.transcribe_rx = Some(rx);
                            self.status = format!("Transcribing {url} …");
                            std::thread::spawn(move || {
                                let script = std::env::current_exe().ok()
                                    .and_then(|e| e.parent().map(|d| d.join("../Resources/tools/transcribe.sh")))
                                    .filter(|p| p.exists())
                                    .map(|p| p.to_string_lossy().to_string())
                                    .unwrap_or_else(|| "tools/transcribe.sh".to_string());
                                let out = std::process::Command::new("/bin/zsh")
                                    .args([&script, &url, &picked, &sub_lang])
                                    .output();
                                let msg = match out {
                                    Ok(o) if o.status.success() => Ok(format!("Transcript ready — subtitles loaded.\t{picked}")),
                                    Ok(o) => Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("unknown error").to_string()),
                                    Err(e) => Err(e.to_string()),
                                };
                                let _ = tx.send(msg);
                            });
                            }
                        } else {
                            self.status = "★ Copy a YouTube link first, then Transcribe link.".into();
                        }
                    }
            });
            ui.label(egui::RichText::new(&self.status).small().weak());

            if self.show_settings {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Text size");
                    if ui
                        .add(egui::Slider::new(&mut self.settings.font_size, 13.0..=26.0))
                        .changed()
                    {
                        save_settings(&self.settings);
                    }
                });
                if ui
                    .checkbox(&mut self.settings.always_on_top, "Always on top")
                    .changed()
                {
                    save_settings(&self.settings);
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                        if self.settings.always_on_top {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        },
                    ));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(if queue::has_api_key() {
                        "Gemini API key: saved (direct engine)"
                    } else {
                        "Gemini API key: none"
                    });
                    if ui.button("Paste API key from clipboard").clicked() {
                        let clip = clipboard_text();
                        if clip.trim().len() > 10 {
                            match queue::save_api_key(&clip) {
                                Ok(()) => self.status = "Gemini API key saved.".into(),
                                Err(e) => self.status = format!("★ Key save failed: {e}"),
                            }
                        } else {
                            self.status = "★ Clipboard does not look like a key.".into();
                        }
                    }
                });
                if ui
                    .checkbox(&mut self.settings.clipboard_listen, "Listen to clipboard (Japanese only)")
                    .changed()
                {
                    save_settings(&self.settings);
                    self.last_clip = clipboard_text();
                }
                if ui
                    .checkbox(&mut self.settings.show_hook, "Show Hán Việt hook")
                    .changed()
                {
                    save_settings(&self.settings);
                }
                if ui
                    .checkbox(&mut self.settings.lang_vn, "Vietnamese explanations")
                    .changed()
                {
                    save_settings(&self.settings);
                }
                if ui.button("Export saved words for Anki (.tsv)").clicked() {
                    let picked = std::process::Command::new("osascript")
                        .args(["-e", "POSIX path of (choose file name with prompt \"Export Anki TSV as\" default name \"ryudesk-anki.tsv\")"])
                        .output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                    if !picked.is_empty() {
                        let mut out = String::from("#separator:tab\n#html:false\n#columns:Word\tReading\tHook\tMeaning\tExample\tSource\n");
                        for sv in &self.saved {
                            let e = self.dict.as_ref().and_then(|d| d.lookup(&sv.word, 0).into_iter().find(|e| e.word == sv.word));
                            let hook = e.as_ref().and_then(|e| e.hook.clone()).unwrap_or_default();
                            let gloss = e.as_ref().map(|e| e.gloss.clone()).unwrap_or_default();
                            let ex = e.as_ref().and_then(|e| e.example_jp.clone()).unwrap_or_default();
                            let clean = |t: &str| t.replace(['\t', '\n', '\r'], " ");
                            out.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", clean(&sv.word), clean(&sv.reading), clean(&hook), clean(&gloss), clean(&ex), clean(&sv.source)));
                        }
                        match std::fs::write(&picked, out) {
                            Ok(()) => self.status = format!("Anki export: {} words -> {picked}", self.saved.len()),
                            Err(err) => self.status = format!("★ Export failed: {err}"),
                        }
                    }
                }
                ui.label("Log: ~/.config/ryudesk/log.txt");
            }

            if !self.sentence.is_empty() {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Tap a character:");
                    if ui.button("Translate sentence").clicked() {
                        let body = format!("sentence: {}", self.sentence);
                        match queue::send("translate-sentence", &body) {
                            Ok(id) => {
                                self.queue_state = "Queued (translate) — waiting for AI key…".into();
                                self.queue_id = Some(id);
                                self.answer = None;
                            }
                            Err(err) => self.status = format!("★ Queue failed: {err}"),
                        }
                    }
                });
                if self.segments_cache.0 != self.sentence {
                    if let Some(d) = &self.dict {
                        self.segments_cache = (self.sentence.clone(), d.segment(&self.sentence.clone()));
                    }
                }
                {
                    let segments = self.segments_cache.1.clone();
                    let mut seg_click: Option<usize> = None;
                    let mut char_pos = 0usize;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
                        for (surface, reading, _word) in &segments {
                            let start = char_pos;
                            char_pos += surface.chars().count();
                            if surface == "\n" {
                                ui.end_row();
                                continue;
                            }
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                ui.label(
                                    egui::RichText::new(if reading.is_empty() { " " } else { reading })
                                        .size(fs - 5.0)
                                        .weak(),
                                );
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                    for (off, c) in surface.chars().enumerate() {
                                        if ui
                                            .add(egui::Button::new(egui::RichText::new(c.to_string()).size(fs + 3.0)).frame(false))
                                            .clicked()
                                        {
                                            seg_click = Some(start + off);
                                        }
                                    }
                                });
                            });
                        }
                    });
                    if let Some(i) = seg_click {
                        self.lookup_at(i);
                    }
                }
            }

            ui.horizontal_wrapped(|ui| {
                let can_prev = self.history_pos > 1;
                let can_next = self.history_pos < self.history.len();
                if ui.add_enabled(can_prev, egui::Button::new("◀ Prev")).clicked() {
                    self.history_pos -= 1;
                    let (sent, click, _) = self.history[self.history_pos - 1].clone();
                    self.sentence = sent;
                    self.navigating = true;
                    self.lookup_at(click);
                    self.navigating = false;
                }
                if ui.add_enabled(can_next, egui::Button::new("Next ▶")).clicked() {
                    self.history_pos += 1;
                    let (sent, click, _) = self.history[self.history_pos - 1].clone();
                    self.sentence = sent;
                    self.navigating = true;
                    self.lookup_at(click);
                    self.navigating = false;
                }
                ui.label(format!("{}/{}", self.history_pos, self.history.len()));
            });
            if self.history.len() > 1 {
                let mut jump: Option<usize> = None;
                ui.horizontal_wrapped(|ui| {
                    let start = self.history_pos.saturating_sub(3);
                    let end = (self.history_pos + 2).min(self.history.len());
                    for idx in start..end {
                        let label = if self.history[idx].2.is_empty() {
                            "…".to_string()
                        } else {
                            self.history[idx].2.clone()
                        };
                        let text = if idx + 1 == self.history_pos {
                            egui::RichText::new(label).strong()
                        } else {
                            egui::RichText::new(label).weak()
                        };
                        if ui.button(text).clicked() {
                            jump = Some(idx + 1);
                        }
                    }
                });
                if let Some(pos) = jump {
                    self.history_pos = pos;
                    let (sent, click, _) = self.history[pos - 1].clone();
                    self.sentence = sent;
                    self.navigating = true;
                    self.lookup_at(click);
                    self.navigating = false;
                }
            }
            if let Some(e) = self.hits.get(self.selected).cloned() {
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("{}  {}", e.word, e.reading))
                        .family(egui::FontFamily::Name("mincho".into()))
                        .size(fs + 10.0)
                        .strong(),
                );
                if self.settings.show_hook { match (&e.hook, e.hook_kind.as_str()) {
                    (Some(hook), "partial") => {
                        ui.label(egui::RichText::new(format!("{hook} (kanji part)")).size(fs + 2.0).family(egui::FontFamily::Name("vn".into())));
                    }
                    (Some(hook), _) => {
                        let line = match &e.simple_vi {
                            Some(vi) => format!("{hook} → {vi}"),
                            None => hook.clone(),
                        };
                        ui.label(egui::RichText::new(line).size(fs + 2.0).family(egui::FontFamily::Name("vn".into())));
                    }
                    (None, "none") => {
                        ui.label(egui::RichText::new("no Hán Việt hook").size(fs).weak());
                    }
                    _ => {
                        ui.label(egui::RichText::new("★ hook missing").size(fs));
                    }
                } }
                if self.settings.lang_vn {
                    if let Some(g) = &e.gloss_vn {
                        ui.label(egui::RichText::new(g).size(fs).family(egui::FontFamily::Name("vn".into())));
                    } else {
                        ui.label(egui::RichText::new(&e.gloss).size(fs));
                    }
                    if let Some(ex) = &e.explain_vn {
                        ui.label(egui::RichText::new(ex).size(fs).family(egui::FontFamily::Name("vn".into())));
                    }
                } else {
                    ui.label(egui::RichText::new(&e.gloss).size(fs));
                    if let Some(ex) = &e.explain {
                        ui.label(egui::RichText::new(ex).size(fs));
                    }
                }
                if !e.pos.is_empty() {
                    ui.label(egui::RichText::new(&e.pos).small().weak());
                }
                if e.chain != ["exact"] {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} → {} ({})",
                            e.surface,
                            e.word,
                            e.chain.join(" + ")
                        ))
                        .small()
                        .weak(),
                    );
                }
                let mut example_click: Option<(String, usize)> = None;
                match &e.example_jp {
                    Some(jp) => {
                        // example chars clickable for lookup (2026-12-31)
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
                            for (i, c) in jp.chars().enumerate() {
                                if ui
                                    .add(egui::Button::new(egui::RichText::new(c.to_string()).size(fs)).frame(false))
                                    .clicked()
                                {
                                    example_click = Some((jp.clone(), i));
                                }
                            }
                        });
                        if self.settings.lang_vn {
                            if let Some(vn) = &e.example_vn {
                                ui.label(egui::RichText::new(vn).small().weak().family(egui::FontFamily::Name("vn".into())));
                            }
                        } else if let Some(en) = &e.example_en {
                            ui.label(egui::RichText::new(en).small().weak());
                        }
                        ui.label(egui::RichText::new("example: Tatoeba via JMdict").small().weak());
                    }
                    None => {
                        ui.label(egui::RichText::new("no offline example").small().weak());
                    }
                }
                if let Some((jp, i)) = example_click {
                    self.sentence = jp;
                    self.lookup_at(i);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(egui::RichText::new("Save").size(fs)).clicked() {
                        self.save_current();
                    }
                    if ui.button("Explain nuance").clicked() {
                        self.ask("explain-nuance");
                    }
                    if ui.button("Better example").clicked() {
                        self.ask("better-example");
                    }
                    if ui.button("Make practice").clicked() {
                        self.ask("make-practice");
                    }
                    if !self.queue_kind.is_empty() && ui.button("Regenerate").clicked() {
                        let k = self.queue_kind.clone();
                        self.ask_inner(&k, true);
                    }
                    if ui.button("Flag wrong").clicked() {
                        if let Some(e) = self.hits.get(self.selected) {
                            let line = serde_json::json!({"word": e.word, "reading": e.reading, "sentence": self.sentence}).to_string() + "\n";
                            use std::io::Write;
                            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true)
                                .open(bank::config_dir().join("flags.jsonl")) {
                                let _ = f.write_all(line.as_bytes());
                            }
                            self.status = format!("Flagged: {}", e.word);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Span:");
                    if ui.button("◀").clicked() && self.last_click > 0 {
                        let c = self.last_click - 1;
                        self.lookup_at(c);
                    }
                    if ui.button("▶").clicked() {
                        let c = self.last_click + 1;
                        self.lookup_at(c);
                    }
                });
                if self.hits.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Also:");
                        for (i, h) in self.hits.iter().enumerate() {
                            if i == self.selected {
                                continue;
                            }
                            if ui
                                .button(format!("{} {}", h.word, h.reading))
                                .clicked()
                            {
                                self.selected = i;
                            }
                        }
                    });
                }
            }

            if !self.queue_state.is_empty() {
                ui.separator();
                ui.label(&self.queue_state);
            }
            if let Some(answer) = &self.answer {
                egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                    ui.label(answer);
                });
            }
        });
    }
}

fn main() -> eframe::Result {
    let s = load_settings();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RyuDesk")
            .with_inner_size([s.expanded_w, s.expanded_h])
            .with_min_inner_size([200.0, 48.0])
            .with_resizable(true)
            .with_always_on_top()
            .with_decorations(false)
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native(
        "RyuDesk",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
