//! Translations. The program's texts are written in English in the code and looked up
//! with `tr("…")` (or `trf!("… {} …", x)` for texts with values in them); a language
//! is a JSON file that maps each English text to its translation.
//!
//! Czech and German are built in (`crates/s3d-app/lang/*.json`). More languages, or
//! corrections to the built-in ones, are plain files anyone can edit outside the
//! program, in either of:
//!   - `lang/` next to the program (portable installs)
//!   - `lang/` in the settings folder (Windows: %APPDATA%\QuickEdit3D\data\lang,
//!     Linux: ~/.local/share/quickedit3d/lang)
//!
//! A file there with the same `code` as a built-in language replaces its texts one by
//! one; a missing or empty text falls back to English. Settings ▸ Language ▸ "Create a
//! file to translate" writes the current language with every text, ready to edit.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

/// Every text the program shows, in English (keys of the language files), with a note
/// for translators where the text alone is ambiguous. Kept in sync with the code by a
/// test (`lang_files_cover_all_texts`).
pub const EN_JSON: &str = include_str!("../lang/en.json");
const BUILT_IN: [(&str, &str); 2] = [("cs", include_str!("../lang/cs.json")), ("de", include_str!("../lang/de.json"))];

/// A language file.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LangFile {
    /// Short code: "cs", "de", "pt-BR"…
    pub code: String,
    /// The language's own name ("Čeština"), shown in the list.
    pub name: String,
    /// Who made it (optional).
    pub authors: String,
    /// English text → translation.
    pub texts: std::collections::BTreeMap<String, String>,
}

/// A language that can be picked.
#[derive(Debug, Clone)]
pub struct Language {
    pub code: String,
    pub name: String,
    /// Where it comes from: built in and/or the files that change it.
    pub files: Vec<PathBuf>,
    pub built_in: bool,
}

struct State {
    code: String,
    map: HashMap<String, &'static str>,
}

fn state() -> &'static RwLock<State> {
    static S: OnceLock<RwLock<State>> = OnceLock::new();
    S.get_or_init(|| RwLock::new(State { code: "en".into(), map: HashMap::new() }))
}

/// The translation of an English text in the current language (the text itself if
/// there's none). A text that means different things in different places carries its
/// context before a `|`: `tr("lid|Snap")` is translated as its own text and shows as
/// "Snap" in English.
pub fn tr(s: &str) -> &str {
    let st = state().read().unwrap_or_else(|e| e.into_inner());
    match st.map.get(s) {
        Some(&t) => t,
        None => s.split_once('|').map_or(s, |(_, text)| text),
    }
}

/// Marks a text for translation where it's defined (a table of names, say) without
/// translating it there; `tr()` it where it's shown.
pub const fn n_(s: &'static str) -> &'static str {
    s
}

/// Fill a translated template: `{}` takes the values in order, `{1}`, `{2}`… a given
/// one (so a translation can put them in another order).
pub fn fill(template: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut next = 0;
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i].replace("}}", "}"));
        let after = &rest[i + 1..];
        if let Some(stripped) = after.strip_prefix('{') {
            out.push('{');
            rest = stripped;
            continue;
        }
        match after.find('}') {
            Some(j) if after[..j].chars().all(|c| c.is_ascii_digit()) => {
                let idx = if j == 0 {
                    next += 1;
                    next - 1
                } else {
                    after[..j].parse::<usize>().unwrap_or(1).saturating_sub(1)
                };
                if let Some(a) = args.get(idx) {
                    out.push_str(a);
                }
                rest = &after[j + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(&rest.replace("}}", "}"));
    out
}

/// `trf!("Saved {}", path.display())`: translate the template, then fill in the values
/// (anything `Display`). Format numbers before passing them (`format!("{x:.1}")`).
macro_rules! trf {
    ($t:literal $(, $a:expr)* $(,)?) => {{
        #[allow(clippy::cloned_ref_to_slice_refs)]
        let args: &[String] = &[$(($a).to_string()),*];
        $crate::i18n::fill($crate::i18n::tr($t), args)
    }};
}

/// Folders searched for language files, most specific last (later files win).
pub fn folders() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("lang"))) {
        v.push(d);
    }
    if let Some(d) = user_folder() {
        v.push(d);
    }
    v
}

/// The language folder in the settings folder (created when something is written).
pub fn user_folder() -> Option<PathBuf> {
    eframe::storage_dir("QuickEdit3D").map(|d| d.join("lang"))
}

fn parse(text: &str) -> Result<LangFile, String> {
    serde_json::from_str::<LangFile>(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())
}

fn read_folder(dir: &Path) -> Vec<(PathBuf, LangFile)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<(PathBuf, LangFile)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
        .filter_map(|p| match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| parse(&t)) {
            Ok(f) if !f.code.trim().is_empty() => Some((p, f)),
            Ok(_) => {
                log::warn!("{}: no \"code\", skipped", p.display());
                None
            }
            Err(e) => {
                log::warn!("{}: {e}", p.display());
                None
            }
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

fn norm(code: &str) -> String {
    code.trim().replace('_', "-").to_ascii_lowercase()
}

/// English, the built-in languages and those found in the language folders.
pub fn available() -> Vec<Language> {
    let mut v = vec![Language { code: "en".into(), name: "English".into(), files: Vec::new(), built_in: true }];
    for (code, text) in BUILT_IN {
        let name = parse(text).map(|f| f.name).unwrap_or_else(|_| code.into());
        v.push(Language { code: code.into(), name, files: Vec::new(), built_in: true });
    }
    for dir in folders() {
        for (path, f) in read_folder(&dir) {
            let code = norm(&f.code);
            match v.iter_mut().find(|l| norm(&l.code) == code) {
                Some(l) => {
                    if !f.name.trim().is_empty() && !l.built_in {
                        l.name = f.name.clone();
                    }
                    l.files.push(path);
                }
                None => {
                    let name = if f.name.trim().is_empty() { f.code.clone() } else { f.name.clone() };
                    v.push(Language { code: f.code.trim().into(), name, files: vec![path], built_in: false });
                }
            }
        }
    }
    v
}

/// The texts of a language: built in, then each file in the folders over it.
fn texts_of(code: &str) -> std::collections::BTreeMap<String, String> {
    let code = norm(code);
    let mut texts = std::collections::BTreeMap::new();
    for (c, text) in BUILT_IN {
        if c == code {
            if let Ok(f) = parse(text) {
                texts.extend(f.texts);
            }
        }
    }
    for dir in folders() {
        for (_, f) in read_folder(&dir) {
            if norm(&f.code) == code {
                texts.extend(f.texts.into_iter().filter(|(_, t)| !t.trim().is_empty()));
            }
        }
    }
    texts.retain(|k, t| !t.is_empty() && !k.is_empty());
    texts
}

/// The system's language code ("cs", "de"…), if it has one we know.
pub fn system_language() -> Option<String> {
    let loc = sys_locale::get_locale()?;
    let loc = norm(&loc);
    let langs = available();
    // exact ("pt-br"), then just the language ("pt")
    langs
        .iter()
        .find(|l| norm(&l.code) == loc)
        .or_else(|| {
            let base = loc.split('-').next().unwrap_or("");
            langs.iter().find(|l| norm(&l.code) == base)
        })
        .map(|l| l.code.clone())
}

/// Switch to a language ("" = the system's, falling back to English). Returns the code
/// in use.
pub fn set_language(code: &str) -> String {
    let code = if code.trim().is_empty() { system_language().unwrap_or_else(|| "en".into()) } else { code.trim().to_string() };
    let map: HashMap<String, &'static str> = if norm(&code) == "en" {
        HashMap::new()
    } else {
        // leaked once per switch: a few hundred kB, and texts handed out stay valid
        texts_of(&code).into_iter().map(|(k, t)| (k, &*Box::leak(t.into_boxed_str()))).collect()
    };
    let mut st = state().write().unwrap_or_else(|e| e.into_inner());
    st.code = code.clone();
    st.map = map;
    code
}

/// The code of the language in use.
pub fn current() -> String {
    state().read().unwrap_or_else(|e| e.into_inner()).code.clone()
}

/// How many of the program's texts a language translates.
pub fn coverage(code: &str) -> (usize, usize) {
    let all = parse(EN_JSON).map(|f| f.texts).unwrap_or_default();
    if norm(code) == "en" {
        return (all.len(), all.len());
    }
    let t = texts_of(code);
    (all.keys().filter(|k| t.contains_key(*k)).count(), all.len())
}

/// Write a file with every text of the program and its translation in `code` (empty
/// where there's none yet) to the user language folder, for editing. Returns its path.
pub fn write_template(code: &str) -> Result<PathBuf, String> {
    let all = parse(EN_JSON).map_err(|e| e.to_string())?;
    let t = if norm(code) == "en" { Default::default() } else { texts_of(code) };
    let lang = available().into_iter().find(|l| norm(&l.code) == norm(code));
    let f = LangFile {
        code: if norm(code) == "en" { "xx".into() } else { code.into() },
        name: match &lang {
            Some(l) if norm(code) != "en" => l.name.clone(),
            _ => "New language".into(),
        },
        authors: String::new(),
        texts: all.texts.keys().map(|k| (k.clone(), t.get(k).cloned().unwrap_or_default())).collect(),
    };
    let dir = user_folder().ok_or("no settings folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", f.code));
    let json = serde_json::to_string_pretty(&f).map_err(|e| e.to_string())?;
    s3d_core::io::write_atomic(&path, json.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn context_is_not_shown() {
        assert_eq!(tr("lid|Snap"), "Snap");
        assert_eq!(tr("Snap"), "Snap");
    }

    #[test]
    fn fill_places_values() {
        assert_eq!(fill("Saved {} in {}s", &["a".into(), "2".into()]), "Saved a in 2s");
        assert_eq!(fill("{2} then {1}", &["a".into(), "b".into()]), "b then a");
        assert_eq!(fill("{{literal}} {}", &["x".into()]), "{literal} x");
        assert_eq!(fill("odd { and }", &[]), "odd { and }");
        assert_eq!(fill("missing {}", &[]), "missing ");
    }

    /// Unescape a Rust string literal body (what's between the quotes).
    fn unescape(s: &str) -> String {
        let mut out = String::new();
        let mut it = s.chars().peekable();
        while let Some(c) = it.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('0') => out.push('\0'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('u') => {
                    let mut hex = String::new();
                    it.next(); // {
                    for c in it.by_ref() {
                        if c == '}' {
                            break;
                        }
                        hex.push(c);
                    }
                    if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                Some('\n') | Some('\r') => {
                    // line continuation: skip the next line's leading whitespace
                    while it.peek().is_some_and(|c| c.is_whitespace()) {
                        it.next();
                    }
                }
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            }
        }
        out
    }

    /// The texts marked in the code: `tr("…")`, `n_("…")`, `trf!("…"`.
    pub(super) fn marked_texts() -> BTreeSet<String> {
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut set = BTreeSet::new();
        let mut files = vec![PathBuf::from(src)];
        while let Some(p) = files.pop() {
            if p.is_dir() {
                files.extend(std::fs::read_dir(&p).unwrap().flatten().map(|e| e.path()));
                continue;
            }
            if p.extension().is_none_or(|e| e != "rs") || p.file_name().is_some_and(|n| n == "i18n.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            for marker in ["tr(\"", "n_(\"", "trf!(\""] {
                let mut rest = text.as_str();
                while let Some(i) = rest.find(marker) {
                    // a whole word: not `xtr("` or `.attr("`
                    let before = rest[..i].chars().next_back();
                    let start = i + marker.len();
                    rest = &rest[start..];
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let mut end = 0;
                    let b = rest.as_bytes();
                    while end < b.len() && b[end] != b'"' {
                        end += if b[end] == b'\\' { 2 } else { 1 };
                    }
                    set.insert(unescape(&rest[..end]));
                    rest = &rest[end.min(rest.len())..];
                }
            }
        }
        set
    }

    /// `en.json` lists exactly the texts the code marks, and every built-in language
    /// translates all of them, keeping each `{}` placeholder. Run with
    /// `S3D_UPDATE_LANG=1` to rewrite `en.json` (and add empty entries to the others)
    /// after changing texts in the code.
    #[test]
    fn lang_files_cover_all_texts() {
        let marked = marked_texts();
        let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/lang"));
        if std::env::var_os("S3D_UPDATE_LANG").is_some() {
            let mut en = parse(EN_JSON).unwrap_or_default();
            en.code = "en".into();
            en.name = "English".into();
            en.texts = marked.iter().map(|k| (k.clone(), k.split_once('|').map_or(k.as_str(), |(_, t)| t).to_string())).collect();
            std::fs::write(dir.join("en.json"), serde_json::to_string_pretty(&en).unwrap() + "\n").unwrap();
            for (code, text) in BUILT_IN {
                let mut f = parse(text).unwrap();
                f.texts.retain(|k, _| marked.contains(k));
                for k in &marked {
                    f.texts.entry(k.clone()).or_default();
                }
                std::fs::write(dir.join(format!("{code}.json")), serde_json::to_string_pretty(&f).unwrap() + "\n").unwrap();
            }
            return;
        }
        let en = parse(EN_JSON).expect("en.json");
        let keys: BTreeSet<String> = en.texts.keys().cloned().collect();
        let missing: Vec<_> = marked.difference(&keys).collect();
        let stale: Vec<_> = keys.difference(&marked).collect();
        assert!(missing.is_empty() && stale.is_empty(), "en.json out of date (run with S3D_UPDATE_LANG=1)\nmissing: {missing:#?}\nstale: {stale:#?}");
        let holes = |s: &str| {
            let mut v: Vec<String> = Vec::new();
            let mut n = 0;
            let mut rest = s;
            while let Some(i) = rest.find('{') {
                let after = &rest[i + 1..];
                if let Some(a) = after.strip_prefix('{') {
                    rest = a;
                    continue;
                }
                match after.find('}') {
                    Some(j) if after[..j].chars().all(|c| c.is_ascii_digit()) => {
                        n += 1;
                        v.push(if j == 0 { n.to_string() } else { after[..j].to_string() });
                        rest = &after[j + 1..];
                    }
                    _ => rest = after,
                }
            }
            v.sort();
            v
        };
        for (code, text) in BUILT_IN {
            let f = parse(text).unwrap_or_else(|e| panic!("{code}.json: {e}"));
            let untranslated: Vec<_> = keys.iter().filter(|k| f.texts.get(*k).is_none_or(|t| t.trim().is_empty())).collect();
            assert!(untranslated.is_empty(), "{code}.json: {} texts not translated: {untranslated:#?}", untranslated.len());
            for (k, t) in &f.texts {
                assert_eq!(holes(k), holes(t), "{code}.json: placeholders differ in {k:?} → {t:?}");
            }
        }
    }
}
