//! The scan, the answers and the finished map, and the files they are kept in.
use crate::{access::{self, yes}, around, brain::{self, KNOWN}, labels, logos, peek, read, signin};
use atlas_look::{probe, rx, util::*, web::Url};
use include_dir::{Dir, include_dir};
use indexmap::IndexMap;
use parking_lot::ReentrantMutex;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub static PAGE: Dir = include_dir!("$CARGO_MANIFEST_DIR/page");
pub fn part(f: &str) -> &'static str { PAGE.get_file(f).and_then(|f| f.contents_utf8()).expect("a part of the page") }
pub static ICONS: LazyLock<Vec<String>> = LazyLock::new(|| rx!(r#"[{,]\s*(\w+): "M"#).all(part("shapes.js").split("const GUESS").next().unwrap()).iter().map(|c| c.g(1).into()).collect());
pub const HELPERS: [&[u8]; 2] = [include_bytes!(concat!(env!("OUT_DIR"), "/x86_64.gz")), include_bytes!(concat!(env!("OUT_DIR"), "/aarch64.gz"))];
pub const BOOK: &str = "answers.json";
pub const OPENS: [&str; 4] = ["closed:", "machine:", "access:", "lan:"];
pub fn opens(k: &str) -> bool { OPENS.iter().any(|o| k.starts_with(o)) }
pub fn now() -> String { chrono::Local::now().format("%Y-%m-%dT%H:%M%:z").to_string() }
/// A folder only this login can look in.
pub fn folder(d: &Path) { use std::os::unix::fs::DirBuilderExt; let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(d); }

/// Runs the small helper on another machine: sends it along, runs it, and takes it away again. Gives back what it said, or why not.
/// The script has no single quotes and no backslashes in it, so that every kind of shell reads it the same way.
const SCRIPT: &str = r#"case $(uname -s)-$(uname -m) in Linux-x86_64) n=1;; Linux-aarch64) n=2;; *) echo no helper for $(uname -s) $(uname -m) >&2; exit 3;; esac; umask 077; t=; for d in "${XDG_RUNTIME_DIR:-/tmp}" /tmp /dev/shm "$HOME"; do t=$(mktemp -d "$d/atlas.XXXXXX" 2>/dev/null) || continue; echo : > "$t/ok"; chmod 700 "$t/ok"; "$t/ok" 2>/dev/null && break; rm -rf "$t"; t=; done; [ -n "$t" ] || { echo no folder to run in >&2; exit 4; }; bye() { rm -rf "$t"; }; trap bye EXIT; trap "exit 5" HUP INT TERM; if [ $n = 1 ]; then head -c SIZE | gzip -dc > "$t/look"; cat > /dev/null; else tail -c +NEXT | gzip -dc > "$t/look"; fi; chmod 700 "$t/look"; "$t/look" call "$1""#;
pub fn reach(ssh: &[String], args: &[&str], secs: u64) -> Result<String, String> {
    if HELPERS.iter().all(|h| h.is_empty()) { return Err("built without the helper".into()); }
    let script = SCRIPT.replace("SIZE", &HELPERS[0].len().to_string()).replace("NEXT", &(HELPERS[0].len() + 1).to_string()); let mut c = Command::new(&ssh[0]); c.args(&ssh[1..]).arg(format!("sh -c '{script}' atlas {}", b64(json!(args).to_string().as_bytes())));
    let r = start(c, Some(HELPERS.concat()), secs).map_err(|e| e.to_string())?; if r.late { Err("timed out".into()) } else if r.code != 0 { Err(r.err) } else { Ok(r.text()) }
}

fn pic(p: &Value) -> bool { p.as_str().is_some_and(|p| rx!(r"\Adata:image/(png|jpeg|webp|x-icon|svg\+xml);base64,\S*\z").is(cutoff(p, 60).split_inclusive(',').collect::<String>().as_str()) && p.split_once(',').is_some_and(|x| !x.1.is_empty() && x.1.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)))) }
/// What another machine sent goes on the page, so pictures must be pictures and numbers must be numbers. Nothing when it is not the shape it should be.
pub fn tidy(mut d: Value) -> Option<Value> {
    d.get_mut("logos")?.as_object_mut()?.retain(|_, p| pic(p)); let _ = (d.get("machine")?.get("name")?.as_str()?, d.get("machine")?.get("ips")?.as_array()?, d.get("units")?.as_array()?, d.get("ports")?.as_object()?);
    for o in d.get_mut("projects")?.as_array_mut()? {
        let o = o.as_object_mut()?; if o.b("icon") && !pic(o.v("icon").v("pic")) { o.insert("icon".into(), Value::Null); } for k in ["lines", "hidden"] { if let Some(v) = o.get(k) && !v.is_i64() && !v.is_u64() { return None; } }
        if let Some(f) = o.get("files") { let f: Option<Vec<Value>> = f.as_array()?.iter().map(|f| { let p: Option<Vec<Value>> = at(f, 3).as_array()?.iter().map(|p| Some(json!([said(at(p, 0)), at(p, 1).as_i64()?]))).collect(); Some(json!([said(at(f, 0)), at(f, 1).as_i64()?, said(at(f, 2)), p?])) }).collect(); o.insert("files".into(), json!(f?)); }
    } Some(d)
}
/// A machine that is asleep keeps its last look, but not what was closed since. A project with a closed folder in it closes whole until the next look.
pub fn shutold(mut s: Value, closed: &[String]) -> Value {
    if closed.is_empty() { return s; } let low = probe::low; let homes = s.strs("home"); let slash = |p: &str| format!("{}/", p.trim_end_matches('/'));
    let plain = |c: &str| -> String { // as that machine writes it. When its home folder is not known, a full path could be anywhere in it
        if !c.starts_with('/') { return low(c); } if homes.is_empty() || homes.iter().any(|h| slash(h).starts_with(&slash(c))) { return "~".into(); }
        low(&homes.iter().find_map(|h| c.strip_prefix(&slash(h))).map_or(c.to_string(), |r| format!("~/{r}")))
    };
    let shut: HashSet<String> = closed.iter().flat_map(|c| [plain(c), low(c)]).collect(); let under = |p: &str| { let p = format!("{}/", low(p)); shut.iter().any(|c| p.starts_with(&slash(c)) || !c.contains('/') && p.contains(&format!("/{c}/"))) }; let any = |v: &Value, k: &str| v.strs(k).iter().any(|p| under(p));
    for o in s.get_mut("projects").and_then(|p| p.as_array_mut()).into_iter().flatten() {
        let p = format!("{}/", low(o.s("path"))); let names: Vec<String> = o.l("files").iter().map(|f| format!("/{}", low(st(at(f, 0))))).collect();
        if under(o.s("path")) || any(o, "from") || shut.iter().any(|c| c.starts_with(&p) || !c.contains('/') && names.iter().any(|f| f.contains(&format!("/{c}/")))) { *o = json!({"path": o["path"], "git": o.b("git"), "shut": "you closed it"}); }
    }
    if s.get("housefrom").is_none() || any(&s, "housefrom") { s["house"] = json!([]); }
    if let Some(Value::Array(u)) = s.get_mut("units") { u.retain(|u| !under(if u.s("scope") == "user" { "~/.config/systemd/user" } else { "/etc/systemd/system" })); for u in u { if u.get("from").is_none() || under(u.s("runs")) || any(u, "paths") || any(u, "from") { u["jobs"] = json!([]); u["bodyhosts"] = json!([]); } } }
    s
}
/// What came of signing in.
pub enum Key { Bad(Vec<String>), Check { check: String, pin: String } }
type Say<'a> = &'a (dyn Fn(String) + Sync);
pub fn quiet(_: String) {}

pub struct Atlas { pub data: PathBuf, lock: ReentrantMutex<()> }
impl Atlas {
    pub fn new(data: PathBuf) -> Atlas { Atlas { data, lock: ReentrantMutex::new(()) } }
    /// ATLAS_DATA, else a folder called data beside the program, else the usual place for such things. Until that place is there, a program
    /// built in the repo uses the data folder that the Python version kept in it, so that what was closed stays closed.
    pub fn usual() -> Atlas {
        let set = |k: &str| std::env::var_os(k).filter(|x| !x.is_empty()).map(PathBuf::from); if let Some(d) = set("ATLAS_DATA") { return Atlas::new(d); }
        let exe = std::env::current_exe().unwrap_or_default(); let beside = exe.with_file_name("data"); if exe.is_absolute() && beside.is_dir() { return Atlas::new(beside); }
        let usual = set("XDG_DATA_HOME").unwrap_or_else(|| PathBuf::from(home()).join(".local/share")).join("atlas");
        let old = exe.parent().filter(|d| d.ends_with("target/release") || d.ends_with("target/debug")).and_then(|d| Some(d.parent()?.parent()?.join("data"))).filter(|d| [BOOK, "scan.json"].iter().any(|f| d.join(f).is_file()));
        Atlas::new(old.filter(|_| !usual.exists()).unwrap_or(usual))
    }
    pub fn load(&self, name: &str) -> Value { std::fs::read(self.data.join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }
    pub fn book(&self) -> Obj { obj(self.load(BOOK)) }
    fn save(&self, name: &str, d: &Value) { folder(&self.data); if let Err(e) = labels::save(&self.data.join(name), &if name == BOOK { serde_json::to_string_pretty(d).unwrap() } else { d.to_string() }) { eprintln!("{name} could not be saved: {e}"); } }

    // ---- looking
    fn nearby(&self, a: &Obj, old: &Value, say: Say) -> Value { // everything the person allowed it to find
        let listen = yes(a, "access:listen"); let (mut m, mut v) = around::look(yes(a, "access:tailscale"), listen); let slept = old.v("machines"); let cross = |x: &Value, ips: &HashSet<String>| x.l("ips").iter().any(|i| ips.contains(st(i))); let set = |x: &Value| -> HashSet<String> { x.strs("ips").into_iter().collect() };
        if listen && !v.iter().any(|d| d.s("kind") != "phone") && !truthy(slept) { v = around::look(yes(a, "access:tailscale"), true).1; } // devices answer when they feel like it
        let mut known: HashSet<String> = m.iter().map(|m| m.s("name").to_lowercase()).collect(); known.insert(hostname().to_lowercase()); if yes(a, "access:ssh") { m.extend(access::sshnames().into_iter().filter(|n| !known.contains(&n.to_lowercase())).map(|n| json!({"name": n, "address": n, "os": "", "on": true, "ips": [], "canlook": true, "via": "ssh"}))); }
        let ips: HashSet<String> = m.iter().chain(&v).flat_map(set).chain(old.o("machines").flat_map(|s| set(s.1.v("machine")))).collect();
        for k in a.iter().filter(|x| x.1 == "yes").filter_map(|x| x.0.strip_prefix("lan:")) {
            let l = access::walk(k); say(format!("{k}: {} devices answered", l.len()));
            for d in l { let mine = set(&d); if cross(&d, &ips) { for x in v.iter_mut() { if cross(x, &mine) { x["ports"] = d["ports"].clone(); } } continue; } // already known by a better name
                if d.b("ssh") { let ip = st(at(d.v("ips"), 0)); m.push(json!({"name": if access::good(d.s("name")) { d.s("name") } else { ip }, "address": ip, "os": "", "on": true, "ips": d["ips"], "canlook": true, "via": "lan"})); } v.push(d); }
        }
        for d in old.v("around").l("devices") { // one that is asleep now is still in the house
            let via = d.s("via"); let way = if via.is_empty() { yes(a, if d.s("kind") == "phone" { "access:tailscale" } else { "access:listen" }) } else { yes(a, &format!("lan:{via}")) }; let mine = set(d); if way && d.s("kind") != "smart" && !v.iter().any(|x| x.v("name") == d.v("name") || cross(x, &mine)) { let mut d = d.clone(); d["quiet"] = json!(true); v.push(d); }
        } json!({"machines": m, "devices": v})
    }
    fn signed(&self, near: &Value, old: &Value) -> Value { // asks each program the person gave a key for. A refused key is not tried again, since each try can set off a warning there
        let mut out = Obj::new(); let tvs: Vec<String> = near.l("devices").iter().filter(|x| x.s("kind") == "tv").map(|x| x.s("name").into()).collect();
        for app in signin::NAMES {
            let l: Vec<Value> = signin::kept(&self.data, app).iter().map(|k| {
                let url = k.s("url"); let was = old.v("signed").l(app).iter().find(|x| x.s("url") == url).cloned().unwrap_or(json!({})); if k.b("refused") { let mut w = was; w["url"] = json!(url); w["ok"] = json!(false); w["why"] = k["refused"].clone(); return w; }
                let mut r = if app == "proxmox" { signin::lookpve(url, k.s("key"), k.s("pin")) } else { signin::look(url, k.s("key"), &tvs) }; if r.why.is_empty() && !r.new.is_empty() { r.why = "Its certificate is new to me. Sign in again to check it.".into(); } if r.refused { let mut k = k.clone(); k["refused"] = json!(r.why); signin::keep(&self.data, app, k); }
                use std::net::ToSocketAddrs; let ips = Url::read(url).and_then(|u| (u.host.as_str(), 0).to_socket_addrs().ok().map(|i| { let mut i: Vec<String> = i.map(|i| i.ip().to_string()).collect(); i.sort(); i.dedup(); json!(i) })).unwrap_or_else(|| json!(was.l("ips"))); let ok = truthy(&r.data); json!({"url": url, "ips": ips, "ok": ok, "why": r.why, "data": if ok { &r.data } else { was.v("data") }})
            }).collect(); if !l.is_empty() { out.insert(app.into(), json!(l)); }
        } Value::Object(out)
    }
    /// The person's own key, from the page or the terminal. Agents have no tool for this.
    pub fn sign(&self, b: &Value) -> Key {
        let _l = self.lock.lock(); let bad = |t: &str| Key::Bad(vec![t.into()]); let app = b.s("app"); let t = |k: &str, n: usize| cutoff(&said(b.v(k)).split_whitespace().collect::<String>(), n).to_string(); if !signin::NAMES.contains(&app) { return bad("I can only sign in to Home Assistant and Proxmox so far."); } let pve = app == "proxmox";
        if b.b("forget") { signin::forget(&self.data, app, &if pve { t("url", 4000) } else { String::new() }); self.scan(&quiet); return Key::Bad(vec![]); } let url = match signin::address(&t("url", 300), app) { Ok(u) => u, Err(w) => return bad(&w) }; let mut key = t("key", 4000); let mut pin = String::new();
        let r = if pve {
            if !key.contains('!') { key = format!("{}={key}", t("id", 200)); } pin = t("pin", 64); if !rx!(r"\A[^\s!=:]+@[\w.-]+![\w.-]+=[0-9a-fA-F-]{36}\z").is(&key) { return bad("I need both parts: the token ID, like atlas@pve!map, and the secret, like 1234abcd-12ab-34cd-56ef-1234567890ab."); }
            let r = signin::lookpve(&url, &key, &pin); if !r.new.is_empty() && pin.is_empty() { return Key::Check { check: r.new.as_bytes().chunks(2).map(|c| std::str::from_utf8(c).unwrap().to_uppercase()).collect::<Vec<_>>().join(":"), pin: r.new }; } r
        } else { if !rx!(r"\A[\w.~+/=-]{20,4000}\z").is(&key) { return bad("That does not look like a key. It is one long line of letters and numbers."); } signin::look(&url, &key, &[]) };
        if !truthy(&r.data) { return bad(&r.why); } let mut k = json!({"url": url, "key": key}); if !pin.is_empty() { k["pin"] = json!(pin); } signin::keep(&self.data, app, k); self.scan(&quiet); Key::Bad(vec![]) // nothing is kept unless it worked
    }
    /// Looks at this machine and the ones that were allowed. False when nothing could be looked at.
    pub fn scan(&self, say: Say) -> bool {
        let a = self.book(); let old = self.load("scan.json"); let near = self.nearby(&a, &old, say); let mut got: IndexMap<String, Value> = IndexMap::new(); let mut no: IndexMap<String, (&str, &str)> = IndexMap::new(); let slept = old.v("machines");
        let names = |v: &str| a.iter().filter(|x| x.1 == v).filter_map(|x| x.0.strip_prefix("closed:")).map(String::from).collect::<Vec<_>>(); let mut closed = names("closed"); closed.extend(names("hide")); let arg = json!({"closed": closed, "opened": names("open"), "roots": a.l("folders")});
        let keep = |n: &str| shutold(slept[n].clone(), &closed); let told = |n: &str, d: &Value| say(format!("{n}: {} folders, {} jobs, {} open ports", d.l("projects").len(), d.l("units").len(), d.o("ports").count()));
        match std::panic::catch_unwind(|| probe::look(&arg)).ok().and_then(tidy) {
            Some(d) => { let n = d["machine"].s("name").to_string(); told(&n, &d); got.insert(n, d); }
            None => { let was = old.o("machines").find(|(_, s)| s.v("machine").s("name").to_lowercase() == hostname().to_lowercase()).map(|x| x.0.clone()); say(format!("this machine: It could not be looked at.{}", if was.is_some() { " Its last look is kept." } else { "" })); if let Some(n) = was { let k = keep(&n); got.insert(n, k); } }
        }
        let here: HashSet<String> = got.values().flat_map(|s| s["machine"].strs("ips")).collect(); let arg = arg.to_string(); // another machine is only visited after a yes
        let jobs: Vec<(String, Vec<String>)> = near.l("machines").iter().filter(|m| access::machine(&a, m.s("name")) && m.b("canlook") && access::good(m.s("name")) && access::good(m.s("address")) && !m.strs("ips").iter().any(|i| here.contains(i))).map(|m| (m.s("name").into(), access::SSH.iter().map(|x| x.to_string()).chain([m.s("address").to_string()]).collect())).collect();
        let r = each(&jobs, 16, |(n, ssh)| match reach(ssh, &["look", &arg], 240) { Err(e) => Err(access::why(&e)), Ok(t) => match serde_json::from_str(&t).ok().and_then(tidy) { Some(d) => { told(n, &d); Ok(d) } None => Err(access::why("")) } });
        for ((n, _), r) in jobs.into_iter().zip(r) { match r { Ok(d) => { got.insert(n, d); } Err(w) => { let was = slept.get(&n).is_some(); say(format!("{n}: {}{}", w.0, if was { " Its last look is kept." } else { "" })); no.insert(n.clone(), w); if was { let k = keep(&n); got.insert(n, k); } } } }
        if got.is_empty() { return false; }
        let order: Vec<String> = once(old.o("machines").map(|x| x.0).filter(|n| got.contains_key(*n)).chain(got.keys()).cloned()); let mut seen = HashSet::new(); // the same order each time, so every id stays the same
        let all: Obj = order.into_iter().filter_map(|n| { let s = got.shift_remove(&n)?; let mut ips = s["machine"].strs("ips"); ips.retain(|i| !["127.", "172.", "::1", "fe80"].iter().any(|p| i.starts_with(p))); ips.sort(); seen.insert((s["machine"].s("name").to_string(), ips)).then_some((n, s)) }).collect(); // one machine reached by two names is one machine
        let signed = self.signed(&near, &old); self.save("scan.json", &json!({"at": now(), "machines": all, "around": near, "refused": no.into_iter().map(|(k, v)| (k, json!([v.0, v.1]))).collect::<Obj>(), "signed": signed})); self.renew(say); true
    }
    fn renew(&self, say: Say) { if !yes(&self.book(), "access:logos") { return; } let (k, said) = logos::renew(self.chart(true).v("nodes").as_object().unwrap(), &KNOWN, &self.load("logos.json"), &logos::fetch); self.save("logos.json", &k); said.into_iter().for_each(say); } // logos from the internet, unless the person said no

    // ---- the map
    /// plain: the labels beside the things, not on them, which is what the page wants.
    pub fn chart(&self, plain: bool) -> Obj {
        let _l = self.lock.lock(); let mut s = self.load("scan.json"); if !s.v("machines").is_object() { self.scan(&quiet); s = self.load("scan.json"); } let a = self.book(); let none = Obj::new(); let ms = s.v("machines").as_object().unwrap_or(&none);
        let mut near = s.v("around").clone(); if let Some(Value::Array(m)) = near.get_mut("machines") { m.retain(|m| !ms.contains_key(m.s("name"))); } let mut d = brain::map(ms, &near, &a, s.v("signed")); d.insert("at".into(), s.v("at").clone()); d.insert("access".into(), json!(access::doors(&s, &a))); d.insert("colors".into(), KNOWN["colors"].clone());
        let own = labels::read(&self.data.join("labels.json")); let art = self.art(d["nodes"].as_object_mut().unwrap(), ms, &a, &own); d.insert("logos".into(), Value::Object(art)); d.insert("labels".into(), Value::Object(own)); if plain { d } else { read::wear(d) }
    }
    /// Gives back what was wrong, or nothing.
    pub fn label(&self, i: &str, new: &Obj) -> String {
        let _l = self.lock.lock(); let d = self.chart(false); let i = i.trim_start_matches('#'); let ic = new.s("icon"); let t = new.s("topic"); if !labels::there(d["nodes"].as_object().unwrap(), i) { return format!("There is no {i} on the map. Try: find <words>. A folder ends with /"); }
        if !ic.is_empty() && !ICONS.iter().any(|x| x == ic) && !ic.strip_prefix("logo:").is_some_and(|x| d["logos"].get(x).is_some()) { return format!("There is no icon called {ic}. Try: labels"); } if !t.is_empty() && d["colors"].get(t).is_none() { return format!("The colors are {}", d.o("colors").map(|x| x.0.as_str()).collect::<Vec<_>>().join(", ")); }
        folder(&self.data); labels::put(&self.data.join("labels.json"), i, new)
    }
    /// A logo for each thing: the icon in its own files, else the public collection, else what its own web page shows, else data/logos or an app of that name on this computer.
    fn art(&self, n: &mut Obj, s: &Obj, a: &Obj, own: &Obj) -> Obj {
        let kept = if yes(a, "access:logos") { self.load("logos.json") } else { Value::Null }; let names = logos::names(kept.v("list")); let key = logos::key; let mut have: IndexMap<String, PathBuf> = IndexMap::new(); let mut out = Obj::new(); let pic = |p: &Path, b: &[u8]| format!("data:image/{};base64,{}", if p.extension().is_some_and(|e| e == "svg") { "svg+xml" } else { "png" }, b64(b)); let stem = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        for d in ["/usr/share/pixmaps", "/usr/share/icons/hicolor/48x48/apps", "/usr/share/icons/hicolor/128x128/apps", "/usr/share/icons/hicolor/256x256/apps", "/usr/share/icons/hicolor/scalable/apps", &self.data.join("logos").to_string_lossy()] { for f in atlas_look::util::names(d) { let p = Path::new(d).join(&f); if p.extension().is_some_and(|e| e == "png" || e == "svg") { have.insert(key(&rx!(r"(^omarchy-|-bin$|-desktop$)").sub(&stem(&p), |_| String::new())), p); } } }
        let snap = n.clone(); let read = |f: &PathBuf| -> Option<String> { if std::fs::metadata(f).ok()?.len() >= 60_000 { return None; } Some(pic(f, &std::fs::read(f).ok()?)) };
        for (i, x) in n.iter_mut() {
            let x = x.as_object_mut().unwrap(); if x.b("picked") { continue; } if let Some(p) = x.shift_remove("art") { let k = format!("own:{i}"); x.insert("logo".into(), json!(k)); x.insert("logofrom".into(), json!(format!("its own files, {}", p.s("file")))); out.insert(k, p["pic"].clone()); continue; }
            if let Some((k, p)) = logos::own(&snap[i], &snap, &KNOWN, &kept, &names) { x.insert("logofrom".into(), json!(if k.starts_with("list") { "the public logo collection" } else { "its own website" })); x.insert("logo".into(), json!(k)); out.insert(k, json!(p)); continue; }
            if x.b("logo") { let l = x.s("logo").to_string(); let (m, p) = l.rsplit_once(':').unwrap_or(("", &l)); let v = s.v(m).v("logos").v(p).clone(); out.insert(l, v); continue; } if !["service", "cloud", "app"].contains(&x.s("kind")) { continue; }
            let img = x.s("image"); let img = if img.contains('/') { key(&rx!(r"^.*/|[:@].*$").sub(img, |_| String::new())) } else { String::new() };
            for k in [key(x.s("name")), img] { if k.len() < 4 { continue; } if let Some(p) = have.get(&k).and_then(read) { x.insert("logo".into(), json!(k)); out.entry(k).or_insert(json!(p)); break; } }
        }
        for x in own.values() { if let Some(k) = x.s("icon").strip_prefix("logo:") && !out.contains_key(k) { let (m, p) = k.rsplit_once(':').unwrap_or(("", k)); let u = [kept.v("got").v(k).v("pic"), s.v(m).v("logos").v(p)].into_iter().find(|u| truthy(u)).cloned(); if let Some(u) = u { out.insert(k.into(), u); } } } // one you picked stays, also when nothing else uses it any more
        let mine = self.data.join("logos"); for f in have.values().filter(|f| f.starts_with(&mine)) { if let Some(p) = read(f) { out.entry(key(&stem(f))).or_insert(json!(p)); } } out // the rest of your own can still be picked
    }
    /// The text of one file on the map, for the box.
    pub fn code(&self, i: &str) -> Value {
        let s = self.load("scan.json"); let d = self.chart(false); let n = d["nodes"].as_object().unwrap(); let Some((m, folder, f)) = peek::known(n, i) else { return json!({"why": peek::why(n, i)}) }; let near = s.v("around").l("machines").iter().find(|x| x.s("name") == m);
        if near.is_some_and(|n| !access::good(n.s("address"))) { return json!({"why": "I cannot reach that machine now."}); }
        if near.is_none() && s.v("machines").v(&m).v("machine").s("name").to_lowercase() != hostname().to_lowercase() { return json!({"why": "I cannot reach that machine now."}); } peek::read(&folder, &f, near.map(|n| access::SSH.iter().map(|x| x.to_string()).chain([n.s("address").to_string()]).collect()))
    }

    // ---- answers
    /// "all" means everything on the list now. What that turns up is listed next time.
    pub fn allow(&self, what: &str, yes: bool) -> Vec<String> {
        let start = match what { "all" => "", "machines" => "machine:", "networks" => "lan:", w => return self.settle(&obj(json!({w: if yes { "yes" } else { "no" }}))) }; let d = self.chart(false); self.settle(&d.l("access").iter().filter(|x| x.b("ask") && x.b("on") != yes && x.s("id").starts_with(start)).map(|x| (x.s("id").into(), json!(if yes { "yes" } else { "no" }))).collect())
    }
    /// {id: value}. Gives back what was wrong with each refused one.
    pub fn settle(&self, pairs: &Obj) -> Vec<String> {
        let _l = self.lock.lock(); let d = self.chart(false); let mut a = self.book(); let mut bad = vec![]; let mut again = false;
        for (k, v) in pairs {
            let mut k = k.clone(); let (kind, rest) = { let (a, b) = k.split_once(':').unwrap_or((&k, "")); (a.to_string(), b.to_string()) }; let q = |k: &str| d.l("questions").iter().find(|q| q.s("id") == k); let v = if v.is_null() { None } else { Some(cutoff(&said(v), 400).to_string()) };
            if let Some(v) = &v && ["name", "icon", "topic"].contains(&kind.as_str()) { let w = self.label(&rest, &obj(json!({(if kind == "name" { "label" } else { &kind }): v}))); if !w.is_empty() { bad.push(format!("{k}: {w}")); } continue; } // your own label
            if kind == "closed" && q(&k).is_none() { // the same folder can be typed in many ways
                let p = norm(&expand(rest.trim())); let h = home(); k = format!("closed:{}", if p == h { "~".into() } else { p.strip_prefix(&format!("{h}/")).map_or(p.clone(), |r| format!("~/{r}")) }); if v.is_some() && !is_dir(&p) && self.load("scan.json").o("machines").count() < 2 { bad.push(format!("{k}: there is no such folder here")); continue; }
            }
            let Some(v) = v else { again |= opens(&k) && a.contains_key(&k); a.shift_remove(&k); continue }; if k == "folders" { a.insert(k, json!(v.split(',').map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>())); again = true; continue; }
            let way = kind == "access" || kind == "lan"; if way && (v != "yes" && v != "no" || kind == "lan" && !access::allowed(&rest) || kind == "access" && !d.l("access").iter().any(|x| x.s("id") == k)) { bad.push(format!("{k}: that is not a way in I can use. A network must be a private one of at most {} addresses, such as lan:192.168.1.0/24", access::MOST)); continue; }
            let free = way || kind == "machine" && v == "no" && q(&k).is_none() || kind == "closed" && ["closed", "hide", "open"].contains(&v.as_str()) && rx!(r"\Aclosed:(?:~|~?/[^\n]*)\z").is(&k); // any folder can be closed, asked about or not
            if !free { match q(&k) { None => if !(["what", "in", "show"].contains(&kind.as_str()) && d["nodes"].get(&rest).is_some()) { bad.push(format!("{k}: there is no such question")); continue; }, Some(q) => if q.s("kind") != "text" && !q.l("options").iter().any(|o| st(at(o, 0)) == v) { bad.push(format!("{k}: pick one of {}", q.l("options").iter().map(|o| st(at(o, 0))).collect::<Vec<_>>().join(", "))); continue; } } }
            again |= opens(&k) && a.s(&k) != v; a.insert(k, json!(v));
        } self.save(BOOK, &json!(a));
        if pairs.keys().any(|k| k.starts_with("closed:")) { self.shed(); }
        if again { self.scan(&quiet); } bad
    }
    /// Drops what was read from folders that are closed now, at once, whatever the next look meets.
    pub fn shed(&self) {
        let shut: Vec<String> = self.book().iter().filter(|x| x.1 == "closed" || x.1 == "hide").filter_map(|x| x.0.strip_prefix("closed:")).map(String::from).collect(); let mut s = self.load("scan.json");
        if let Some(Value::Object(m)) = s.get_mut("machines") { for x in m.values_mut() { *x = shutold(x.take(), &shut); } self.save("scan.json", &s); }
    }
    /// Adds a line, or takes one away.
    pub fn wire(&self, a: &str, b: &str, why: Option<&str>) -> &'static str {
        let _l = self.lock.lock(); let d = self.chart(false); let n = &d["nodes"]; if n.get(a).is_none() || n.get(b).is_none() { return "Both ends must be things on the map. Try: find <words>"; }
        let mut k = self.book(); let mut l: Vec<Value> = k.l("links").iter().filter(|l| (l.s("a"), l.s("b")) != (a, b)).cloned().collect(); l.push(match why { Some(w) => json!({"a": a, "b": b, "why": w}), None => json!({"a": a, "b": b, "no": true}) }); k.insert("links".into(), json!(l)); self.save(BOOK, &json!(k)); "Saved"
    }
}
