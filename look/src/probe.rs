//! Looks at one machine. It only reads, and it runs here or on another machine over ssh.
//!
//! From code it keeps only: file names, sizes, names of functions, which file names another, and the hosts, ports and
//! folders it mentions. The text it keeps is short: one sentence on what a project is, comments from compose files and
//! the descriptions of jobs. It also keeps a project's icon. Files that usually hold secrets are never opened.
//! From Home Assistant's own lists it keeps lights, plugs and the like. From a web page that runs here it keeps the logo.
use crate::util::*;
use crate::{icon, rx};
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::process::Command;
use std::sync::{LazyLock, Mutex};

const SKIP: &str = " node_modules venv env site-packages __pycache__ target build dist out vendor cache caches tmp temp logs library applications documents downloads pictures music videos movies desktop public templates games steam snap go retired trash coverage site obj bin_ pods deriveddata ";
const MARK: &str = " package.json pyproject.toml cargo.toml go.mod build.gradle build.gradle.kts pom.xml gemfile composer.json makefile setup.py requirements.txt cmakelists.txt platformio.ini pubspec.yaml package.swift dockerfile shell.nix flake.nix ";
const COMPOSE: &str = " compose.yml compose.yaml docker-compose.yml docker-compose.yaml ";
const CODE: &str = ".gradle=Build file;.py=Python;.js=JavaScript;.mjs=JavaScript;.ts=TypeScript;.tsx=TypeScript;.jsx=JavaScript;.rs=Rust;.go=Go;.kt=Kotlin;.java=Java;.swift=Swift;.c=C;.h=C;.cpp=C++;.cs=C#;.rb=Ruby;.php=PHP;.lua=Lua;.qml=QML;.sh=Shell;.fish=Shell;.html=Web page;.css=Styles;.vue=Vue;.svelte=Svelte;.dart=Dart;.ex=Elixir;.sql=SQL;.frag=Shader;.glsl=Shader;.nix=Nix;.gd=Godot";
const CONF: &str = " .yml .yaml .toml .json .ini .conf .service .timer .socket .cfg ";
fn has(l: &str, w: &str) -> bool { !w.is_empty() && !w.contains(' ') && l.contains(&format!(" {w} ")) }
fn code(ext: &str) -> Option<&'static str> { static C: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| CODE.split(';').filter_map(|x| x.split_once('=')).collect()); C.get(ext).copied() }

pub static PRIVATE: LazyLock<Rx> = LazyLock::new(|| Rx::new(r"(?i)(^|[-_ .])(personal|private|financ\w*|tax(es)?|bank\w*|medical|health\w*|legal|estate|payroll|quickbooks|passwords?|secrets?|diary|journal|insurance|invoices?)([-_ .]|$)"));
pub static PRIVATE_FILE: LazyLock<Rx> = LazyLock::new(|| Rx::new(r"(?i)vitals|health(?!z|check|y)|medical|nutrition|fitness|weight|diagnos|tax|bank|payroll|invoice|passport"));
pub static SECRET: LazyLock<Rx> = LazyLock::new(|| Rx::new(r"(?i)(^|/)(\.env.*|.*\.env|.*\.(pem|key|p12|pfx|jks|keystore|kdbx|ovpn)|id_(rsa|ed25519|ecdsa).*|.*token|auth\.json|\.?credentials.*|secrets?\..*|\.netrc|\.npmrc|\.pypirc|.*\.sqlite3?|.*\.db)$"));
pub static OLD: LazyLock<Rx> = LazyLock::new(|| Rx::new(r"(?i)(^|[-_/. ])(_?deprecated|backups?|bak|old|archives?|copy|pre-deploy)([-_/. \d]|$)"));
pub static TESTY: LazyLock<Rx> = LazyLock::new(|| Rx::new(r"(?i)(^|/)(tests?|__tests__|spec|specs|fixtures?|examples?|docs?|evals?|testdata|mocks?)(/|$)|(^|/)(test_[^/]*|[^/]*[._-](test|spec)\.\w+)$"));
static URL: LazyLock<Rx> = LazyLock::new(|| Rx::new(r#"\b(?:https?|wss?|mqtts?|redis|postgres(?:ql)?|mysql|mongodb|amqp|tcp|rtsp)://(?:[^\s/@"'`]*@)?(\[?[A-Za-z0-9._-]+\]?)(?::(\d{2,5}))?"#));
static HOSTPORT: LazyLock<Rx> = LazyLock::new(|| Rx::new(r"(?<![\w.@/-])([A-Za-z][A-Za-z0-9-]*(?:\.[A-Za-z0-9-]+)*|\d{1,3}(?:\.\d{1,3}){3}):(\d{2,5})(?![\w.:])"));
/// The addresses in a line: (name, door, whether it was a whole web address).
fn spots(l: &str) -> Vec<(String, String, bool)> {
    let mut o = vec![]; if !l.contains(':') { return o; }
    if l.contains("://") { o.extend(URL.all(l).iter().map(|m| (m.g(1).to_string(), m.g(2).to_string(), true))); }
    if rx!(r":\d\d").is(l) { o.extend(HOSTPORT.all(l).iter().map(|m| (m.g(1).to_string(), m.g(2).to_string(), false))); } o
}

pub struct Entry { pub name: String, pub path: String, pub dir: bool }
fn ls(d: &str) -> Vec<Entry> {
    let mut l: Vec<Entry> = std::fs::read_dir(d).map(|r| r.flatten().filter_map(|e| { let name = e.file_name().into_string().ok()?; Some(Entry { path: join(d, &name), dir: e.file_type().is_ok_and(|t| t.is_dir()), name }) }).collect()).unwrap_or_default();
    l.sort_by(|a, b| a.name.cmp(&b.name)); l
}

thread_local! { static TRAIL: RefCell<BTreeSet<String>> = RefCell::default(); } // the folders the last thing was read from. Kept with it, so that it can be dropped when one of them is closed while this machine sleeps. Each thing is read by one thread
fn came() -> BTreeSet<String> { TRAIL.take() }
/// A Mac spells an accent in two parts.
pub fn low(t: &str) -> String { use unicode_normalization::UnicodeNormalization; t.nfc().collect::<String>().to_lowercase() }
/// Is p this folder, or in it?
fn within(p: &str, d: &str) -> bool { format!("{p}/").starts_with(&format!("{}/", d.trim_end_matches('/'))) }
fn unmac(p: &str) -> &str { if p.starts_with("/private/") { &p[8..] } else { p } } // a Mac keeps /etc and /tmp there

/// Whose folders these are, and what the owner keeps shut in them.
pub struct Home { home: String, real: String, closed: HashSet<String>, roots: Vec<String>, opened: HashSet<String>, shuts: Mutex<HashMap<String, bool>>, seen: Mutex<HashMap<String, bool>> }
impl Home {
    pub fn new(a: &Value) -> Home {
        let mut h = Home { home: home(), real: real(&home()), closed: HashSet::new(), roots: a.strs("roots").iter().map(|r| norm(&expand(r))).collect(), opened: HashSet::new(), shuts: Mutex::default(), seen: Mutex::default() };
        h.closed = a.strs("closed").iter().flat_map(|c| if c.contains('/') || c == "~" { vec![h.plainly(c), h.plainly(&real(&expand(c)))] } else { vec![h.plainly(c)] }).collect(); h.opened = a.strs("opened").iter().map(|c| h.plainly(c)).collect(); h
    }
    /// The same folder, written from the home folder that everything else is written from.
    fn mapped(&self, p: &str) -> String { let p = norm(p); let p = unmac(&p); let r = unmac(&self.real); if within(p, r) { self.home.clone() + &p[r.len()..] } else { p.into() } }
    /// One way to write a folder, however it was typed: ~/a/ and /home/me/a are the same one.
    fn plainly(&self, c: &str) -> String { if c.contains('/') || c == "~" { low(&self.short(&self.mapped(&expand(c)))) } else { low(c) } }
    pub fn short(&self, p: &str) -> String { if within(p, &self.home) { format!("~{}", &p[self.home.len()..]) } else { p.into() } }
    pub fn long(&self, p: &str) -> String { p.replacen('~', &self.home, 1) }

    /// Is d a folder the owner closed, or in one, by its written path or by where it really is? Every way to a folder asks this before it looks inside.
    fn closed(&self, d: &str) -> bool {
        if let Some(x) = self.shuts.lock().unwrap().get(d) { return *x; }
        let hit = once([self.mapped(d), self.mapped(&real(d))]).iter().any(|d| { let mut d = d.as_str(); loop { if self.closed.contains(&low(&self.short(d))) || self.closed.contains(&low(base(d))) && !within(&self.home, d) { return true; } let up = dir(d); if up == d || up.is_empty() { return false; } d = up; } });
        self.shuts.lock().unwrap().insert(d.into(), hit); hit
    }
    /// Why a folder is kept shut, or nothing. Closed wins from an opened folder inside it.
    fn shut(&self, d: &str) -> Option<&'static str> {
        if self.closed(d) { return Some("you closed it"); } let n = low(base(d)); if self.opened.contains(&n) || self.opened.contains(&low(&self.short(d))) { return None; }
        if PRIVATE.is(&n) { return Some("its name looks private"); }
        ls(d).iter().any(|e| e.dir && PRIVATE.is(&e.name)).then_some("it holds folders that look private")
    }
    /// Is there a closed or private folder on the way from d to the file f?
    fn inside(&self, d: &str, f: &str) -> bool {
        let mut d = d.to_string(); let mut l: Vec<&str> = f.split('/').collect(); l.pop();
        for x in l {
            d = format!("{d}/{x}"); let (n, s) = (low(x), low(&self.short(&d)));
            if self.closed.contains(&n) || self.closed.contains(&s) { return true; }
            if !self.opened.contains(&n) && !self.opened.contains(&s) && PRIVATE.is(x) && !self.roots.iter().any(|r| within(r, &d)) { return true; }
        }
        false
    }
    /// May files in this folder be opened: neither it nor a folder above it is kept shut.
    fn open(&self, d: &str) -> bool {
        if let Some(x) = self.seen.lock().unwrap().get(d) { return *x; }
        let (at, f) = match d.strip_prefix(&format!("{}/", self.home)) { Some(r) => (self.home.as_str(), r), None if d == self.home => (self.home.as_str(), ""), None => ("", d.trim_start_matches('/')) };
        let mut ok = !self.closed(d) && !self.inside(at, &if f.is_empty() { "x".into() } else { format!("{f}/x") }); let mut u = d;
        while ok && u != "/" && !u.is_empty() && u != self.home { if ls(u).iter().any(|e| { let n = e.name.to_lowercase(); n == ".git" || has(MARK, &n) || has(COMPOSE, &n) }) && self.shut(u).is_some() { ok = false; } u = dir(u); }
        self.seen.lock().unwrap().insert(d.into(), ok); ok
    }
    /// Every file this program opens in someone's folders passes here first, by its written path and by where it really is.
    pub fn may(&self, p: &str) -> bool {
        let p = norm(p); let r = self.mapped(&real(&p)); if SECRET.is(&p) || SECRET.is(&r) { return false; }
        let ok = if p.starts_with("/etc/") || p.starts_with("/sys/") { self.open(dir(&p)) && !self.closed(dir(&r)) }
            else if PRIVATE_FILE.is(base(&p)) || PRIVATE_FILE.is(base(&r)) || is_link(&p) && !r.starts_with(&format!("{}/", self.home)) { false } else { self.open(dir(&p)) && self.open(dir(&r)) };
        if ok { TRAIL.with_borrow_mut(|t| t.extend([&p, &r].map(|f| self.short(dir(f))))); } ok
    }
    pub fn slurp(&self, p: &str) -> String { if !self.may(p) || !std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= 300_000) { return String::new(); } std::fs::read(p).ok().and_then(|b| String::from_utf8(b).ok()).map_or(String::new(), unix_lines) }
    pub fn raw(&self, p: &str) -> Vec<u8> { if self.may(p) { std::fs::read(p).unwrap_or_default() } else { vec![] } }

    /// Does its name, or that of a folder it is in, look like a backup or an old copy? Not when the owner named that folder, or one in it, as a place to look, or opened it.
    fn aged(&self, p: &str) -> bool {
        let (mut d, l) = match p.strip_prefix(&format!("{}/", self.home)) { Some(r) => (self.home.clone(), r), None => (String::new(), p) };
        for x in l.split('/').filter(|x| !x.is_empty()) { d = format!("{d}/{x}"); if OLD.is(x) && !self.opened.contains(&low(x)) && !self.opened.contains(&low(&self.short(&d))) && !self.roots.iter().any(|r| within(r, &d)) { return true; } } false
    }

    // ---- projects
    /// Every folder that is a project by its own marks.
    fn hunt(&self, d: &str, deep: u8, out: &mut IndexMap<String, bool>) {
        let es = ls(d); let git = es.iter().any(|e| e.name.eq_ignore_ascii_case(".git"));
        if deep > 0 && (git || es.iter().any(|e| { let n = e.name.to_lowercase(); has(MARK, &n) || has(COMPOSE, &n) })) { out.insert(d.into(), git); return; }
        if deep > 4 { return; }
        for e in es {
            if !e.dir || e.name.starts_with('.') || has(SKIP, &e.name.to_lowercase()) { continue; }
            let n = names(&e.path); if n.iter().any(|x| x == "bin") && n.iter().any(|x| x == "lib") && !is_dir(&format!("{}/.git", e.path)) { continue; }
            let why = self.shut(&e.path); if why.is_some() && (deep > 0 || why == Some("you closed it")) { out.insert(e.path, false); continue; }
            if deep == 0 && PRIVATE.is(&e.name) { continue; }
            self.hunt(&e.path, deep + 1, out);
        }
    }
    fn find(&self, roots: &[String]) -> IndexMap<String, bool> {
        let mut got = IndexMap::new(); for r in [self.home.clone(), "/srv".into()].iter().chain(roots) { if !is_dir(r) { continue; } if self.closed(r) { got.insert(norm(r), false); } else { self.hunt(r, 0, &mut got); } }
        // folders that only hold what a service keeps: a compose file mounts them, or they carry the name of its container
        let (mut called, mut mounts) = (HashSet::new(), vec![]);
        for (p, git) in &got {
            if self.shut(p).is_some() || !git && self.aged(p) { continue; }
            for e in ls(p) { if has(COMPOSE, &e.name.to_lowercase()) { for (k, v) in self.compose(&e.path).o("services") { called.insert(k.to_lowercase()); called.insert(v.get("called").map_or(k.as_str(), st).to_lowercase()); mounts.extend(v.strs("mounts").iter().map(|m| norm(&join(p, &expand(m))))); } } }
        }
        let mut homes: IndexMap<String, usize> = IndexMap::new(); for p in got.keys() { *homes.entry(dir(p).into()).or_default() += 1; } // a folder that holds several projects: what else is in it is likely one too
        for (w, n) in homes {
            if n < 3 || w == self.home { continue; }
            for e in ls(&w) { let s = format!("{}/", e.path); if e.dir && !e.name.starts_with('.') && !got.contains_key(&e.path) && !has(SKIP, &e.name.to_lowercase()) && !got.keys().any(|p| p.starts_with(&s)) && !called.contains(&e.name.to_lowercase()) && !mounts.iter().any(|m| format!("{m}/").starts_with(&s)) && !ls(&e.path).is_empty() { got.insert(e.path, false); } }
        }
        got
    }
    fn git(&self, p: &str, a: &[&str]) -> String {
        let mut c = Command::new("git"); // a folder you downloaded must not make git start something
        c.args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "-c", "log.showSignature=false", "-c", "gpg.program=false", "-c", "gpg.ssh.program=false", "-c", "gpg.x509.program=false", "-C", p]).args(a).envs([("GIT_OPTIONAL_LOCKS", "0"), ("GIT_NO_LAZY_FETCH", "1"), ("LC_ALL", "C")]);
        start(c, None, 12).ok().filter(|r| !r.late).map_or(String::new(), |r| r.text())
    }
    pub fn listing(&self, p: &str, git: bool) -> Vec<String> { self.every(p, git).into_iter().filter(|f| !self.inside(p, f)).collect() } // what is in a closed or private folder is never opened
    fn every(&self, p: &str, git: bool) -> Vec<String> {
        if git { let l: Vec<String> = self.git(p, &["ls-files", "-z"]).split('\0').filter(|f| !f.is_empty()).map(String::from).collect(); if !l.is_empty() { return l; } }
        let mut fs = vec![]; self.walk(p, "", &mut fs); fs
    }
    fn walk(&self, top: &str, at: &str, fs: &mut Vec<String>) {
        let d = if at.is_empty() { top.to_string() } else { format!("{top}/{at}") }; let mut ds = vec![]; let Ok(r) = std::fs::read_dir(&d) else { return };
        for e in r.flatten() { let Ok(n) = e.file_name().into_string() else { continue }; if n.starts_with('.') { continue; } let full = format!("{d}/{n}"); if is_dir(&full) { if !has(SKIP, &n.to_lowercase()) && !self.inside(&d, &format!("{n}/")) && !self.aged(&full) { ds.push(n); } } else { fs.push(if at.is_empty() { n } else { format!("{at}/{n}") }); } }
        ds.sort(); for n in ds { if fs.len() > 4000 { return; } if !is_link(&format!("{d}/{n}")) { self.walk(top, &if at.is_empty() { n } else { format!("{at}/{n}") }, fs); } }
    }
    /// What it says about itself, and in which file.
    fn about(&self, p: &str) -> (String, Value) {
        let toml = rx!(r#"(?m)^description\s*=\s*"([^"]{8,200})""#); let see = |f: &str| self.slurp(&join(p, f));
        for (f, r) in [("package.json", rx!(r#""description"\s*:\s*"([^"]{8,200})""#)), ("pyproject.toml", toml), ("Cargo.toml", toml)] { if let Some(m) = r.get(&see(f)) { return (m.g(1).into(), json!(f)); } }
        for f in ["README.md", "readme.md"] { // a banner often says it best
            let s = see(f); if let Some(m) = rx!(r#"<img\b[^>]*\balt="([^"]{50,400})""#).get(cutoff(&s, 3000)) {
                let t = squeeze(&html_escape::decode_html_entities(m.g(1))); let mut w = sentences(&t);
                if w.len() > 1 && !t.contains('\u{b7}') { while w.len() > 1 && size(&w[0]) < 60 { let b = w.remove(1); w[0] += &format!(" {b}"); } return (cutoff(&w[0], 200).into(), json!(f)); }
            }
        }
        for f in ["README.md", "readme.md", "README", "QUICKSTART.md", "AGENTS.md"] {
            let s = see(f); if s.is_empty() { continue; }
            for para in rx!(r"\n\s*\n").cut(&s) {
                if rx!(r"\d{4}-\d\d-\d\d|\S@\S|\b(?=[A-Z0-9]*\d)(?=[A-Z0-9]*[A-Z])[A-Z0-9]{9,}\b").is(cutoff(para, 300)) { continue; } // a dated note, an address or a serial number is not what the project is
                if rx!(r"(?i)\A(?:\s*(on|in|since)\s+(\d{1,2}\s+)?(january|february|march|april|may|june|july|august|september|october|november|december)\b|\s*(i|we|my|this (directory|folder|file)|nothing|no)\s|[^.]*\bleft out\b)").is(para) { continue; } // a story, not a description
                let t = rx!(r"!?\[([^\]]*)\]\([^)]*\)|[*_`]").sub(para, |m| m.g(1).into()); let t = rx!(r"\s+").sub(&t, |_| " ".into()); let t = t.trim(); let first = sentences(t).remove(0);
                if size(t) > 25 && !rx!(r"\?$|\w\.\w+/|https?:").is(&first) && !rx!(r"(?i)\A(?:do not|don't|note|rule|state|warning|this file|read |see |living notes|agents?:)").is(t) && !rx!(r"\A(?:[#<|>\-\d!=]|```)").is(t) { return (cutoff(&rx!(r"\A(What|About|Purpose|Summary):\s*(.)").sub(&first, |m| m.g(2).to_uppercase()), 200).into(), json!(f)); }
            }
        }
        let all = names(p); let own: Vec<&String> = all.iter().filter(|x| x.ends_with(".py") || x.ends_with(".sh")).collect();
        if own.len() < 4 { for f in own { // a script that opens by saying what it does
            let s = see(f); let m = rx!(r#"\A(?s:(?:#!.*\n)?\s*(?:"{3}|'{3})(.{20,}?)(?:\n\s*\n|"{3}|'{3}))"#).get(&s).or_else(|| rx!(r"\A(?:#!.*\n)((?:#(?!!).*\n)+)").get(&s));
            if let Some(m) = m { let w = words(m.g(1).split('\n')); if !w.is_empty() { return (w, json!(f)); } }
        } }
        for f in ["README.md", "PLAN.md", "plan.md", "FINDINGS.md", "NOTES.md"].into_iter().chain(all.iter().map(|x| x.as_str()).filter(|x| x.ends_with(".md"))) { // only a title, but better than nothing
            if let Some(m) = rx!(r"(?m)^#\s+(.{12,140})$").get(&see(f)) && !rx!(r"\S@\S|\d{4}-\d\d").is(m.g(1)) { return (m.g(1).replace(['*', '_', '`'], "").trim().into(), json!(f)); }
        }
        (String::new(), Value::Null)
    }
    /// Where the history of a project is kept: in it, or in another folder that its .git file or link names.
    fn gitdir(&self, p: &str) -> String {
        let d = join(p, ".git"); let t = if is_file(&d) { self.slurp(&d) } else { String::new() }; let d = real(&rx!(r"\Agitdir: (.+)").get(&t).map_or(d, |m| join(p, m.g(1).trim())));
        let c = self.slurp(&join(&d, "commondir")); let c = c.trim(); self.mapped(&if c.is_empty() { d } else { real(&join(&d, c)) })
    }
    fn project(&self, p: &str, mut git: bool) -> Value {
        let mut o = json!({"path": self.short(p), "git": git}); if let Some(w) = self.shut(p) { o["shut"] = json!(w); return o; }
        if !git && self.aged(p) { o["shut"] = json!("it looks like a backup or an old copy"); o["old"] = json!(true); return o; }
        if git { let kept = self.gitdir(p); git = self.open(&kept); if git { o["from"] = json!([self.short(&kept)]); } else { o["git"] = json!(false); } } // a second copy of a closed project keeps its history there
        if git {
            let g = |a: &[&str]| self.git(p, a).trim().to_string();
            o["born"] = g(&["rev-list", "--max-parents=0", "HEAD"]).split_whitespace().last().map_or(Value::Null, |x| json!(x)); let l = g(&["log", "-1", "--format=%cs %ct"]); let (a, b) = l.split_once(' ').unwrap_or((&l, "")); o["last"] = json!(a); o["when"] = json!(b.parse::<i64>().unwrap_or(0));
            o["branch"] = json!(g(&["branch", "--show-current"])); o["tree"] = json!(is_file(&format!("{p}/.git")));
            o["remote"] = rx!(r"(?:@|//(?:[^/@]*@)?)([\w.-]+)[:/]+([\w.-]+)/([\w.-]+?)(?:\.git)?$").get(&g(&["remote", "get-url", "origin"])).map_or(Value::Null, |m| json!(format!("{}/{}/{}", m.g(1), m.g(2), m.g(3))));
            let me = g(&["config", "user.email"]); let mail = g(&["log", "-300", "--format=%ae"]); let n = mail.split('\n').count(); // only the share is kept, never an address
            o["mine"] = if me.is_empty() { Value::Null } else { json!((mail.split('\n').filter(|x| *x == me).count() as f64 / n.max(1) as f64 * 100.0).round() / 100.0) };
        }
        o
    }
    /// The files, what they mention, and which names which.
    fn read(&self, o: &mut Value) {
        type Marks = IndexMap<String, Vec<String>>; fn put(m: &mut Marks, k: &str, v: String, most: usize) { let l = m.entry(k.into()).or_default(); if l.len() < most { l.push(v); } }
        let p = self.long(o.s("path")); let al = self.every(&p, o.b("git")); let ok: Vec<&String> = al.iter().filter(|f| !self.inside(&p, f)).collect(); let fs: Vec<&String> = ok.iter().copied().filter(|f| !SECRET.is(f)).collect(); let (what, from) = self.about(&p); let mut hid = al.len() - ok.len();
        let (mut jobs, mut hosts, mut paths): (Marks, Marks, Marks) = Default::default(); let mut files: Vec<(String, i64, &str, Vec<(String, i64)>)> = vec![]; let mut texts: IndexMap<String, String> = IndexMap::new(); let mut lang: IndexMap<&str, i64> = IndexMap::new();
        for f in fs.iter().take(4000) {
            if PRIVATE_FILE.is(base(f)) { hid += 1; continue; }
            let e = ext(f).to_lowercase(); let c = code(&e); let mut s = String::new();
            if (c.is_some() || has(CONF, &e) || e.is_empty()) && !["lock.json", "-lock.yaml", ".min.js"].iter().any(|x| f.ends_with(x)) && texts.len() < 1500 { s = self.slurp(&join(&p, f)); }
            if e.is_empty() && !s.starts_with("#!") { s.clear(); }
            let script = !s.is_empty() && e.is_empty(); let n = if s.is_empty() { 0 } else { s.matches('\n').count() as i64 + 1 }; files.push((f.to_string(), n, c.unwrap_or(if script { "Shell" } else { "" }), if c.is_some() || script { defs(&s) } else { vec![] }));
            if f.ends_with("AndroidManifest.xml") && !TESTY.is(f) { if self.slurp(&join(&p, f)).to_lowercase().contains("leanback") { o["android"] = json!("tv"); } else if o.get("android").is_none() { o["android"] = json!("phone"); } }
            if c.is_some() || script { *lang.entry(c.unwrap_or("Shell")).or_default() += n; }
            if !s.is_empty() { texts.insert(f.to_string(), s); }
        }
        let folder = Rx::new(&format!(r"(?:~|\$HOME|\$\{{HOME\}}|%h|{})/([\w.][\w./-]+)", quote_rx(&self.home)));
        for (f, s) in &texts {
            if TESTY.is(f) || (f.ends_with(".css") || f.ends_with(".html")) && size(s) > 80_000 { continue; }
            for (i, l) in s.split('\n').enumerate() {
                if l.len() > 1500 && size(l) > 1500 || rx!(r"\A\s*(#(?!!)|//|\*|<!--|--\s|/\*)").is(l) { continue; } let at = || format!("{f}:{}", i + 1);
                for (h, q, whole) in spots(l) {
                    let h = h.trim_matches(['[', ']']).to_lowercase(); if matches!(h.replace('-', "").as_str(), "host" | "height" | "width" | "fontweight" | "start" | "end" | "github" | "top" | "left" | "right" | "size" | "line" | "port" | "time") { continue; }
                    if h.len() > 2 && (whole || h == "localhost" || h.as_bytes()[0].is_ascii_digit() || q.parse::<u32>().is_ok_and(|q| q > 79)) { put(&mut hosts, &format!("{h}:{q}"), at(), 4); }
                }
                if l.contains('.') { for m in rx!(r"\b([A-Za-z][\w@-]+)\.(?:service|timer)\b").all(l) { put(&mut jobs, m.g(1), at(), 4); } }
                if l.contains('/') { for m in folder.all(l) { put(&mut paths, &format!("~/{}", m.g(1).trim_end_matches(['/', '.'])), at(), 3); } }
            }
        }
        let when = texts.keys().filter_map(|f| std::fs::metadata(join(&p, f)).ok()?.modified().ok()).max(); o["touched"] = when.map_or(Value::Null, |t| json!(chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d").to_string()));
        let mut bases: HashMap<&str, Vec<&str>> = HashMap::new(); for (f, ..) in files.iter().filter(|f| texts.contains_key(&f.0)) { let b = base(f); bases.entry(b).or_default().push(f); bases.entry(stem(f)).or_default().push(f); }
        let near = |f: &str, w: &str| -> Option<&str> { let l = bases.get(w)?; l.iter().find(|g| dir(g) == dir(f)).copied().or_else(|| (size(w) > 2 && l.iter().all(|g| *g == l[0])).then(|| l[0])) };
        let mut ties: HashSet<(&str, &str)> = HashSet::new();
        for (f, s) in &texts { // an import, or another file's name in quotes
            for m in rx!(r#"(?m)^\s*(?:from\s+([\w.]+)\s+import\s+([\w, ()*]+)|import\s+([\w., ]+)|(?:pub )?mod\s+(\w+);|use\s+crate::\{?([\w:, {}]+)|(?:source|\.)\s+(\S+))|(?:from|import|require\(|src=|href=)\s*["']([^"']+)["']|["'/]([\w-]+\.\w{1,6})["'\s)]"#).all(s) {
                let t = m.groups().collect::<Vec<_>>().join(" "); for w in rx!(r"[\s,{}():]+|(?<=\w)\.(?=\w+(?:$|[\s,]))").cut(&t) { if let Some(g) = near(f, base(w)) && g != f { ties.insert((f, g)); } }
            }
            if ties.len() > 4000 { break; }
        }
        let mut ties: Vec<_> = ties.into_iter().collect(); ties.sort(); ties.truncate(4000); let lines: i64 = lang.values().sum(); let mut lang: Vec<_> = lang.into_iter().collect(); lang.sort_by_key(|x| -x.1); lang.truncate(4);
        let mut comp: Vec<Value> = fs.iter().filter(|f| has(COMPOSE, &base(f).to_lowercase()) && !TESTY.is(f)).map(|f| self.compose(&join(&p, f))).collect(); if comp.is_empty() { comp = ls(&p).iter().filter(|e| has(COMPOSE, &e.name.to_lowercase())).map(|e| self.compose(&e.path)).collect(); }
        let add = json!({"what": what, "whatfrom": from, "jobs": jobs, "files": files, "ties": ties, "hosts": hosts, "paths": paths, "lang": lang, "lines": lines, "hidden": hid, "compose": comp}); o.as_object_mut().unwrap().extend(obj(add));
    }

    // ---- compose files: enough of the format for what we need: indents, keys and lists
    fn compose(&self, path: &str) -> Value {
        let text = self.slurp(path); let mut out: IndexMap<String, Value> = IndexMap::new(); let (mut at, mut deep, mut inside) = (0, 0, false); let (mut key, mut svc) = (String::new(), None::<String>);
        let clean = |v: &str| rx!(r"\$\{\w+:-([^}]*)\}").sub(rx!(r"\s+#.*$").sub(v, |_| String::new()).trim().trim_matches(['"', '\'']), |m| m.g(1).into());
        fn push(v: &mut Value, k: &str, x: Value) { if let Some(l) = v[k].as_array_mut() { l.push(x); } else { v[k] = json!([x]); } } fn hosts(v: &mut Value, l: &str) { for (h, q, _) in spots(l) { v["hosts"][format!("{}:{q}", h.to_lowercase())] = json!(1); } }
        for l in text.split('\n') {
            let ind = l.chars().take_while(|c| c.is_whitespace()).count(); let l = l.trim(); if l.is_empty() || l.starts_with('#') { continue; }
            if ind == 0 { inside = l.starts_with("services:"); at = 0; continue; } if !inside { continue; } if at == 0 { at = ind; }
            if ind == at && let Some(m) = rx!(r#"\A["']?([\w.-]+)["']?:"#).get(l) { out.insert(m.g(1).into(), json!({"image": "", "ports": [], "mounts": [], "needs": [], "hosts": {}, "build": null})); svc = Some(m.g(1).into()); deep = 0; continue; }
            let Some(s) = svc.as_ref().and_then(|s| out.get_mut(s)) else { continue }; if deep == 0 { deep = ind; }
            if ind == deep && let Some(m) = rx!(r"\A([\w-]+):\s*(.*)$").get(l) {
                key = m.g(1).into(); let v = clean(m.g(2));
                match key.as_str() { "image" => s["image"] = json!(v), "container_name" => s["called"] = json!(v), "build" if !v.is_empty() => s["build"] = json!(v), "network_mode" => s["net"] = json!(v), _ => {} }
                if (key == "environment" || key == "command") && !v.is_empty() { hosts(s, l); }
                if key == "depends_on" && v.starts_with('[') { for x in v.trim_matches(['[', ']']).split(',') { push(s, "needs", json!(clean(x))); } }
                continue;
            }
            let v = clean(rx!(r"\A-\s*").sub(l, |_| String::new()).as_str());
            match key.as_str() {
                "ports" => if let Some(m) = rx!(r"\A(?:([\d.]+|\[::1?\]):)?(\d+)(?:-\d+)?:(\d+)").get(&v) { if let Ok(n) = m.g(2).parse::<u32>() { push(s, "ports", json!([n, matches!(m.g(1), "127.0.0.1" | "[::1]")])); } } else if let Some(n) = rx!(r#"\Apublished:\s*"?(\d+)"#).get(&v).and_then(|m| m.g(1).parse::<u32>().ok()) { push(s, "ports", json!([n, false])); },
                "volumes" => if let Some(m) = rx!(r"\A(?:source:\s*)?([.~/$][^:]*)").get(&v) { push(s, "mounts", json!(m.g(1))); },
                "depends_on" => { let n = v.trim_end_matches(':'); if rx!(r"\A[\w.-]+:?\z").is(&v) && !matches!(n, "condition" | "restart" | "required") { push(s, "needs", json!(n)); } }
                "build" if v.starts_with("context:") => s["build"] = json!(clean(&v[8..])),
                _ => {}
            }
            if let Some(m) = rx!(r#"\Aipv4_address:\s*["']?([\d.]+)"#).get(l) { push(s, "ips", json!(m.g(1))); }
            if key == "environment" && !rx!(r"(?i)pass|key|token|secret|auth|cred|pin\b|salt|user").is(l.split('=').next().unwrap().split(':').next().unwrap()) { for m in rx!(r#"[=:]\s*["']?([a-z][a-z0-9-]{3,40})["']?\s*$"#).all(l) { push(s, "names", json!(m.g(1))); } } // a setting that is only the name of another container
            if matches!(key.as_str(), "environment" | "command" | "extra_hosts" | "labels" | "healthcheck") { hosts(s, l); }
        }
        let (about, each) = says(&text); for (k, w) in each { if let Some(s) = out.get_mut(&k) { s["says"] = json!(w); } }
        if !about.is_empty() && let Some(m) = rx!(r"\A#\s*([\w.-]+): ").get(&text) { let w = m.g(1).to_lowercase(); for (k, v) in &mut out { if w == k.to_lowercase() || w == v.s("called").to_lowercase() { v["says"] = json!(about); } } }
        for v in out.values_mut() { let mut h: Vec<String> = v.o("hosts").map(|x| x.0.clone()).collect(); h.sort(); v["hosts"] = json!(h); }
        json!({"file": self.short(path), "about": about, "services": out})
    }

    // ---- what runs
    fn units(&self) -> Vec<Value> {
        let mut out = vec![];
        for (place, scope) in [(format!("{}/.config/systemd/user", self.home), "user"), ("/etc/systemd/system".into(), "system")] {
            let mut cmd = vec!["systemctl"]; if scope == "user" { cmd.push("--user"); } cmd.extend(["list-units", "--all", "--plain", "--no-legend", "--type=service,timer"]); let list = run(&cmd, 12);
            let have: HashMap<&str, &str> = list.split('\n').filter_map(|l| { let w: Vec<&str> = l.split_whitespace().collect(); (w.len() > 3).then(|| (w[0], w[2])) }).collect();
            if self.closed(&place) { continue; }
            for e in ls(&place) {
                if is_link(&e.path) || !(e.name.ends_with(".service") || e.name.ends_with(".timer")) { continue; }
                came(); let s = self.slurp(&e.path); let g = |k: &str| -> Vec<&str> { s.split('\n').filter_map(|l| l.strip_prefix(k)?.strip_prefix('=')).collect() }; let ex = g("ExecStart").join(" ");
                let mine = Rx::new(&format!(r"(?:%h|~|\$HOME|{}|/usr/local|/opt|/srv)/[\w./@-]+", quote_rx(&self.home))); let line = format!("{ex} {}", g("WorkingDirectory").join(" ")); let tilde = Rx::new(&format!(r"\A(%h|\$HOME|{})", quote_rx(&self.home)));
                let seen: Vec<String> = mine.all(&line).iter().map(|m| tilde.sub(m.g(0), |_| "~".into())).collect();
                let prog = ex.split_whitespace().map(|w| expand(&w.trim_matches(['"', '\'']).trim_start_matches(['-', '@', '+', '!', ':']).replace("%h", &self.home))).find(|x| is_file(x) && [self.home.as_str(), "/usr/local", "/opt", "/srv"].iter().any(|r| x.starts_with(r)) && !x.contains("/venv/") && !x.contains("/.venv/"));
                let body = prog.as_ref().map_or(String::new(), |p| self.slurp(p).split('\n').filter(|l| !rx!(r"\A\s*(#|//)").is(l)).collect::<Vec<_>>().join("\n")); // the script it runs, when anyone may read it
                let me = e.name.rsplit_once('.').unwrap().0; let set = |l: Vec<String>| { let mut l: Vec<String> = l.into_iter().collect::<HashSet<_>>().into_iter().collect(); l.sort(); l };
                let after: Vec<&str> = ["Requires", "Wants", "After", "BindsTo"].iter().flat_map(|k| g(k)).flat_map(|v| v.split_whitespace()).filter(|x| x.ends_with(".service")).collect();
                out.push(json!({"runs": prog.as_ref().map_or(String::new(), |p| self.short(p)), "jobs": set(rx!(r"\b([A-Za-z][\w@-]+)\.(?:service|timer)\b").all(&body).iter().map(|m| m.g(1).to_string()).filter(|x| x != me).collect()), "bodyhosts": set(URL.all(&body).iter().map(|m| format!("{}:{}", m.g(1).to_lowercase(), m.g(2))).collect()),
                    "from": came(), "name": e.name, "scope": scope, "what": cutoff(g("Description").first().unwrap_or(&""), 160), "paths": seen, "prog": if ex.matches('"').count() % 2 == 0 { base(&word1(ex.trim_start_matches(['-', '@', '+', '!']))).to_string() } else { String::new() }, "up": have.get(e.name.as_str()).unwrap_or(&"not running"), "once": rx!(r"(?m)^Type=oneshot").is(&s),
                    "after": after, "hosts": set(spots(&ex).iter().map(|(h, q, _)| format!("{}:{q}", h.to_lowercase())).collect())}));
            }
        }
        out
    }
    fn ports(&self) -> Obj {
        let mut out = Obj::new();
        for l in run(&["ss", "-tlnpH"], 12).split('\n') { let w: Vec<&str> = l.split_whitespace().collect(); if w.len() > 3 && let Some(m) = rx!(r":(\d+)$").get(w[3]) { let k = m.g(1).to_string(); if let Some(p) = rx!(r#"\("([^"]+)",pid=(\d+)"#).get(l) { out.insert(k, json!([p.g(1), self.cwd(p.g(2))])); } else { out.entry(k).or_insert(Value::Null); } } }
        out
    }
    fn cwd(&self, pid: &str) -> String {
        let (Ok(d), Ok(a)) = (std::fs::read_link(format!("/proc/{pid}/cwd")), std::fs::read(format!("/proc/{pid}/cmdline"))) else { return String::new() }; let (d, a) = (d.to_string_lossy().into_owned(), String::from_utf8_lossy(&a).into_owned());
        a.split('\0').take(4).find(|x| within(x, &self.home)).map(|x| self.short(x)).unwrap_or_else(|| if d.starts_with(&format!("{}/", self.home)) { self.short(&d) } else { String::new() })
    }
    fn machine(&self) -> Value {
        let kind = self.slurp("/sys/class/dmi/id/chassis_type"); let os = self.slurp("/etc/os-release"); let gui = !run(&["pgrep", "-x", "Hyprland|sway|gnome-shell|kwin_wayland|plasmashell|Xorg"], 12).trim().is_empty(); let ip = run(&["ip", "-o", "addr"], 12);
        json!({"name": hostname(), "os": rx!(r#"(?m)^PRETTY_NAME="?([^"\n]+)"#).get(&os).map_or(std::env::consts::OS, |m| m.g(1)), "portable": matches!(kind.trim(), "8" | "9" | "10" | "14" | "30" | "31" | "32"), "screen": gui, "ips": rx!(r"inet6? ([\da-f.:]+)/").all(&ip).iter().map(|m| m.g(1)).collect::<Vec<_>>()})
    }
    fn docker(&self) -> Value { // only names, pictures, state and doors. Never the settings, which hold passwords
        let t = if std::fs::exists("/var/run/docker.sock").unwrap_or(false) { "docker" } else if is_dir(&format!("{}/.local/share/containers/storage", self.home)) { "podman" } else { return Value::Null };
        let mut c = Command::new(t); c.args(["ps", "-a", "--format", "{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Ports}}"]);
        match start(c, None, 12) { Ok(r) if r.code == 0 && !r.late => json!(r.text().split('\n').filter(|l| l.matches('\t').count() == 3).map(|l| l.split('\t').collect::<Vec<_>>()).collect::<Vec<_>>()), _ => Value::Null }
    }

    // ---- the house: what Home Assistant lists, when its files can be read. No key is needed, and nothing is asked of it
    fn house(&self, got: &[Value]) -> Value {
        let mut dirs = vec![];
        for o in got { for c in o.l("compose") { for (_, v) in c.o("services") { if v.s("image").contains("home-assistant") || v.s("image").contains("homeassistant") { for m in v.strs("mounts") { dirs.push(norm(&join(&join(&self.long(o.s("path")), &self.long(dir(c.s("file")))), &expand(&m)))); } } } } }
        dirs.extend(["/.homeassistant", "/homeassistant", "/homeassistant/config"].map(|x| format!("{}{x}", self.home)));
        for d in once(dirs) {
            came(); let part = |k: &str| -> Option<Value> { let f = format!("{d}/.storage/core.{k}_registry"); if !self.may(&f) { return None; } serde_json::from_slice::<Value>(&std::fs::read(f).ok()?).ok()?.get_mut("data").map(Value::take) };
            let (Some(a), Some(dv), Some(en)) = (part("area"), part("device"), part("entity")) else { continue }; let (Some(a), Some(dv), Some(en)) = (a["areas"].as_array(), dv["devices"].as_array(), en["entities"].as_array()) else { continue };
            let rooms: HashMap<&str, &str> = a.iter().map(|a| (if a.b("id") { a.s("id") } else { a.s("area_id") }, a.s("name"))).collect(); let mut has: HashMap<&str, HashSet<&str>> = HashMap::new(); let mut out = vec![];
            for e in en { if !e.b("disabled_by") && !e.b("entity_category") { has.entry(e.s("device_id")).or_default().insert(e.s("entity_id").split('.').next().unwrap()); } }
            for x in dv { // people, phones, watches, scales and sensors are left where they are
                let by: Vec<&str> = x.l("identifiers").iter().map(|i| st(at(i, 0))).collect(); if x.b("disabled_by") || x.s("entry_type") == "service" || by.contains(&"mobile_app") { continue; }
                let Some(kind) = ["light", "climate", "lock", "cover", "vacuum", "camera", "fan", "humidifier", "siren", "valve", "lawn_mower", "alarm_control_panel", "water_heater", "switch"].into_iter().find(|k| has.get(x.s("id")).is_some_and(|h| h.contains(k))).or_else(|| by.iter().any(|b| b.starts_with("upnp")).then_some("router")) else { continue };
                let t = |v: &Value| cutoff(said(v).trim(), 60).to_string(); let name = [x.v("name_by_user"), x.v("name")].into_iter().find(|v| truthy(v)).map_or(String::new(), t); let name = [name, t(x.v("model")), kind.into()].into_iter().find(|x| !x.is_empty()).unwrap();
                out.push(json!({"name": name, "kind": kind, "maker": t(x.v("manufacturer")), "model": t(x.v("model")), "room": cutoff(rooms.get(x.s("area_id")).unwrap_or(&"").trim(), 60), "matter": by.contains(&"matter")}));
            }
            return json!(out);
        }
        came();         json!([])
    }
}

/// The named pieces inside a file, and the line each starts on.
fn defs(s: &str) -> Vec<(String, i64)> {
    let (mut out, mut seen, mut at, mut line) = (vec![], HashSet::new(), 0, 1);
    for m in rx!(r"(?m)^[ \t]{0,8}(?:export\s+)?(?:default\s+)?(?:pub(?:\([^)]*\))?\s+|private\s+|public\s+|internal\s+|protected\s+|override\s+|static\s+|suspend\s+|data\s+|abstract\s+|async\s+)*(?:def|function\*?|fn|fun|func|class|struct|enum|trait|interface|object|impl)\s+([A-Za-z_]\w+)|^([a-zA-Z_][\w-]+)\s*\(\)\s*\{|^\s{0,4}(?:export\s+)?const\s+(\w+)\s*=\s*(?:async\s*)?(?:\([^)]*\)|\w+)\s*=>").all(s) {
        let (a, b) = (1..4).find_map(|n| m.span(n)).unwrap(); line += s[at..a].matches('\n').count() as i64; at = a; let w = &s[a..b]; if seen.insert(w) { out.push((w.to_string(), line)); } if out.len() > 79 { break; }
    }
    out
}
/// The first plain sentence of some comment lines.
fn words<'a>(l: impl Iterator<Item = &'a str>) -> String {
    let t = squeeze(&l.map(|x| rx!(r"\A\s*#+\s?").sub(x, |_| String::new())).collect::<Vec<_>>().join(" ")); let t = rx!(r"\A[\w.-]+( [\w.-]+){0,2}: ").sub(&t, |_| String::new()); let t = sentences(&t).remove(0); let t = cutoff(&t, 180);
    if size(t) < 15 || rx!(r"(?i)\S@\S|https?:|\w=\S|\d{4}-\d\d|^(do not|don't|note|todo|see |run |usage|docker )|[{}<>|]").is(t) { String::new() } else { upper1(t) }
}
/// What the comments in a compose file say about it, and about each service in it.
fn says(text: &str) -> (String, IndexMap<String, String>) {
    let l: Vec<&str> = text.split('\n').collect(); let top: Vec<&str> = l.iter().copied().take_while(|x| x.starts_with('#') && !x.trim_matches(['#', ' ']).is_empty()).collect(); let (mut o, mut inside, mut at) = (IndexMap::new(), false, 0);
    for (i, x) in l.iter().enumerate() {
        if x.starts_with(|c: char| !c.is_whitespace()) && !x.starts_with('#') { inside = x.starts_with("services:"); at = 0; continue; }
        let Some(m) = (if inside { rx!(r#"\A( +)["']?([\w.-]+)["']?:\s*(#.*)?$"#).get(x) } else { None }) else { continue }; let n = m.g(1).len(); if at > 0 && n != at { continue; } at = n;
        let note = |j: usize| l[j].trim().starts_with('#'); let (mut j, mut k) = (i, i + 1); while j > 0 && note(j - 1) { j -= 1; } while k < l.len() && note(k) { k += 1; }
        if let Some(w) = [words(l[j..i].iter().copied()), words(l[i + 1..k].iter().copied()), words(m.opt(3).into_iter())].into_iter().find(|w| !w.is_empty()) { o.insert(m.g(2).into(), w); }
    }
    (if top.first().is_some_and(|t| rx!(r"(?i)\A(?:#\s*[\w.-]+( [\w.-]+){0,2}: |#\s*(the|a|an) )").is(t)) { words(top.into_iter()) } else { String::new() }, o)
}
fn word1(t: &str) -> String { let t = t.trim_start(); match t.chars().next() { Some(q @ ('"' | '\'')) => t[1..].find(q).map_or(String::new(), |i| t[..i + 2].into()), _ => t.split_whitespace().next().unwrap_or("").into() } }

/// Logos of programs someone else made: they are the ones with a logo.
fn logos(got: &[Value], dock: &Value) -> Obj {
    let (mut at_, mut want): (HashMap<i64, String>, IndexSet<i64>) = Default::default(); let list = run(&["ss", "-tlnH"], 12);
    for l in list.split('\n') {
        let w: Vec<&str> = l.split_whitespace().collect(); if w.len() < 4 { continue; } let Some((h, p)) = w[3].rsplit_once(':') else { continue }; let Ok(p) = p.parse() else { continue };
        if !h.trim_matches(['[', ']']).contains(':') { let h = h.split('%').next().unwrap(); at_.insert(p, if h == "0.0.0.0" || h == "*" { "127.0.0.1" } else { h }.into()); } else if h == "[::]" { at_.entry(p).or_insert("127.0.0.1".into()); }
    }
    let theirs = |i: &str| i.contains('/') && !i.starts_with("sha256:") && !i.starts_with("localhost/") && !i.starts_with('$');
    for o in got { for c in o.l("compose") { for (_, v) in c.o("services") { let i = v.s("image"); if theirs(i) { want.extend(v.l("ports").iter().filter_map(|p| at(p, 0).as_i64())); } if i.contains("home-assistant/") || i.contains("homeassistant") { want.insert(8123); } if i.contains("plex") { want.insert(32400); } } } }
    for r in dock.as_array().into_iter().flatten() { if theirs(st(at(r, 1))) { want.extend(rx!(r":(\d+)->\d+/tcp").all(st(at(r, 3))).iter().filter_map(|m| m.g(1).parse::<i64>().ok())); } }
    const NOWEB: [i64; 20] = [21, 22, 25, 53, 139, 445, 548, 1883, 2049, 3306, 5432, 5672, 6379, 8883, 9092, 10200, 10300, 11211, 27015, 27017];
    let mut want: Vec<i64> = want.into_iter().filter(|p| at_.contains_key(p) && !NOWEB.contains(p)).collect(); want.sort(); let got = each(&want, 12, |p| icon::logo(&at_[p], *p as u16)); want.iter().zip(got).filter_map(|(p, d)| Some((p.to_string(), json!(d?)))).collect()
}

/// The whole look.
pub fn look(arg: &Value) -> Value {
    let h = Home::new(arg); let m = h.machine(); let units = h.units(); let roots: Vec<String> = arg.strs("roots").iter().map(|r| expand(r)).collect(); let found: Vec<(String, bool)> = h.find(&roots).into_iter().collect(); let busy = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4);
    let mut got = each(&found, busy, |(p, g)| h.project(p, *g)); let used = units.iter().flat_map(|u| u.strs("paths")).collect::<Vec<_>>().join(" ") + " "; let here = |o: &Value| used.contains(&format!("{}/", o.s("path")));
    let mut kin: IndexMap<String, Vec<usize>> = IndexMap::new(); for (i, o) in got.iter().enumerate() { kin.entry(if o.b("born") { o.s("born") } else { o.s("path") }.into()).or_default().push(i); }
    let mut todo = vec![];
    for (_, mut l) in kin { // one story, several folders: read the main one only
        l.sort_by_key(|i| { let o = &got[*i]; let p = o.s("path"); (!here(o), o.b("tree"), OLD.is(p), p.matches('/').count(), size(p)) }); let first = l[0]; let shut = |i: usize| got[i].get("shut").is_some();
        let want = if here(&got[first]) || shut(first) { first } else { top(l.iter().copied().filter(|i| !shut(*i) && !OLD.is(got[*i].s("path"))), |i| (got[*i].i("when"), *i == first)).unwrap_or(first) }; // what runs here, else the copy with the newest saved work
        if want != first { got[want]["as"] = json!(got[first].s("path")); } // it keeps the name of the main folder
        if l.len() > 1 { let others: Vec<String> = l.iter().filter(|i| **i != want).map(|i| got[*i].s("path").to_string()).collect(); got[want]["others"] = json!(others); }
        for i in l { if i == want { if got[i].get("shut").is_none() { todo.push(i); } } else { got[i]["copyof"] = json!(got[want].s("path")); } }
    }
    let full = each(&todo, busy, |i| { let mut o = got[*i].clone(); came(); h.read(&mut o); o["icon"] = icon::own(&h, &o); let mut from = came(); from.extend(o.strs("from")); o["from"] = json!(from); o }); for (i, o) in todo.into_iter().zip(full) { got[i] = o; }
    let known: HashSet<String> = got.iter().flat_map(|o| o.l("compose")).flat_map(|c| c.o("services")).flat_map(|(k, v)| [k.to_lowercase(), v.get("called").map_or(k.as_str(), st).to_lowercase()]).collect();
    for o in &mut got { for c in o.get_mut("compose").and_then(|c| c.as_array_mut()).into_iter().flatten() { for (_, v) in c["services"].as_object_mut().unwrap() { let mut n: Vec<String> = v.strs("names").into_iter().filter(|x| known.contains(x)).collect::<HashSet<_>>().into_iter().collect(); n.sort(); v["names"] = json!(n); } } } // a setting's value leaves this machine only when it is exactly the name of a container
    let dock = h.docker(); let mut closed: Vec<&String> = h.closed.iter().collect(); closed.sort(); let any = ["/var/run/docker.sock", "/run/podman/podman.sock", &format!("{}/.local/share/containers/storage", h.home)].iter().any(|x| std::fs::exists(x).unwrap_or(false));
    let house = h.house(&got); let mut lists: Vec<String> = came().into_iter().collect(); if truthy(&house) { lists.extend(got.iter().filter(|o| o.l("compose").iter().flat_map(|c| c.o("services")).any(|(_, v)| rx!("home-?assistant").is(v.s("image")))).map(|o| o.s("path").to_string())); } let homes: BTreeSet<&str> = [h.home.as_str(), &h.real].into();
    json!({"machine": m, "home": homes, "has_docker": any, "house": house, "housefrom": lists, "logos": logos(&got, &dock), "projects": got, "units": units, "ports": h.ports(), "docker": dock, "closed": closed})
}
