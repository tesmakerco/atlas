//! Finds logos for well-known programs and online services by itself, and keeps them fresh.
//! The list of names comes here and is searched on this machine. Only then is a logo asked for, by its public name: never the name of a project, a machine, an account or a person. Only the site that was asked may answer: a redirect or an icon elsewhere is refused.
use crate::net;
use atlas_look::{icon, rx, util::*, web::{self, Url}};
use chrono::{DateTime, Local};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const FROM: &str = "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons@main/"; // a public collection made for home servers, Apache 2.0
const CDN: &str = "cdn.jsdelivr.net";
const MOST: usize = 110_000;
pub fn key(t: &str) -> String { t.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect() }
fn end(t: &str) -> String { rx!(r"(?:[-_](?:server|ce|ee|docker|client|gateway|daemon|web|app|api|bin|dedicated))+$").sub(t, |_| String::new()) }
pub type Names = HashMap<String, String>;

/// Is this address on that site?
pub fn on(u: &Url, site: &str) -> bool { u.scheme == "https" && matches!(u.port, None | Some(443)) && u.user.as_ref().is_none_or(|x| x.is_empty()) && (u.host == site || u.host.ends_with(&format!(".{site}"))) }
pub type Fetch<'a> = &'a (dyn Fn(&Url, usize, &str) -> Option<(Vec<u8>, Url)> + Sync);
/// One thing from one site. Nothing when it did not work.
pub fn fetch(u: &Url, most: usize, site: &str) -> Option<(Vec<u8>, Url)> {
    let mut u = u.clone();
    for _ in 0..6 { if !on(&u, site) { return None; } let a = net::get(&u, &[("User-Agent", "Mozilla/5.0 (compatible; atlas)"), ("Accept", "*/*")], most, 8.0).ok()?; match a.status { 200 => return Some((if a.body.len() <= most { a.body } else { vec![] }, u)), 301 | 302 | 303 | 307 | 308 => u = u.join(a.head("Location")?)?, _ => return None } }
    None
}
/// The ways a name in the collection can be written.
pub fn names(c: &Value) -> Names {
    let (mut a, mut also): (Names, HashMap<String, HashSet<&str>>) = Default::default(); for (n, x) in c.as_object().into_iter().flatten() { a.entry(key(n)).or_insert(n.clone()); for w in at(x, 1).as_array().into_iter().flatten() { also.entry(key(st(w))).or_default().insert(n); } }
    for (w, n) in also { if n.len() == 1 && w.len() > 3 { a.entry(w).or_insert(n.into_iter().next().unwrap().into()); } } a
}
/// Where its logo could be: ("list", name) or ("site", domain).
pub fn want(n: &Value, all: &Obj, known: &Value, a: &Names) -> Option<(&'static str, String)> {
    let find = |w: &str| if w.is_empty() { None } else { let w = key(w); known.v("logos").get(&w).and_then(|x| x.as_str()).map(String::from).or_else(|| a.get(&w).cloned()) };
    if n.s("kind") == "cloud" { return find(n.s("name")).map(|k| ("list", k)).or_else(|| known.o("cloud").find(|(_, x)| st(at(x, 0)) == n.s("name")).map(|(d, _)| ("site", d.clone()))); }
    if n.s("kind") != "service" { return None; }
    let img = n.s("image"); let theirs = img.contains('/') && !["sha256:", "localhost", "$", "127."].iter().any(|x| img.starts_with(x)); let b = if theirs { base(&rx!(r"@.*$|:[^/]*$").sub(img, |_| String::new())).to_lowercase() } else { String::new() };
    let own = b.is_empty() && matches!(all.get(n.s("in")).map_or("", |x| x.s("kind")), "project" | "app"); let mut l = vec![]; if !b.is_empty() { l.extend([b.clone(), end(&b)]); } if !own && (img.is_empty() || !b.is_empty()) { let t = n.s("name").to_lowercase(); l.extend([t.clone(), end(&t)]); }
    if let Some(k) = l.iter().find_map(|w| find(w)) { return Some(("list", k)); }
    let o = if b.is_empty() { String::new() } else { img.rsplit('/').nth(1).unwrap_or("").to_lowercase() }; // nothing for the program itself, so whoever made it
    if o.is_empty() || ["linuxserver", "hotio", "home-assistant", "home-assistant-libs", "library"].contains(&o.as_str()) { None } else { a.get(&key(&o)).map(|k| ("list", k.clone())) }
}
/// The logo kept for one thing, or nothing.
pub fn own(n: &Value, all: &Obj, known: &Value, kept: &Value, a: &Names) -> Option<(String, String)> { let (h, w) = want(n, all, known, a)?; let k = format!("{h}:{w}"); let p = kept.v("got").v(&k).s("pic"); (!p.is_empty()).then(|| (k.clone(), p.into())) }
/// Nothing: it did not answer, so try again next time. Some(None): it has no logo.
pub fn get(how: &str, what: &str, forms: &[String], fetch: Fetch) -> Option<Option<String>> {
    if how == "list" { for f in ["svg", "webp", "png"] { if forms.iter().any(|x| x == f) { let (b, _) = fetch(&Url::read(&format!("{FROM}{f}/{}.{f}", web::quote(what)))?, MOST, CDN)?; if let Some(p) = icon::picture(&b, MOST) { return Some(Some(p)); } } } return Some(None); }
    let (b, came) = fetch(&Url::read(&format!("https://{what}/"))?, 2_000_000, what)?; // what its own front page gives the browser for its tab
    for u in icon::links(&String::from_utf8_lossy(&b), &came).into_iter().take(3).map(|x| x.2).chain(came.join("/favicon.ico")) { if on(&u, what) && let Some((b, _)) = fetch(&u, MOST, what) && let Some(p) = icon::picture(&b, MOST) { return Some(Some(p)); } } Some(None)
}
/// k is what is kept from before. Gives back what to keep, and what happened.
pub fn renew(all: &Obj, known: &Value, k: &Value, fetch: Fetch) -> (Value, Vec<String>) {
    let now = Local::now(); let stamp = now.format("%Y-%m-%dT%H:%M%:z").to_string(); let old = |t: &str, days: i64| DateTime::parse_from_str(t, "%Y-%m-%dT%H:%M%:z").or_else(|_| DateTime::parse_from_rfc3339(t)).map_or(true, |t| now.signed_duration_since(t).num_seconds() > days * 86400);
    let (mut list, mut when, got, mut said) = (k.get("list").cloned().unwrap_or(json!({})), k.s("at").to_string(), k.v("got").clone(), vec![]);
    if old(&when, 7) {
        let l = each(&["metadata.json", "tree.json"], 2, |p| fetch(&Url::read(&format!("{FROM}{p}"))?, 8_000_000, CDN).and_then(|x| serde_json::from_slice::<Value>(&x.0).ok()));
        if let [Some(m), Some(t)] = &l[..] && m.is_object() && ["svg", "webp", "png"].iter().all(|f| t.v(f).is_array()) {
            let has: Vec<(&str, HashSet<String>)> = ["svg", "webp", "png"].map(|f| (f, t.strs(f).iter().map(|x| x.rsplit_once('.').map_or(x.clone(), |x| x.0.into())).collect())).into();
            let l: Obj = m.as_object().unwrap().iter().filter(|(n, _)| rx!(r"\A[\w.+-]+\z").is(n)).map(|(n, x)| (n.clone(), json!([has.iter().filter(|f| f.1.contains(n)).map(|f| f.0).collect::<Vec<_>>(), x.strs("aliases"), said_(x.v("update").v("timestamp"))]))).collect(); if l.len() > 100 { list = Value::Object(l); when = stamp.clone(); }
        } else { said.push("The logo collection did not answer. The logos from before are kept.".to_string()); }
    }
    let a = names(&list); let jobs: IndexMap<String, (&str, String)> = all.values().filter_map(|n| want(n, all, known, &a)).map(|(h, w)| (format!("{h}:{w}"), (h, w))).collect(); let jobs: Vec<_> = jobs.into_iter().collect(); let none = json!([[], [], ""]);
    let r = each(&jobs, 8, |(k, (how, what))| {
        let x = got.v(k); let l = if *how == "list" { list.get(what).unwrap_or(&none) } else { &none }; let forms: Vec<String> = at(l, 0).as_array().into_iter().flatten().map(said_).collect();
        if truthy(x) && !(*how == "list" && !forms.is_empty() && x.v("stamp") != at(l, 2)) && !old(x.s("at"), if x.b("pic") { 30 } else { 7 }) { return (x.clone(), false); }
        let Some(p) = get(how, what, &forms, fetch) else { return (x.clone(), false) }; let new = p.as_deref().is_some_and(|p| p != x.s("pic")); (json!({"pic": p.map_or(x.v("pic").clone(), |p| json!(p)), "at": stamp, "stamp": at(l, 2)}), new)
    });
    let new = r.iter().filter(|x| x.1).count(); let got: Obj = jobs.iter().zip(r).filter(|(_, x)| truthy(&x.0)).map(|((k, _), x)| (k.clone(), x.0)).collect(); said.push(format!("logos: {} found online{}", got.values().filter(|x| x.b("pic")).count(), if new > 0 { format!(", {new} new or changed") } else { String::new() })); (json!({"list": list, "at": when, "got": got}), said)
}
fn said_(v: &Value) -> String { said(v) }
