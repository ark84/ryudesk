use rusqlite::{params, Connection};
use std::path::PathBuf;

use crate::deinflect;

#[derive(Clone, Debug)]
pub struct Entry {
    pub word: String,
    pub reading: String,
    pub pos: String,
    pub gloss: String,
    pub common: bool,
    pub hook: Option<String>,
    pub hook_kind: String,
    pub simple_vi: Option<String>,
    pub explain: Option<String>,
    pub gloss_vn: Option<String>,
    pub explain_vn: Option<String>,
    pub example_vn: Option<String>,
    pub example_jp: Option<String>,
    pub example_en: Option<String>,
    pub chain: Vec<&'static str>,
    pub surface: String,
}

pub struct Dict {
    conn: Connection,
    pub path: PathBuf,
}

fn db_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            v.push(dir.join("../Resources/ryudesk.db"));
            v.push(dir.join("ryudesk.db"));
        }
    }
    v.push(PathBuf::from("data/ryudesk.db"));
    if let Some(home) = std::env::var_os("HOME") {
    }
    v
}

impl Dict {
    pub fn open() -> Result<Self, String> {
        for p in db_candidates() {
            if p.exists() {
                let conn = Connection::open(&p).map_err(|e| e.to_string())?;
                return Ok(Self { conn, path: p });
            }
        }
        Err("ryudesk.db not found (looked in app Resources, ./data)".into())
    }

    fn exists(&self, word: &str, pos_hint: Option<&str>) -> bool {
        let mut stmt = match self.conn.prepare(
            "SELECT pos FROM entries WHERE word = ?1 LIMIT 8",
        ) {
            Ok(s) => s,
            Err(_) => return false,
        };
        let rows = stmt.query_map(params![word], |r| r.get::<_, String>(0));
        match rows {
            Ok(mut it) => match pos_hint {
                None => it.next().is_some(),
                Some(hint) => it.any(|p| {
                    p.map(|p| p.to_lowercase().contains(&hint.to_lowercase()))
                        .unwrap_or(false)
                }),
            },
            Err(_) => false,
        }
    }

    fn entries_for(&self, word: &str, surface: &str, chain: Vec<&'static str>) -> Vec<Entry> {
        let mut stmt = match self.conn.prepare(
            "SELECT e.word,e.reading,e.pos,e.gloss,e.common,
                    COALESCE(g.hook,e.hook),e.hook_kind,
                    COALESCE(g.example_jp,e.example_jp),COALESCE(g.example_en,e.example_en),
                    COALESCE(o.simple_vi,g.simple_vn),g.explain,g.gloss_vn,g.explain_vn,g.example_vn
             FROM entries e LEFT JOIN overrides o ON o.word = e.word
             LEFT JOIN gen10k g ON g.word = e.word
             WHERE e.word = ?1 ORDER BY e.common DESC LIMIT 4",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![word], |r| {
            Ok(Entry {
                word: r.get(0)?,
                reading: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                pos: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                gloss: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                common: r.get::<_, i64>(4)? != 0,
                hook: r.get(5)?,
                hook_kind: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
                example_jp: r.get(7)?,
                example_en: r.get(8)?,
                simple_vi: r.get(9)?,
                explain: r.get(10)?,
                gloss_vn: r.get(11)?,
                explain_vn: r.get(12)?,
                example_vn: r.get(13)?,
                chain: chain.clone(),
                surface: surface.to_string(),
            })
        });
        match rows {
            Ok(it) => it.filter_map(|r| r.ok()).collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Longest-match lookup from char index `click` in `sentence`.
    /// Particle-ending exact hits (今日は greeting) are penalised so the
    /// shorter real word can win; alternatives stay visible on the card.
    pub fn lookup(&self, sentence: &str, click: usize) -> Vec<Entry> {
        let chars: Vec<char> = sentence.chars().collect();
        if click >= chars.len() {
            return Vec::new();
        }
        let max_len = (chars.len() - click).min(14);
        let mut best: Option<(i32, Vec<Entry>)> = None;
        for len in (1..=max_len).rev() {
            let surface: String = chars[click..click + len].iter().collect();
            let hits = deinflect::deinflect(&surface, |w, p| self.exists(w, p));
            if hits.is_empty() {
                continue;
            }
            let mut entries: Vec<Entry> = Vec::new();
            for (form, chain) in &hits {
                entries.extend(self.entries_for(form, &surface, chain.clone()));
            }
            if entries.is_empty() {
                continue;
            }
            entries.sort_by_key(|e| {
                (
                    if e.common { 0 } else { 1 },
                    if e.chain == ["exact"] { 0 } else { 1 },
                    e.chain.len(),
                )
            });
            entries.dedup_by(|a, b| a.word == b.word && a.reading == b.reading);
            let particle_end = matches!(
                surface.chars().last(),
                Some('は' | 'が' | 'を' | 'に' | 'へ' | 'と' | 'も')
            ) && entries[0].chain == ["exact"];
            let score = len as i32 * 2 - if particle_end { 3 } else { 0 };
            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((score, entries));
            }
            // longest clean hit wins immediately; only keep scanning when
            // penalised, so a shorter unpenalised hit can replace it
            if !particle_end {
                break;
            }
        }
        if let Some((_, e)) = best {
            return e.into_iter().take(5).collect();
        }
        // Fallback (2026-12-31, 鳴 in 鈴鳴): bare stem / name kanji with no
        // exact entry. Try stem+る de-inflection, then common words starting
        // with the clicked character, so a tap never dead-ends.
        let ch = chars[click].to_string();
        let stem = format!("{ch}る");
        let mut out = self.entries_for(&stem, &ch, vec!["stem"]);
        if out.is_empty() {
            if let Ok(mut stmt) = self.conn.prepare(
                "SELECT word FROM entries WHERE word LIKE ?1 || '%'
                 ORDER BY common DESC, length(word) ASC LIMIT 5",
            ) {
                let words: Vec<String> = stmt
                    .query_map(params![ch], |r| r.get(0))
                    .map(|it| it.filter_map(|r| r.ok()).collect())
                    .unwrap_or_default();
                for w in words {
                    out.extend(self.entries_for(&w, &ch, vec!["starts-with"]));
                }
            }
        }
        out.truncate(5);
        out
    }

    /// Segment a sentence into (surface, reading, dict_word) for furigana.
    /// DP over exact dictionary hits: common words beat rare long compounds
    /// (最終+兵器+登場 over 最終兵器, 2026-12-31). Unknown chars pass alone.
    pub fn segment(&self, sentence: &str) -> Vec<(String, String, String)> {
        let chars: Vec<char> = sentence.chars().collect();
        let n = chars.len();
        // best[i] = (score, next_i, segment)
        let mut best: Vec<Option<(i32, usize, (String, String, String))>> = vec![None; n + 1];
        best[n] = Some((0, n, (String::new(), String::new(), String::new())));
        for i in (0..n).rev() {
            let c = chars[i];
            let mut cand: Option<(i32, usize, (String, String, String))> = None;
            let mut consider = |score: i32, j: usize, seg: (String, String, String), cand: &mut Option<(i32, usize, (String, String, String))>| {
                if let Some((rest, _, _)) = &best[j] {
                    let total = score + rest;
                    if cand.as_ref().map(|(s, _, _)| total > *s).unwrap_or(true) {
                        *cand = Some((total, j, seg));
                    }
                }
            };
            if c == '\n' || c == ' ' || c == '　' {
                consider(0, i + 1, (c.to_string(), String::new(), String::new()), &mut cand);
            } else {
                for len in 1..=(n - i).min(8) {
                    let surface: String = chars[i..i + len].iter().collect();
                    let entries = self.entries_for(&surface, &surface, vec!["exact"]);
                    if let Some(e) = entries.iter().max_by_key(|e| e.common) {
                        let has_kanji = surface.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
                        let capped = len.min(3);
                        let score = (capped * capped * 2) as i32 + if e.common { 4 } else { 0 } - 2;
                        consider(
                            score,
                            i + len,
                            (
                                surface.clone(),
                                if has_kanji { e.reading.clone() } else { String::new() },
                                e.word.clone(),
                            ),
                            &mut cand,
                        );
                    }
                }
                // unknown single char
                consider(-1, i + 1, (c.to_string(), String::new(), String::new()), &mut cand);
            }
            best[i] = cand;
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < n {
            match &best[i] {
                Some((_, j, seg)) => {
                    out.push(seg.clone());
                    i = *j;
                }
                None => break,
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn segment_debug() {
        let d = Dict::open().unwrap();
        assert_eq!(d.segment("最終兵器登場，").iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), vec!["最終", "兵器", "登場", "，"]);
        println!("{:?}", d.lookup("最終兵器登場，", 2).iter().map(|e| (e.word.clone(), e.surface.clone())).collect::<Vec<_>>());
    }
    #[test]
    fn messy_sentence_cases() {
        let d = Dict::open().expect("db");
        let cases = [
            ("食べさせられた", "食べる"), ("決めずに", "決める"),
            ("並んで", "並ぶ"), ("深めた", "深める"),
            ("読まなかった", "読む"), ("高くなかった", "高い"),
            ("行かなきゃ", "行く"), ("見せてくれた", "見せる"),
            ("忘れちゃった", "忘れる"), ("働かされている", "働く"),
            ("買えなかった", "買う"), ("知らなかった", "知る"),
            ("忙しかった", "忙しい"), ("段取り", "段取り"),
            ("阿鼻叫喚", "阿鼻叫喚"), ("先学期", "先学期"),
            ("栄養豊富", "栄養"), ("今日は雲", "今日"), ("明日", "明日"),
            ("勉強してる", "勉強"),
        ];
        let mut passed = 0;
        for (surface, expected) in cases {
            let hits = d.lookup(surface, 0);
            let top = hits.first().map(|e| e.word.as_str()).unwrap_or("-");
            println!("{surface} -> {top} (expected {expected})");
            if top == expected {
                passed += 1;
            }
        }
        println!("walked {} / expected {} / excluded 0; passed {passed}", cases.len(), cases.len());
        assert!(passed >= 18, "passed {passed}");
    }
}
