//! Opens one code file that is already on the map, to show it in a box. Only files the look itself listed, never a closed folder, a secret or a file with a private-looking name.
use crate::core::reach;
use atlas_look::util::*;
use serde_json::{Value, json};

fn place(n: &Value) -> (String, String) { if n.b("code") { (st(at(n.v("code"), 0)).into(), st(at(n.v("code"), 1)).into()) } else { (n.s("machine").into(), n.s("path").into()) } }
/// The machine, folder and file of a file on the map, or nothing.
pub fn known(nodes: &Obj, i: &str) -> Option<(String, String, String)> { let (i, f) = i.split_once(':').unwrap_or((i, "")); let n = nodes.get(i)?; let (m, p) = place(n); (n.s("kind") != "closed" && n.b("path") && n.l("files").iter().any(|x| st(at(x, 0)) == f)).then(|| (m, p, f.into())) }
/// The reason a file is not one I can open, in plain words.
pub fn why(nodes: &Obj, i: &str) -> String {
    let (i, f) = i.split_once(':').unwrap_or((i, "")); let Some(n) = nodes.get(i) else { return format!("There is no {i} on the map, so there is no file in it either.") }; let name = n.s("name"); let fs: Vec<&str> = n.l("files").iter().map(|x| st(at(x, 0))).collect();
    if n.s("kind") == "closed" { return format!("{name} is closed on this map, so nothing in it is looked at."); } if fs.is_empty() { return format!("{name} has no code files on the map. It is a {}.", n.s("kind")); }
    if f.is_empty() || f.ends_with('/') || fs.iter().any(|x| x.starts_with(&format!("{f}/"))) { return format!("That is a folder, or no file at all. Look at {i}:{} to see what is in it, then read one file.", if f.is_empty() { String::new() } else { format!("{}/", f.trim_end_matches('/')) }); }
    let (m, p) = place(n); let near: Vec<&str> = fs.into_iter().filter(|x| base(x) == base(f)).take(5).collect();
    format!("That file is not on the map. The map holds program code and build files. Settings, data, documents, pictures, very large projects' extra files and anything with a private-looking name are left out, and so is a file that is not there. {}With access to {m}, look in {p}.", if near.is_empty() { String::new() } else { format!("Files with that name: {}. ", near.join(", ")) })
}
/// The text of it. ssh is the start of a command that reaches the other machine.
pub fn read(folder: &str, f: &str, ssh: Option<Vec<String>>) -> Value {
    let Some(ssh) = ssh else { return atlas_look::peek::read(folder, f) };
    reach(&ssh, &["read", folder, f], 20).ok().and_then(|t| clean(&t)).unwrap_or_else(|| json!({"why": "The machine it is on did not answer. It may be asleep."}))
}
/// Only these, whatever a machine sends.
pub fn clean(t: &str) -> Option<Value> { let d: Value = serde_json::from_str(t).ok()?; match d.get("text") { Some(t) => Some(json!({"text": said(t), "hid": match d.get("hid") { None => 0, Some(h) => h.as_i64()? }})), None => Some(json!({"why": cutoff(&said(d.get("why")?), 300)})) } }
