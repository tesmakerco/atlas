//! Small tools: search patterns, loosely shaped data, paths and time.
use serde_json::{Map, Value};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub type Obj = Map<String, Value>;

// ---- patterns
pub struct Rx(fancy_regex::Regex);
pub struct Caps<'t>(fancy_regex::Captures<'t, str>);
impl Rx {
    pub fn new(p: &str) -> Rx { Rx::made(p).unwrap_or_else(|| panic!("pattern: {p}")) }
    pub fn made(p: &str) -> Option<Rx> { fancy_regex::Regex::new(p).ok().map(Rx) }
    pub fn is(&self, t: &str) -> bool { self.0.is_match(t).unwrap_or(false) }
    pub fn get<'t>(&self, t: &'t str) -> Option<Caps<'t>> { self.0.captures(t).ok().flatten().map(Caps) }
    pub fn all<'t>(&self, t: &'t str) -> Vec<Caps<'t>> { self.0.captures_iter(t).map_while(|c| c.ok()).map(Caps).collect() }
    pub fn first<'t>(&self, t: &'t str) -> Option<&'t str> { self.0.find(t).ok().flatten().map(|m| m.as_str()) }
    pub fn sub(&self, t: &str, f: impl Fn(&Caps) -> String) -> String { self.subn(t, f).0 }
    pub fn subn(&self, t: &str, f: impl Fn(&Caps) -> String) -> (String, usize) {
        let (mut o, mut at, mut n) = (String::with_capacity(t.len()), 0, 0);
        for c in self.all(t) { let (a, b) = c.span(0).unwrap(); o.push_str(&t[at..a]); o.push_str(&f(&c)); at = b; n += 1; }
        o.push_str(&t[at..]); (o, n)
    }
    pub fn cut<'t>(&self, t: &'t str) -> Vec<&'t str> {
        let (mut o, mut at) = (vec![], 0);
        for c in self.all(t) { let (a, b) = c.span(0).unwrap(); if a == b { continue; } o.push(&t[at..a]); at = b; }
        o.push(&t[at..]); o
    }
}
impl<'t> Caps<'t> {
    pub fn g(&self, n: usize) -> &'t str { self.0.get(n).map_or("", |m| m.as_str()) }
    pub fn opt(&self, n: usize) -> Option<&'t str> { self.0.get(n).map(|m| m.as_str()) }
    pub fn span(&self, n: usize) -> Option<(usize, usize)> { self.0.get(n).map(|m| (m.start(), m.end())) }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { false }
    pub fn groups(&self) -> impl Iterator<Item = &'t str> + '_ { (1..self.len()).filter_map(|n| self.opt(n)).filter(|x| !x.is_empty()) }
}
#[macro_export]
macro_rules! rx { ($p:expr) => {{ static R: std::sync::LazyLock<$crate::util::Rx> = std::sync::LazyLock::new(|| $crate::util::Rx::new($p)); &*R }}; }
pub fn quote_rx(t: &str) -> String { let mut o = String::new(); for c in t.chars() { if !c.is_alphanumeric() && c != '_' && c.is_ascii() { o.push('\\'); } o.push(c); } o }

// ---- loosely shaped data, as it comes from a machine or a file
static NIL: Value = Value::Null;
pub trait J {
    fn v(&self, k: &str) -> &Value;
    fn s(&self, k: &str) -> &str { self.v(k).as_str().unwrap_or("") }
    fn i(&self, k: &str) -> i64 { self.v(k).as_i64().or_else(|| self.v(k).as_f64().map(|x| x as i64)).unwrap_or(0) }
    fn b(&self, k: &str) -> bool { truthy(self.v(k)) }
    fn l(&self, k: &str) -> &[Value] { self.v(k).as_array().map_or(&[], |x| x) }
    fn o(&self, k: &str) -> Kv<'_> { Kv(self.v(k).as_object().map(|m| m.iter())) }
    fn strs(&self, k: &str) -> Vec<String> { self.l(k).iter().filter_map(|x| x.as_str().map(String::from)).collect() }
}
pub struct Kv<'a>(Option<serde_json::map::Iter<'a>>);
impl<'a> Iterator for Kv<'a> { type Item = (&'a String, &'a Value); fn next(&mut self) -> Option<Self::Item> { self.0.as_mut()?.next() } }
impl J for Value { fn v(&self, k: &str) -> &Value { self.get(k).unwrap_or(&NIL) } }
impl J for Obj { fn v(&self, k: &str) -> &Value { self.get(k).unwrap_or(&NIL) } }
pub fn truthy(v: &Value) -> bool { match v { Value::Null => false, Value::Bool(b) => *b, Value::Number(n) => n.as_f64() != Some(0.0), Value::String(s) => !s.is_empty(), Value::Array(a) => !a.is_empty(), Value::Object(o) => !o.is_empty() } }
pub fn at(v: &Value, n: usize) -> &Value { v.get(n).unwrap_or(&NIL) }
pub fn st(v: &Value) -> &str { v.as_str().unwrap_or("") }
pub fn said(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null => String::new(), v => v.to_string() } }
pub fn obj(v: Value) -> Obj { match v { Value::Object(o) => o, _ => Obj::new() } }

/// The first of the biggest ones.
pub fn top<T, K: PartialOrd>(l: impl IntoIterator<Item = T>, k: impl Fn(&T) -> K) -> Option<T> {
    let mut best: Option<(T, K)> = None;
    for x in l { let y = k(&x); if best.as_ref().is_none_or(|b| y > b.1) { best = Some((x, y)); } }
    best.map(|b| b.0)
}
pub fn once<T: Clone + Eq + std::hash::Hash>(l: impl IntoIterator<Item = T>) -> Vec<T> { l.into_iter().collect::<indexmap::IndexSet<_>>().into_iter().collect() }

// ---- words
pub fn cutoff(t: &str, n: usize) -> &str { t.char_indices().nth(n).map_or(t, |(i, _)| &t[..i]) }
pub fn size(t: &str) -> usize { t.chars().count() }
pub fn squeeze(t: &str) -> String { t.split_whitespace().collect::<Vec<_>>().join(" ") }
pub fn printable(c: char) -> bool { !(c.is_control() || c != ' ' && c.is_whitespace() || matches!(c as u32, 0xAD | 0x600..=0x605 | 0x61C | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xE000..=0xF8FF | 0xFEFF | 0xFFF0..=0xFFFB | 0xE0000..=0x10FFFF)) }
pub fn upper1(t: &str) -> String { let mut c = t.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
pub fn sentences(t: &str) -> Vec<String> {
    let (mut o, mut now, mut last) = (vec![], String::new(), ' ');
    for c in t.chars() { if c.is_whitespace() && matches!(last, '.' | '!' | '?') { o.push(std::mem::take(&mut now)); } else { now.push(c); } last = c; }
    o.push(now); o
}
pub fn commas(n: i64) -> String { let d = n.abs().to_string(); let mut o = String::new(); for (i, c) in d.chars().enumerate() { if i > 0 && (d.len() - i) % 3 == 0 { o.push(','); } o.push(c); } if n < 0 { format!("-{o}") } else { o } }
pub fn unix_lines(t: String) -> String { if t.contains('\r') { t.replace("\r\n", "\n").replace('\r', "\n") } else { t } }

// ---- paths, as written
pub fn base(p: &str) -> &str { p.rsplit('/').next().unwrap_or("") }
pub fn dir(p: &str) -> &str { match p.rfind('/') { None => "", Some(i) => { let h = p[..i].trim_end_matches('/'); if h.is_empty() { &p[..i + 1] } else { h } } } }
pub fn ext(p: &str) -> &str { let b = base(p); let t = b.trim_start_matches('.'); match t.rfind('.') { Some(i) => &t[i..], None => "" } }
pub fn stem(p: &str) -> &str { let b = base(p); &b[..b.len() - ext(p).len()] }
pub fn join(a: &str, b: &str) -> String { if b.starts_with('/') || a.is_empty() { b.into() } else if a.ends_with('/') { format!("{a}{b}") } else { format!("{a}/{b}") } }
pub fn norm(p: &str) -> String {
    let abs = p.starts_with('/'); let mut o: Vec<&str> = vec![];
    for x in p.split('/') { match x { "" | "." => {} ".." => if o.last().is_some_and(|l| *l != "..") { o.pop(); } else if !abs { o.push(x); }, x => o.push(x) } }
    let s = o.join("/"); if abs { format!("/{s}") } else if s.is_empty() { ".".into() } else { s }
}
pub fn rel(p: &str, from: &str) -> String { let (p, f) = (norm(p), norm(from)); let (a, b): (Vec<_>, Vec<_>) = (p.split('/').collect(), f.split('/').collect()); let n = a.iter().zip(&b).take_while(|(x, y)| x == y).count(); let o: Vec<&str> = std::iter::repeat_n("..", b.len() - n).chain(a[n..].iter().copied()).collect(); if o.is_empty() { ".".into() } else { o.join("/") } }
pub fn home() -> String { std::env::var("HOME").ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "/".into()).trim_end_matches('/').to_string() }
pub fn expand(p: &str) -> String { if p == "~" || p.starts_with("~/") { home() + &p[1..] } else { p.into() } }
/// Where a path really is, also when the end of it is not there.
pub fn real(p: &str) -> String { real_(p, 0) }
fn real_(p: &str, deep: u8) -> String {
    if let Ok(r) = std::fs::canonicalize(p) { return r.to_string_lossy().into_owned(); }
    if deep < 20 && let Ok(t) = std::fs::read_link(p) { return real_(&join(&real_(dir(p), deep + 1), &t.to_string_lossy()), deep + 1); }
    let p = norm(p); let d = dir(&p); if d == p || d.is_empty() { p } else { join(&real_(d, deep + 1), base(&p)) }
}
pub fn is_file(p: &str) -> bool { Path::new(p).is_file() }
pub fn is_dir(p: &str) -> bool { Path::new(p).is_dir() }
pub fn is_link(p: &str) -> bool { Path::new(p).is_symlink() }
pub fn names(d: &str) -> Vec<String> { let mut l: Vec<String> = std::fs::read_dir(d).map(|r| r.flatten().filter_map(|e| e.file_name().into_string().ok()).collect()).unwrap_or_default(); l.sort(); l }

// ---- programs
pub struct Ran { pub code: i32, pub out: Vec<u8>, pub err: String, pub late: bool }
impl Ran { pub fn text(&self) -> String { unix_lines(String::from_utf8_lossy(&self.out).into_owned()) } }
/// Something on the side. Where only so many threads are allowed, it waits for its turn, up to ten seconds.
fn off(f: impl FnOnce() + Send + 'static) { let f = std::sync::Arc::new(std::sync::Mutex::new(Some(f))); for _ in 0..200 { let g = f.clone(); if std::thread::Builder::new().spawn(move || { let f = g.lock().unwrap().take(); if let Some(f) = f { f() } }).is_ok() { return; } std::thread::sleep(Duration::from_millis(50)); } }
/// Runs a program to its end, or stops it when it takes too long. It gets `input`, or nothing.
pub fn start(mut c: Command, input: Option<Vec<u8>>, secs: u64) -> std::io::Result<Ran> {
    use std::io::{Read, Write};
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut n = 0; let mut p = loop { match c.spawn() { Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && n < 200 => { n += 1; std::thread::sleep(Duration::from_millis(50)); } r => break r? } }; let (mut o, mut e) = (p.stdout.take().unwrap(), p.stderr.take().unwrap());
    if let (Some(mut i), Some(d)) = (p.stdin.take(), input) { off(move || { let _ = i.write_all(&d); }); }
    let (tx, rx) = std::sync::mpsc::channel(); let t2 = tx.clone();
    off(move || { let mut b = vec![]; let _ = o.read_to_end(&mut b); let _ = tx.send((0, b)); });
    off(move || { let mut b = vec![]; let _ = e.read_to_end(&mut b); let _ = t2.send((1, b)); });
    let end = Instant::now() + Duration::from_secs(secs); let mut got = [vec![], vec![]]; let mut late = false;
    for _ in 0..2 { match rx.recv_timeout(end.saturating_duration_since(Instant::now())) { Ok((n, b)) => got[n] = b, Err(_) => { late = true; break; } } }
    let code = loop { if late { let _ = p.kill(); let _ = p.wait(); break -1; } if let Some(s) = p.try_wait()? { break s.code().unwrap_or(-1); } if Instant::now() > end { late = true; } std::thread::sleep(Duration::from_millis(2)); };
    let [out, err] = got; Ok(Ran { code, out, err: String::from_utf8_lossy(&err).into_owned(), late })
}
pub fn run(cmd: &[&str], secs: u64) -> String { let mut c = Command::new(cmd[0]); c.args(&cmd[1..]).env("LC_ALL", "C"); start(c, None, secs).ok().filter(|r| !r.late).map_or(String::new(), |r| r.text()) }
pub fn which(p: &str) -> bool { std::env::var("PATH").unwrap_or_default().split(':').any(|d| is_file(&format!("{d}/{p}"))) }
pub fn hostname() -> String { let mut b = [0u8; 256]; unsafe { libc::gethostname(b.as_mut_ptr() as *mut _, 255) }; let n = b.iter().position(|x| *x == 0).unwrap_or(0); String::from_utf8_lossy(&b[..n]).split('.').next().unwrap_or("").to_string() }
pub fn shell(t: &str) -> String { if !t.is_empty() && t.bytes().all(|c| c.is_ascii_alphanumeric() || b"@%+=:,./-_".contains(&c)) { t.into() } else { format!("'{}'", t.replace('\'', "'\"'\"'")) } }

// ---- many at once, answers in the same order
pub fn each<T: Sync, R: Send>(l: &[T], most: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0); let out = std::sync::Mutex::new(Vec::with_capacity(l.len()));
    let go = || loop { let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let Some(x) = l.get(i) else { break }; let r = f(x); out.lock().unwrap().push((i, r)); };
    std::thread::scope(|s| { for _ in 0..most.min(l.len()) { if std::thread::Builder::new().spawn_scoped(s, go).is_err() { break; } } go(); }); // where only so many threads are allowed, fewer do the same
    let mut o = out.into_inner().unwrap(); o.sort_by_key(|x| x.0); o.into_iter().map(|x| x.1).collect()
}
pub fn sha(b: &[u8]) -> String { use sha2::Digest; sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect() }
pub fn b64(b: &[u8]) -> String { use base64::Engine; base64::engine::general_purpose::STANDARD.encode(b) }
pub fn unb64(t: &str) -> Option<Vec<u8>> { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(t).ok() }
