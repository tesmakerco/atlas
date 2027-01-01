//! Your own labels, icons and words for things on the map, kept beside the real names and never in place of them.
//! One small file: {id: {label, icon, what, topic}}. An id is a thing (plex), a folder in it (my-app:src/) or a file (my-app:src/main.py).
use atlas_look::{rx, util::*};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub fn read(f: &Path) -> Obj { std::fs::read(f).ok().and_then(|b| serde_json::from_slice::<Obj>(&b).ok()).unwrap_or_default().into_iter().filter(|x| x.1.is_object()).collect() }
/// Is it on the map?
pub fn there(nodes: &Obj, i: &str) -> bool { let (i, f) = i.split_once(':').unwrap_or((i, "")); nodes.get(i).is_some_and(|n| i != "home" && (f.is_empty() || n.l("files").iter().any(|x| { let x = st(at(x, 0)); x == f || f.ends_with('/') && x.starts_with(f) }))) }
/// Only the fields that are given change. An empty one goes back to how it was. Gives back what was wrong, or nothing.
pub fn put(f: &Path, i: &str, new: &Obj) -> String {
    let new: Vec<(&str, String, usize)> = [("label", 60), ("icon", 80), ("what", 300), ("topic", 20)].into_iter().filter(|(k, _)| !new.v(k).is_null()).map(|(k, n)| { let v = new.v(k); (k, squeeze(&if truthy(v) { said(v) } else { String::new() }).chars().filter(|c| printable(*c)).collect(), n) }).collect();
    if new.is_empty() { return "Give a label, an icon, a color or a few words.".into(); } if new.iter().any(|(_, v, n)| size(v) > *n) { return "That is too long. A label can have 60 letters, and the words 300.".into(); }
    if new.iter().any(|(k, v, _)| *k == "icon" && !v.is_empty() && !rx!(r"\A(logo:)?[\w.:-]+\z").is(v)) { return "That is not an icon I have.".into(); }
    let mut d = read(f); let mut x = d.shift_remove(i).map(obj).unwrap_or_default(); for (k, v, _) in new { if v.is_empty() { x.shift_remove(k); } else { x.insert(k.into(), json!(v)); } } x.retain(|_, v| truthy(v));
    if !x.is_empty() { d.insert(i.into(), Value::Object(x)); } if d.len() > 5000 { return "There are too many labels already.".into(); }
    match save(f, &serde_json::to_string_pretty(&d).unwrap()) { Ok(()) => String::new(), Err(e) => format!("It could not be saved: {e}.") }
}
/// Writes a file in one go, so that it is never half there. Only this login can read it.
pub fn save(f: &Path, t: &str) -> std::io::Result<()> { let mut n = f.as_os_str().to_owned(); n.push(format!(".new{}", std::process::id())); let n = Path::new(&n); std::fs::write(n, t)?; std::fs::set_permissions(n, std::fs::Permissions::from_mode(0o600))?; std::fs::rename(n, f) }
