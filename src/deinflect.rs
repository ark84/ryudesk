//! Port of proof2.py transforms (18/20 top-1 on messy sentences).
//! BFS de-inflection; candidates validated against JMdict POS by caller.

use std::collections::HashSet;

fn map_last(s: &str, table: &[(char, char)]) -> Option<String> {
    let mut chars: Vec<char> = s.chars().collect();
    let last = *chars.last()?;
    let (_, u) = table.iter().find(|(a, _)| *a == last)?;
    *chars.last_mut().unwrap() = *u;
    Some(chars.into_iter().collect())
}

const A2U: &[(char, char)] = &[
    ('か', 'く'), ('が', 'ぐ'), ('さ', 'す'), ('た', 'つ'), ('な', 'ぬ'),
    ('ば', 'ぶ'), ('ま', 'む'), ('ら', 'る'), ('わ', 'う'),
];
const I2U: &[(char, char)] = &[
    ('き', 'く'), ('ぎ', 'ぐ'), ('し', 'す'), ('ち', 'つ'), ('に', 'ぬ'),
    ('び', 'ぶ'), ('み', 'む'), ('り', 'る'), ('い', 'う'),
];
const E2U: &[(char, char)] = &[
    ('け', 'く'), ('げ', 'ぐ'), ('せ', 'す'), ('て', 'つ'), ('ね', 'ぬ'),
    ('べ', 'ぶ'), ('め', 'む'), ('れ', 'る'), ('え', 'う'),
];
const O2U: &[(char, char)] = &[
    ('こ', 'く'), ('ご', 'ぐ'), ('そ', 'す'), ('と', 'つ'), ('の', 'ぬ'),
    ('ぼ', 'ぶ'), ('も', 'む'), ('ろ', 'る'), ('お', 'う'),
];

fn strip(s: &str, suf: &str) -> Option<String> {
    s.strip_suffix(suf).map(|p| p.to_string())
}

/// One step: (candidate, rule, pos_hint)
pub fn transforms(s: &str) -> Vec<(String, &'static str, Option<&'static str>)> {
    let mut out: Vec<(String, &'static str, Option<&'static str>)> = Vec::new();
    let mut add = |cand: Option<String>, rule: &'static str, pos: Option<&'static str>| {
        if let Some(c) = cand {
            if !c.is_empty() && c != s {
                out.push((c, rule, pos));
            }
        }
    };
    for (suf, rep, rule) in [
        ("ちゃった", "てしまった", "contraction"), ("ちゃう", "てしまう", "contraction"),
        ("てる", "ている", "contraction"), ("てた", "ていた", "contraction"),
        ("なきゃ", "ない", "contraction"), ("なくちゃ", "ない", "contraction"),
        ("ずに", "ず", "zu-ni"), ("てくれた", "て", "aux-kureru"),
        ("てくれる", "て", "aux-kureru"), ("てあげた", "て", "aux-ageru"),
        ("てもらった", "て", "aux-morau"), ("てしまった", "て", "aux-shimau"),
        ("てしまう", "て", "aux-shimau"), ("ている", "て", "aux-iru"),
        ("ていた", "て", "aux-iru"), ("ておく", "て", "aux-oku"),
        ("てくる", "て", "aux-kuru"), ("ていく", "て", "aux-iku"),
    ] {
        add(strip(s, suf).map(|p| p + rep), rule, None);
    }
    for suf in ["してる", "している", "していた", "して", "した", "しない",
                "しなかった", "します", "しました", "できる", "できた", "しよう"] {
        add(strip(s, suf).map(|p| p + "する"), "suru", Some("suru"));
    }
    for suf in ["きて", "きた", "こない", "きます", "きました"] {
        add(strip(s, suf).map(|p| p + "くる"), "kuru", Some("Kuru"));
    }
    for suf in ["させられた", "させられる", "させた", "させる", "られた",
                "られる", "れた", "れる", "なかった", "ない", "ました",
                "ます", "たかった", "たい", "れば", "よう", "た", "て",
                "ず", "ろ", "なさい"] {
        if let Some(p) = strip(s, suf) {
            if !p.is_empty() {
                add(Some(p + "る"), "ichidan", Some("Ichidan"));
            }
        }
    }
    for (suf, ends) in [("いて", "く"), ("いた", "く"), ("いで", "ぐ"),
                        ("いだ", "ぐ"), ("して", "す"), ("した", "す"),
                        ("んで", "むぶぬ"), ("んだ", "むぶぬ"),
                        ("って", "うつる"), ("った", "うつる")] {
        if let Some(p) = strip(s, suf) {
            if !p.is_empty() {
                for e in ends.chars() {
                    add(Some(format!("{p}{e}")), "godan-euphonic", Some("Godan"));
                }
            }
        }
    }
    for suf in ["せられた", "せられる", "された", "される", "なかった",
                "ない", "れた", "れる", "せた", "せる", "ず"] {
        if let Some(stem) = strip(s, suf) {
            add(map_last(&stem, A2U), "godan-a", Some("Godan"));
        }
    }
    for suf in ["ました", "ます", "たかった", "たい", "ながら", "にくい", "やすい"] {
        if let Some(stem) = strip(s, suf) {
            add(map_last(&stem, I2U), "godan-i", Some("Godan"));
        }
    }
    let chars: Vec<char> = s.chars().collect();
    if chars.len() >= 2 {
        let (last, prev) = (chars[chars.len() - 1], chars[chars.len() - 2]);
        let stem: String = chars[..chars.len() - 2].iter().collect();
        let table = match last {
            'る' | 'ば' => Some(E2U),
            'う' => Some(O2U),
            _ => None,
        };
        if let Some(t) = table {
            if let Some((_, u)) = t.iter().find(|(a, _)| *a == prev) {
                add(Some(format!("{stem}{u}")), "godan-e/o", Some("Godan"));
            }
        }
    }
    for suf in ["くなかった", "かった", "くない", "くて", "ければ"] {
        if let Some(p) = strip(s, suf) {
            if !p.is_empty() {
                add(Some(p + "い"), "i-adj", Some("keiyoushi"));
            }
        }
    }
    out
}

/// BFS up to depth 3. `exists(form, pos_hint)` validates against dictionary.
/// Returns (dict_form, chain) including exact match first if present.
pub fn deinflect<F: Fn(&str, Option<&str>) -> bool>(
    surface: &str,
    exists: F,
) -> Vec<(String, Vec<&'static str>)> {
    let mut seen: HashSet<String> = HashSet::from([surface.to_string()]);
    let mut found = Vec::new();
    if exists(surface, None) {
        found.push((surface.to_string(), vec!["exact"]));
    }
    let mut frontier: Vec<(String, Vec<&'static str>)> =
        vec![(surface.to_string(), Vec::new())];
    for _ in 0..3 {
        let mut next = Vec::new();
        for (form, chain) in &frontier {
            for (cand, rule, pos) in transforms(form) {
                if !seen.insert(cand.clone()) {
                    continue;
                }
                let mut c = chain.clone();
                c.push(rule);
                if exists(&cand, pos) {
                    found.push((cand.clone(), c.clone()));
                }
                next.push((cand, c));
            }
        }
        frontier = next;
    }
    found
}
