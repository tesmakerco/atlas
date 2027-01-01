//! Opens one code file. Values that look like a password or key are covered before the text leaves the machine it is on.
use crate::probe::SECRET;
use crate::rx;
use crate::util::*;
use serde_json::{Value, json};

pub fn read(folder: &str, f: &str) -> Value {
    let root = real(&expand(folder)); let want = join(&root, f); let p = real(&want); let why = |t: &str| json!({"why": t});
    if p != norm(&want) { return why("That is a link to another file, so I did not open it."); }
    if !p.starts_with(&format!("{root}/")) || SECRET.is(&p) || !is_file(&p) { return why("That file is not there any more, or I may not open it."); }
    if std::fs::metadata(&p).map_or(0, |m| m.len()) > 600_000 { return why("That file is too big to show here."); }
    let Some(mut s) = std::fs::read(&p).ok().and_then(|b| String::from_utf8(b).ok()).map(unix_lines) else { return why("I could not read that file.") };
    if rx!(r"-----BEGIN [A-Z ]*PRIVATE KEY-----\s+[A-Za-z0-9+/=]{20}").is(&s) { return why("That file holds a private key, so I did not open it."); }
    let mut n = 0; let dots = "\u{2022}".repeat(8);
    for r in [rx!(r#"(?i)((?:pass(?:word|wd|phrase)?|secret|token|api[_-]?key|access[_-]?key|private[_-]?key|auth(?:orization)?|bearer|credential|pin(?:code)?)[\w-]*["']?\s*(?::(?!:)|=(?!=)|\s)\s*(?:str\s*=\s*)?[brf]?["'])([^"'\s]{6,})(["'])"#),
              rx!(r#"(\w+://[^\s:/@"']{1,80}:)([^\s@/"']{3,})(@)"#),
              rx!(r#"(?im)^(\s*(?:export\s+|-\s*)?[\w.-]*(?:password|passwd|secret|token|api_?key)[\w.-]*\s*[:=]\s*)([^\s"'$({\[][^\s"'(){}\[\],;]{7,})\s*$"#)] { let (t, k) = r.subn(&s, |m| format!("{}{dots}{}", m.g(1), m.g(3))); s = t; n += k; }
    let (s, k) = rx!(r"\b(?:sk-[\w-]{16,}|gh[pousr]_\w{20,}|github_(?:pat)_\w{20,}|xox[a-z]-[\w-]{10,}|AKIA[0-9A-Z]{16}|AIza[\w-]{30,}|eyJ[\w-]{15,}\.[\w-]{10,}\.[\w-]+|tskey-[\w-]{10,}|hf_\w{20,})").subn(&s, |_| dots.clone()); json!({"text": s, "hid": n + k})
}
