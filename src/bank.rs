use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Saved {
    pub word: String,
    pub reading: String,
    pub state: String, // Seen | Fuzzy | Solid
    pub count: u32,
    pub source: String,
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join(".config/ryudesk")
}

fn bank_path() -> PathBuf {
    config_dir().join("bank.tsv")
}

pub fn load() -> Vec<Saved> {
    let Ok(text) = std::fs::read_to_string(bank_path()) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() < 5 {
                return None;
            }
            Some(Saved {
                word: p[0].into(),
                reading: p[1].into(),
                state: p[2].into(),
                count: p[3].parse().unwrap_or(1),
                source: p[4].into(),
            })
        })
        .collect()
}

pub fn save_all(items: &[Saved]) {
    let _ = std::fs::create_dir_all(config_dir());
    let text: Vec<String> = items
        .iter()
        .map(|s| {
            format!(
                "{}\t{}\t{}\t{}\t{}",
                s.word,
                s.reading,
                s.state,
                s.count,
                s.source.replace(['\t', '\n'], " ")
            )
        })
        .collect();
    let _ = std::fs::write(bank_path(), text.join("\n"));
}

pub fn log(msg: &str) {
    let _ = std::fs::create_dir_all(config_dir());
    let path = config_dir().join("log.txt");
    let mut old = std::fs::read_to_string(&path).unwrap_or_default();
    old.push_str(msg);
    old.push('\n');
    // keep last ~200 lines
    let lines: Vec<&str> = old.lines().collect();
    let tail = if lines.len() > 200 {
        lines[lines.len() - 200..].join("\n")
    } else {
        old
    };
    let _ = std::fs::write(path, tail);
}
