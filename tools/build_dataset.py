#!/usr/bin/env python3
"""Build ryudesk.db from raw sources. Deterministic; manifest records versions.
Raw dir (default /tmp/ryujisho-proof): JMdict_e_examp.gz, Unihan.zip, hv/hanviet.csv
Sources: JMdict/Tatoeba (EDRDG CC BY-SA 4.0 / CC BY 2.0 FR),
hanviet-pinyin-wordlist (MIT), Unihan (Unicode License v3).
"""
import ast, csv, gzip, hashlib, json, os, re, sqlite3, sys, zipfile
import xml.etree.ElementTree as ET

RAW = sys.argv[1] if len(sys.argv) > 1 else "/tmp/ryujisho-proof"
OUT = os.path.join(os.path.dirname(__file__), "..", "data")
KANJI = re.compile(r"[一-鿿々]")

# Word-level overrides seeded from Ryu's cards (proof failures). simple_vi only
# where known from his cards; null = pending enrichment, never guessed.
OVERRIDES = {
    "勉強": ("miễn cưỡng", "học"),
    "冷蔵室": ("lãnh tàng thất", None),
    "栄養": ("dinh dưỡng", None),
    "阿鼻叫喚": ("a tỳ khiếu hoán", "địa ngục trần gian"),
    "余裕": ("dư dụ", None),
}

viet, variants, hv = {}, {}, {}
with zipfile.ZipFile(f"{RAW}/Unihan.zip") as z:
    for line in z.read("Unihan_Readings.txt").decode().splitlines():
        p = line.split("\t")
        if len(p) == 3 and p[1] == "kVietnamese":
            viet[chr(int(p[0][2:], 16))] = p[2].split()
    for line in z.read("Unihan_Variants.txt").decode().splitlines():
        p = line.split("\t")
        if len(p) == 3 and p[1] in ("kTraditionalVariant", "kJapaneseOldVariant",
                                    "kSemanticVariant", "kSimplifiedVariant"):
            ch = chr(int(p[0][2:], 16))
            for tok in p[2].split():
                m = re.match(r"U\+([0-9A-F]+)", tok)
                if m:
                    variants.setdefault(ch, []).append(chr(int(m.group(1), 16)))
for row in csv.DictReader(open(f"{RAW}/hv/hanviet.csv", encoding="utf-8")):
    hv.setdefault(row["char"], [])
    for r in ast.literal_eval(row["hanviet"]):
        if r not in hv[row["char"]]:
            hv[row["char"]].append(r)

def candidates(ch):
    out = []
    for src in (hv, viet):
        for c in [ch] + variants.get(ch, []):
            for r in src.get(c, []):
                if r not in out:
                    out.append(r)
    return out

def hook_for(word):
    """(hook, kind) kind: full|partial|none|missing"""
    kanji = [c for c in word if KANJI.match(c)]
    if not kanji:
        return None, "none"
    parts = []
    for c in kanji:
        cand = candidates(c)
        if not cand:
            return None, "missing"
        parts.append(cand[0])
    kind = "full" if len(kanji) == len(word) else "partial"
    return " ".join(parts), kind

def best_example(examples):
    """Prefer 8-25 chars with English; else shortest <=30; else None."""
    if not examples:
        return None
    def score(e):
        jp, en, _ = e
        in_band = 8 <= len(jp) <= 25
        return (0 if in_band and en else 1 if len(jp) <= 30 else 2, len(jp))
    best = min(examples, key=score)
    return best if len(best[0]) <= 30 else None

os.makedirs(OUT, exist_ok=True)
db_path = os.path.join(OUT, "ryudesk.db")
if os.path.exists(db_path):
    os.remove(db_path)
db = sqlite3.connect(db_path)
db.executescript("""
CREATE TABLE entries(word TEXT, reading TEXT, pos TEXT, gloss TEXT,
  common INTEGER, hook TEXT, hook_kind TEXT,
  example_jp TEXT, example_en TEXT, example_src TEXT);
CREATE INDEX idx_word ON entries(word);
CREATE TABLE kanji_hook(kanji TEXT PRIMARY KEY, candidates TEXT);
CREATE TABLE overrides(word TEXT PRIMARY KEY, hook TEXT, simple_vi TEXT);
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);
""")

rows, seen_words = [], set()
with gzip.open(f"{RAW}/JMdict_e_examp.gz", "rb") as f:
    for _, el in ET.iterparse(f, events=("end",)):
        if el.tag != "entry":
            continue
        kebs = [k.findtext("keb") for k in el.findall("k_ele")]
        rebs = [r.findtext("reb") for r in el.findall("r_ele")]
        pri = [p.text for k in el.findall("k_ele") for p in k.findall("ke_pri")]
        pri += [p.text for r in el.findall("r_ele") for p in r.findall("re_pri")]
        common = 1 if any(p.startswith(("ichi", "news", "spec", "gai")) for p in pri) else 0
        pos, glosses, examples = [], [], []
        for sense in el.findall("sense"):
            pos += [p.text for p in sense.findall("pos")]
            glosses += [g.text for g in sense.findall("gloss") if g.text]
            for ex in sense.findall("example"):
                jp = en = None
                for s in ex.findall("ex_sent"):
                    lang = s.get("{http://www.w3.org/XML/1998/namespace}lang")
                    if lang == "jpn":
                        jp = s.text
                    elif lang == "eng":
                        en = s.text
                if jp:
                    examples.append((jp, en, ex.findtext("ex_srce")))
        ex = best_example(examples)
        for word in kebs or rebs:
            hook, kind = hook_for(word)
            if word in OVERRIDES:
                hook, kind = OVERRIDES[word][0], "override"
            rows.append((word, rebs[0] if rebs else None,
                         "; ".join(sorted(set(pos))), "; ".join(glosses[:4]),
                         common, hook, kind,
                         ex[0] if ex else None, ex[1] if ex else None,
                         ex[2] if ex else None))
            seen_words.add(word)
        el.clear()

db.executemany("INSERT INTO entries VALUES (?,?,?,?,?,?,?,?,?,?)", rows)
all_kanji = {c for w in seen_words for c in w if KANJI.match(c)}
db.executemany("INSERT INTO kanji_hook VALUES (?,?)",
               [(c, json.dumps(candidates(c), ensure_ascii=False))
                for c in sorted(all_kanji) if candidates(c)])
db.executemany("INSERT INTO overrides VALUES (?,?,?)",
               [(w, h, v) for w, (h, v) in OVERRIDES.items()])

def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()[:16]

manifest = {
    "built": "2026-12-31",
    "sources": {
        "JMdict_e_examp.gz": sha(f"{RAW}/JMdict_e_examp.gz"),
        "Unihan.zip": sha(f"{RAW}/Unihan.zip"),
        "hanviet.csv": sha(f"{RAW}/hv/hanviet.csv"),
    },
    "licenses": "JMdict CC BY-SA 4.0; Tatoeba CC BY 2.0 FR; hanviet MIT; Unihan Unicode License v3",
    "entries": len(rows),
    "common_entries": sum(1 for r in rows if r[4]),
    "with_hook": sum(1 for r in rows if r[5]),
    "with_example": sum(1 for r in rows if r[7]),
    "kanji_with_candidates": db.execute("SELECT COUNT(*) FROM kanji_hook").fetchone()[0],
}
db.executemany("INSERT INTO meta VALUES (?,?)",
               [(k, json.dumps(v, ensure_ascii=False)) for k, v in manifest.items()])
db.commit()
db.execute("VACUUM")
db.close()
manifest["db_bytes"] = os.path.getsize(db_path)
json.dump(manifest, open(os.path.join(OUT, "manifest.json"), "w"),
          ensure_ascii=False, indent=1)
print(json.dumps(manifest, ensure_ascii=False, indent=1))
