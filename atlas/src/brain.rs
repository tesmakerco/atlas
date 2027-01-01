//! Turns what the machines reported into one map: things, the lines between them with their proof, and the questions worth asking.
//! Every question carries the guess already in use, so an unanswered one never blocks anything.
use crate::signin::COUNT;
use atlas_look::{rx, util::{self, *}};
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub static KNOWN: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../known.json")).expect("known.json"));
static TOPICS: LazyLock<Vec<(Rx, String)>> = LazyLock::new(|| KNOWN.l("topics").iter().map(|t| (Rx::new(&format!("(?i){}", st(at(t, 0)))), st(at(t, 1)).into())).collect());
const ROOTS: [&str; 18] = ["projects", "code", "src", "dev", "repos", "git", "work", "docker", "stacks", "apps", "services", "containers", "compose", "home", "srv", "github", "workspace", "~"];
const SHELLS: [&str; 12] = ["claude", "adb", "code", "node", "bash", "zsh", "fish", "ssh", "cursor", "codex", "grok", "opencode"]; // a tool someone has open in a folder, not a service of that folder
const HOUSE: [(&str, &str, &str); 9] = [("light", "light", "bulb"), ("switch", "plug or switch", "plug"), ("climate", "thermostat", "sliders"), ("lock", "lock", "lock"), ("cover", "blind or door", "door"), ("vacuum", "vacuum", "broom"), ("camera", "camera", "camera"), ("fan", "fan", "snow"), ("router", "router", "wifi")];
const LOCAL: [&str; 5] = ["localhost", "127.0.0.1", "0.0.0.0", "::1", "host.docker.internal"];
const HOMEY: &str = r"\Ahome-?assistant\z";
/// Is this line in a file that acts on what it names? Other data files often only list things.
fn used(proof: &str) -> bool { rx!(r"(?i)\.(py|m?js|tsx?|jsx|rs|go|kt|java|swift|cs?|h|cpp|rb|php|lua|qml|sh|fish|html|vue|svelte|dart|ex|service|timer|socket|conf|ini|cfg|gd|nix)$|compose\.ya?ml$|(^|/)[^/.]+$|(config|settings|serve|options)[^/]*\.(json|toml|ya?ml)$").is(file_of(proof)) }
fn file_of(p: &str) -> &str { p.rsplit_once(':').map_or(p, |x| x.0) }
fn tool(n: &str) -> bool { SHELLS.contains(&n) || n == "nvim" }
pub fn slug(t: &str) -> String { let s = rx!(r"[^a-z0-9]+").sub(&t.to_lowercase(), |_| "-".into()); let s = s.trim_matches('-'); if s.is_empty() { "x".into() } else { s.into() } }
fn base(p: &str) -> &str { util::base(p.trim_end_matches('/')) }
fn plain(n: &str) -> String { if n.chars().any(char::is_lowercase) && !n.chars().any(char::is_uppercase) { upper1(n).replace(['-', '_'], " ") } else { n.into() } }
pub fn many(n: usize, w: &str) -> String { format!("{} {w}{}", commas(n as i64), if n == 1 { "" } else { "s" }) }
fn a_(w: &str) -> &'static str { if w.to_lowercase().starts_with(['a', 'e', 'i', 'o', 'u']) { "An" } else { "A" } }
fn end(hp: &str) -> (&str, &str) { hp.rsplit_once(':').unwrap_or(("", hp)) }
/// The name of a program in the address of its image.
fn image(i: &str) -> String { base(i.split('@').next().unwrap().split(':').next().unwrap()).to_lowercase() }
fn service<'a>(l: impl IntoIterator<Item = &'a str>) -> Option<&'static Value> { l.into_iter().find_map(|x| KNOWN["service"].get(x)) }
fn good(v: &Value) -> bool { match v { Value::Null => false, Value::String(s) => !s.is_empty(), Value::Array(a) => !a.is_empty(), Value::Object(o) => !o.is_empty(), _ => true } }
fn strs(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().map(said).collect() }
fn common(l: &[&str]) -> String { let Some(f) = l.first() else { return String::new() }; let n = l.iter().map(|x| f.chars().zip(x.chars()).take_while(|(a, b)| a == b).count()).min().unwrap(); cutoff(f, n).into() }
type Two = (String, String);
type Spot = (usize, usize, String); // a project, one of its compose files, and a service in it

#[derive(Clone)]
struct Link { why: String, proof: Vec<String>, sure: bool, quiet: bool }
/// One folder with code, as a machine reported it.
struct Project { o: Value, m: String, name: String, path: String, lives: bool, id: String }
/// One Docker service that is on the map.
struct Part { v: Value, id: String, m: String, o: usize, at: String }
struct Pick { o: usize, src: usize, l: Vec<usize> }

pub struct Map<'a> {
    s: &'a Obj, around: &'a Value, a: &'a Obj, n: Obj, l: IndexMap<Two, Link>, q: Vec<Value>, at: IndexMap<String, String>, unknown: IndexMap<String, i64>,
    tvs: Vec<String>, phones: Vec<String>, all: Vec<Project>, on: HashMap<String, Vec<usize>>, p: Vec<Pick>, port: HashMap<(String, i64), String>, byname: IndexMap<Two, String>, parts: Vec<Part>, units: HashMap<(String, usize), String>,
}
/// scans: {machine: what the look said}. around: other machines and devices.
pub fn map(scans: &Obj, around: &Value, answers: &Obj, signed: &Value) -> Obj {
    let mut m = Map { s: scans, around, a: answers, n: Obj::new(), l: IndexMap::new(), q: vec![], at: IndexMap::new(), unknown: IndexMap::new(), tvs: vec![], phones: vec![], all: vec![], on: HashMap::new(), p: vec![], port: HashMap::new(), byname: IndexMap::new(), parts: vec![], units: HashMap::new() };
    m.add("home", "Everything", "place", "", json!({})); m.machines(); m.devices(); m.projects(); m.running(); m.lines(); m.told(signed); m.house(); m.hosts(signed); m.tidy(); m.words(); m.topics(); m.data()
}
impl Map<'_> {
    // ---- small tools
    fn add(&mut self, i: &str, name: &str, kind: &str, inside: &str, more: Value) -> String {
        let i = slug(i); let mut j = i.clone(); let mut c = 2; while self.n.contains_key(&j) { j = format!("{i}-{c}"); c += 1; }
        let mut n = obj(json!({"id": j, "name": name, "kind": kind, "in": if inside.is_empty() { Value::Null } else { json!(inside) }})); n.extend(obj(more).into_iter().filter(|x| good(&x.1))); self.n.insert(j.clone(), Value::Object(n)); j
    }
    fn set(&mut self, i: &str, k: &str, v: impl Into<Value>) { if let Some(Value::Object(n)) = self.n.get_mut(i) { n.insert(k.into(), v.into()); } }
    fn has(&self, i: &str) -> bool { !i.is_empty() && self.n.contains_key(i) }
    fn n(&self, i: &str) -> &Value { self.n.v(i) }
    fn ask(&mut self, i: &str, text: String, options: &[Two], guess: &str, weight: i64, why: String, kind: &str) -> String { // the answer, or the guess
        let said = self.a.get(i).filter(|x| !x.is_null() && (kind == "text" || options.iter().any(|o| o.0 == st(x)))); if !self.q.iter().any(|q| q.s("id") == i) { self.q.push(json!({"id": i, "ask": text, "why": why, "kind": kind, "options": options, "guess": guess, "answer": said, "weight": weight})); } said.map_or(guess.into(), util::said)
    }
    fn pick(&mut self, i: &str, text: String, options: &[(&str, &str)], guess: &str, weight: i64, why: String) -> String { let o: Vec<Two> = options.iter().map(|o| (o.0.into(), o.1.into())).collect(); self.ask(i, text, &o, guess, weight, why, "pick") }
    fn link(&mut self, a: &str, b: &str, why: &str, proof: Vec<String>, sure: bool) {
        if a == b || !self.has(a) || !self.has(b) || self.a.b(&format!("unlink:{a}>{b}")) || self.ups(b).iter().any(|x| x == a) || self.ups(a).iter().any(|x| x == b) { return; }
        let l = self.l.entry((a.into(), b.into())).or_insert_with(|| Link { why: why.into(), proof: vec![], sure, quiet: false }); let new: Vec<String> = proof.into_iter().filter(|p| !l.proof.contains(p)).collect(); l.proof.extend(new); l.sure |= sure;
    }
    fn ups(&self, i: &str) -> Vec<String> { let (mut o, mut i) = (vec![], i); loop { i = self.n(i).s("in"); if i.is_empty() || o.len() > 99 { return o; } o.push(i.into()); } }
    fn kids(&self, i: &str) -> Vec<String> { self.n.iter().filter(|(_, x)| x.s("in") == i).map(|x| x.0.clone()).collect() }
    fn spot(&self, m: &str) -> String { self.at.get(m).cloned().unwrap_or_default() }

    // ---- machines and devices
    fn machines(&mut self) {
        for (m, s) in self.s { let x = s.v("machine"); let p = x.b("portable"); let name = x.s("name"); let i = self.add(m, if size(name) > 14 { name.split('-').next().unwrap() } else { name }, "machine", "home", json!({"shape": if p { "laptop" } else { "server" }, "what": format!("{}, running {}.", if p { "A laptop or tablet" } else { "A computer that stays in one place" }, x.s("os"))})); self.at.insert(m.clone(), i); }
        for d in self.around.l("machines") { if d.b("canlook") { self.pick(&format!("machine:{}", d.s("name")), format!("May I look at {} too?", d.s("name")), &[("yes", "Yes, look"), ("no", "No")], "no", 100, "It is on your private network. I would sign in with the key you already use and only read.".into()); } }
    }
    fn devices(&mut self) {
        let mine: HashSet<&str> = self.s.values().flat_map(|s| s.v("machine").l("ips")).map(st).collect(); let mut kinds: IndexMap<&str, Vec<&Value>> = IndexMap::new();
        for d in self.around.l("devices") {
            let (name, ips) = (d.s("name"), d.v("ips")); if d.l("ips").iter().any(|i| mine.contains(st(i))) || self.a.s(&format!("device-shown:{}", slug(name))) == "no" { continue; }
            match d.s("kind") { "tv" => { let i = self.add(name, name, "device", "home", json!({"shape": "tv", "what": d["what"], "ips": ips})); self.tvs.push(i); } "phone" => { let i = self.add(name, name, "device", "home", json!({"shape": "phone", "what": d["what"], "ips": ips})); self.phones.push(i); }
                "server" => { self.add(name, name, "machine", "home", json!({"shape": "server", "what": d["what"], "ips": ips, "ports": d.v("ports")})); } k => kinds.entry(k).or_default().push(d) }
        }
        if kinds.is_empty() { return; } kinds.sort_keys();
        let up = self.add("around the house", "Around the house", "place", "home", json!({"shape": "house", "what": "Devices that announce themselves on your home network."}));
        for (k, l) in kinds {
            if k == "smart" { if !self.s.values().any(|s| s.b("house")) { self.add("smart devices", "Lights, plugs and sensors", "device", &up, json!({"icon": "bulb", "what": format!("{} announcing on the network. Their names are kept out.", many(l.len(), "device"))})); } continue; } // Home Assistant knows them by name
            let b = if l.len() > 6 { self.add(&format!("{k} devices"), &if k == "device" { "Other devices".into() } else { plain(k) + "s" }, "group", &up, json!({"what": format!("{} of this kind.", many(l.len(), "device"))})) } else { up.clone() };
            for d in l { self.add(d.s("name"), d.s("name"), "device", &b, json!({"what": d["what"], "ips": d.v("ips"), "icon": if k == "speaker" { "sound" } else { "" }})); }
        }
    }

    // ---- projects
    fn projects(&mut self) {
        let mut copies: IndexMap<Two, Vec<usize>> = IndexMap::new(); let mut shut = vec![];
        for (m, s) in self.s {
            let mut lived: String = s.l("units").iter().flat_map(|u| u.l("paths")).map(st).collect::<Vec<_>>().join(" "); lived.push(' '); lived += &s.o("ports").filter(|p| truthy(p.1) && !tool(st(at(p.1, 0)))).map(|p| format!("{}/ ", st(at(p.1, 1)))).collect::<Vec<_>>().join(" "); let lived = lived.replace(' ', "/ "); let open = self.open(m);
            for o in s.l("projects") {
                let path = o.s("path").to_string(); let n = self.all.len(); self.on.entry(m.clone()).or_default().push(n);
                let lives = lived.contains(&format!("{path}/")) || s.b("has_docker") && o.l("compose").iter().flat_map(|c| c.o("services")).flat_map(|v| v.1.l("ports")).any(|p| at(p, 0).as_i64().is_some_and(|p| open.contains(&p)));
                self.all.push(Project { o: o.clone(), m: m.clone(), name: if path == "~" { "Home folder".into() } else { base(if o.b("as") { o.s("as") } else { &path }).into() }, lives, id: String::new(), path: path.clone() });
                if o.b("shut") { shut.push(n); continue; } if o.b("copyof") { continue; }
                let key = copies.iter().find(|(_, l)| l.iter().any(|q| self.same(n, *q))).map_or_else(|| (m.clone(), path), |x| x.0.clone()); copies.entry(key).or_default().push(n);
            }
        }
        for o in shut {
            let (x, name, path, m) = { let p = &self.all[o]; (p.o.clone(), p.name.clone(), p.path.clone(), p.m.clone()) }; if x.b("old") { continue; } let why = x.s("shut");
            let v = self.pick(&format!("closed:{path}"), format!("May I look inside {name}?"), &[("closed", "Keep it closed"), ("open", "Open it"), ("hide", "Leave it off the map")], "closed", 70, if why.contains("you") { "You closed it.".into() } else { format!("I kept it closed because {why}.") });
            if v != "hide" && !(why.starts_with("it holds") && path.matches('/').count() > 2) { let w = self.spot(&m); self.add(&name, &name, "closed", &w, json!({"shape": "folder", "icon": "lock", "what": format!("Closed: {why}. Nothing inside was read."), "path": path, "machine": m})); }
        }
        let mut bare: Vec<usize> = vec![];
        for mut l in copies.into_values() {
            let p = |i: usize| &self.all[i]; l.sort_by_key(|i| { let x = p(*i); (!x.lives, -x.o.s("last").replace('-', "").parse::<i64>().unwrap_or(0), !x.o.b("git")) });
            let src = top(l.iter().copied(), |i| { let x = p(*i); (x.o.v("when").as_f64().unwrap_or(0.0), x.o.s("last").to_string(), x.lives, x.o.i("lines")) }).unwrap(); let mut o = l[0]; let names = once(l.iter().map(|i| p(*i).m.clone())); let (s, name) = (p(src).o.clone(), p(o).name.clone());
            if s.i("lines") < 30 && !p(o).o.b("git") && !l.iter().flat_map(|i| p(*i).o.l("compose")).any(|c| c.b("services")) { bare.push(o); continue; }
            if s.v("mine").as_f64() == Some(0.0) && s.b("remote") && self.pick(&format!("theirs:{}", slug(&name)), format!("{name} looks like someone else's project. Show it?"), &[("no", "Leave it out"), ("yes", "Show it")], "no", 30, "None of its recent changes were saved under your name.".into()) == "no" { continue; }
            if names.len() > 1 && !s.b("android") {
                let lives: Vec<bool> = l.iter().map(|i| self.all[*i].lives).collect(); let opts: Vec<Two> = names.iter().map(|m| (m.clone(), m.clone())).collect(); let guess = self.all[o].m.clone(); let why = if self.all[o].lives { "Something from it is running there." } else { "That copy was changed most recently." };
                let pick = self.ask(&format!("home:{}", slug(&name)), format!("{name} is on {}. Where does it really live?", names.join(" and ")), &opts, &guess, if lives.contains(&true) && lives.contains(&false) { 40 } else { 65 }, why.into(), "pick"); o = *l.iter().find(|i| self.all[**i].m == pick).unwrap_or(&o);
            }
            self.p.push(Pick { o, src, l });
        }
        if !bare.is_empty() {
            let mut names: Vec<String> = bare.iter().map(|i| self.all[*i].name.clone()).collect(); names.sort(); names.dedup(); names.truncate(12);
            if self.pick("bare", format!("{} hold no code, only notes, pictures or data. Show them?", many(bare.len(), "folder")), &[("no", "Leave them out"), ("yes", "Show them")], "no", 35, names.join(", ")) == "yes" { self.p.extend(bare.into_iter().map(|o| Pick { o, src: o, l: vec![o] })); }
        }
        let place = |s: &Self, i: usize| -> Two { let p = &s.all[i]; (p.m.clone(), dir(&p.path).into()) }; let mut folder: HashMap<Two, usize> = HashMap::new(); let mut groups: HashMap<Two, String> = HashMap::new();
        for x in &self.p { let o = &self.all[x.o].o; if !o.b("android") && !(o.b("compose") && !o.b("lines")) { *folder.entry(place(self, x.o)).or_default() += 1; } }
        let mut order: Vec<usize> = (0..self.p.len()).collect(); order.sort_by(|a, b| self.all[self.p[*a].o].path.cmp(&self.all[self.p[*b].o].path));
        for x in order {
            let (oi, si, l) = { let p = &self.p[x]; (p.o, p.src, p.l.clone()) }; let d = place(self, oi); let (src, srcm) = (self.all[si].o.clone(), self.all[si].m.clone()); let (name, path, m) = { let o = &self.all[oi]; (o.name.clone(), o.path.clone(), o.m.clone()) }; let (mut up, mut kind) = (self.spot(&m), "project"); let b = base(&d.1).to_string();
            if src.b("android") { if let Some(u) = self.placed(&name, &src) { up = u; } kind = "app"; }
            else if folder.get(&d).is_some_and(|n| *n > 1) && !ROOTS.contains(&b.to_lowercase().as_str()) && !b.starts_with('_') { up = match groups.get(&d) { Some(g) => g.clone(), None => { let g = self.add(&format!("{b} folder"), &plain(&b), "group", &up, json!({"what": format!("Projects kept together in {}.", d.1), "path": d.1})); groups.insert(d.clone(), g.clone()); g } }; }
            let also: Vec<String> = l.iter().filter(|i| **i != oi).map(|i| { let p = &self.all[*i]; format!("{}:{}", p.m, p.path) }).chain(l.iter().flat_map(|i| { let p = &self.all[*i]; p.o.strs("others").into_iter().map(|q| format!("{}:{q}", p.m)).collect::<Vec<_>>() })).collect();
            let touched = l.iter().map(|i| self.all[*i].o.s("touched")).max().unwrap_or("").to_string(); let lang: Vec<&Value> = src.l("lang").iter().take(3).map(|x| at(x, 0)).collect();
            let i = self.add(&name, &name, kind, &up, json!({"path": path, "machine": m, "what": src.v("what"), "lines": src.v("lines"), "last": src.v("last"), "touched": touched, "lang": lang, "also": also, "branch": src.v("branch"), "code": if si != oi { json!([srcm, src["path"]]) } else { Value::Null }, "hidden": src.v("hidden"), "remote": src.v("remote"), "wrote": src.v("whatfrom")}));
            for x in &l { self.all[*x].id = i.clone(); } if src.b("icon") { self.set(&i, "art", src["icon"].clone()); }
            let code: Vec<Value> = src.l("files").iter().filter(|f| truthy(at(f, 2)) && truthy(at(f, 1))).cloned().collect(); if !code.is_empty() { self.set(&i, "files", code); self.set(&i, "ties", src.v("ties").clone()); }
        }
    }
    fn same(&self, a: usize, b: usize) -> bool {
        let (a, b) = (&self.all[a], &self.all[b]); if a.o.b("born") && b.o.b("born") { return a.o["born"] == b.o["born"]; } if a.m == b.m || a.name.to_lowercase() != b.name.to_lowercase() { return false; }
        let f = |p: &Project| -> HashSet<String> { p.o.l("files").iter().map(|f| st(at(f, 0)).to_string()).collect() }; let (x, y) = (f(a), f(b)); x.intersection(&y).count() * 2 >= x.len().min(y.len()).max(1)
    }
    fn placed(&mut self, name: &str, src: &Value) -> Option<String> { // an app for a TV or a phone sits on that device
        let tv = src.s("android") == "tv"; let mut l = if tv { self.tvs.clone() } else { self.phones.clone() }; let mut opts: Vec<Two> = self.tvs.iter().chain(&self.phones).map(|i| (i.clone(), self.n(i).s("name").to_string())).collect(); opts.push(("none".into(), "Not on a device".into())); if opts.len() == 1 { return None; }
        if src.s("android") == "phone" && let Some(c) = rx!(r"\b(Pixel (?:\d+\w?|Tablet|Fold)|iPhone \d+|iPad|Galaxy [A-Z]\w+)\b").get(src.s("what")) { // its own words name the phone, which beats a guess
            let w = c.g(1); let i = match opts.iter().find(|x| x.1.to_lowercase() == w.to_lowercase()) { Some(x) => x.0.clone(), None => { let i = self.add(w, w, "device", "home", json!({"shape": "phone", "what": format!("Named in the notes of {name}. I did not see it on the network.")})); self.phones.push(i.clone()); opts.insert(0, (i.clone(), w.into())); i } }; l = vec![i];
        }
        let guess = l.first().cloned().unwrap_or("none".into()); let v = self.ask(&format!("device:{}", slug(name)), format!("{name} is an app for {}. Which one is it on?", if tv { "a TV" } else { "a phone or tablet" }), &opts, &guess, if tv && l.len() == 1 { 45 } else { 60 }, "Its own files say what kind of screen it is for.".into(), "pick"); (v != "none").then_some(v)
    }

    // ---- what runs
    fn open(&self, m: &str) -> HashSet<i64> { self.s.v(m).o("ports").filter_map(|p| p.0.parse().ok()).collect() }
    fn logo(&self, m: &str, ports: &[i64]) -> Value { let l = self.s.v(m).v("logos"); ports.iter().find(|p| l.get(p.to_string()).is_some()).map_or(Value::Null, |p| json!(format!("{m}:{p}"))) }
    fn call(&mut self, m: &str, name: &str, i: &str) { self.byname.entry((m.into(), name.into())).or_insert(i.into()); }
    fn running(&mut self) {
        for (m, s) in self.s {
            if !s.b("has_docker") { continue; } // the recipes may be here, but nothing here can run them
            let mine = self.on.get(m).cloned().unwrap_or_default(); let mut seen: IndexMap<String, Vec<Spot>> = IndexMap::new(); let up = self.open(m); let bx: IndexMap<&str, &Value> = s.l("docker").iter().map(|r| (st(at(r, 0)), r)).collect(); let sure = !s.v("docker").is_null(); // it told us everything it has
            for o in &mine { for (ci, c) in self.all[*o].o.l("compose").iter().enumerate() { for (k, v) in c.o("services") { seen.entry(if v.b("called") { v.s("called") } else { k }.to_lowercase()).or_default().push((*o, ci, k.clone())); } } }
            let recipe = |s: &Self, x: &Spot| s.all[x.0].o.l("compose")[x.1].clone(); let mut full: IndexMap<String, &str> = IndexMap::new(); // the name compose gives when the recipe gives none
            for b in bx.keys() { for x in seen.values().flatten() { let d = base(dir(self.all[x.0].o.l("compose")[x.1].s("file"))).to_lowercase(); let k = x.2.to_lowercase(); let b_ = b.to_lowercase(); if b_ == format!("{d}-{k}-1") || b_ == format!("{d}_{k}_1") { full.insert(x.2.clone(), b); } } }
            let twice: IndexMap<String, Vec<String>> = seen.iter().map(|(n, l)| { let mut p: Vec<String> = l.iter().map(|x| self.all[x.0].path.clone()).collect(); p.sort(); p.dedup(); (n.clone(), p) }).collect(); let mut rival: IndexMap<Vec<String>, usize> = IndexMap::new(); for v in twice.values() { if v.len() > 1 { *rival.entry(v.clone()).or_default() += 1; } }
            let live = |s: &Self, o: usize| { let p = &s.all[o]; (p.o.b("git"), p.path.matches('/').count()) }; let mut tops: HashMap<Vec<String>, String> = HashMap::new(); let mut sets: IndexMap<String, Vec<(Vec<String>, usize, String)>> = IndexMap::new();
            for (t, n) in rival { let mut l: Vec<usize> = t.iter().filter_map(|p| mine.iter().copied().find(|o| self.all[*o].path == *p)).collect(); l.sort_by_key(|o| live(self, *o)); sets.entry(self.all[l[1]].path.clone()).or_default().push((t, n, self.all[l[0]].path.clone())); }
            for (b, l) in sets { let n = l.iter().map(|x| x.1).sum(); let an = if l.len() == 1 { l[0].2.clone() } else { dir(&l[0].2).to_string() }; let v = self.pick(&format!("stack:{}:{}", slug(m), slug(&b)), format!("The Docker setup for {} is in both {an} and {b}. Which one is used?", many(n, "service")), &[(&an, &an), (&b, &b)], &an, 55, "The other is then treated as a saved copy.".into()); for (t, _, a) in l { tops.insert(t, if v == b && v != an { b.clone() } else { a }); } }
            for (name, mut l) in seen.clone() {
                if sure && !bx.contains_key(name.as_str()) && !bx.keys().any(|b| l.iter().any(|x| { let k = x.2.to_lowercase(); let b = b.to_lowercase(); b.ends_with(&format!("-{k}-1")) || b.ends_with(&format!("_{k}_1")) })) { continue; }
                let t = tops.get(&twice[&name]); l.sort_by_key(|x| (Some(&self.all[x.0].path) != t, live(self, x.0))); let c = recipe(self, &l[0]); let (oi, _, k) = l.swap_remove(0); let v = c["services"][&k].clone(); let low = k.to_lowercase(); let img = v.s("image");
                let mut prt: Vec<i64> = v.l("ports").iter().filter_map(|p| at(p, 0).as_i64()).collect(); if prt.is_empty() { prt = [name.as_str(), &low, &base(img.split(':').next().unwrap()).to_lowercase()].iter().filter_map(|x| KNOWN["ports"].v(x).as_i64()).find(|p| up.contains(p)).into_iter().collect(); }
                let row = bx.get(name.as_str()).or_else(|| bx.get(full.get(&k)?)); let on = match row { Some(r) => if st(at(r, 2)) == "running" { "running" } else { "stopped" }, None if !sure && prt.iter().any(|p| up.contains(p)) => "running", None if !prt.is_empty() => "stopped", None => "" }; if on == "stopped" && !sure && self.all[oi].id.is_empty() { continue; }
                let short = image(img); let bits = rx!(r"[-_]").cut(&name); let ibits = if !img.contains('/') || !v.b("build") { rx!(r"[-_]").cut(&short) } else { vec![] }; let w = service([name.as_str(), &low, &short].into_iter().chain(bits.iter().copied()).chain(ibits));
                let mut home = self.all[oi].id.clone(); let o = self.all[oi].o.clone(); if home.is_empty() || o.i("lines") < 30 && o.l("compose")[0].o("services").count() > 1 || self.n(&home).v("lines").as_i64() == Some(0) { home = self.stack(m, oi); }
                let h = self.n(&home); let i = if self.has(&home) && !h.b("lines") && h.s("kind") == "project" && o.l("compose").iter().map(|x| x.o("services").count()).sum::<usize>() == 1 { self.set(&home, "kind", "service"); if name != k { self.set(&home, "name", name.as_str()); } home.clone() } else { self.add(&name, &name, "service", &home, json!({})) };
                let byname = service([name.as_str(), &low].into_iter().chain(bits)).is_some(); let about = c.s("about");
                let what = if let Some(w) = w && (byname || !v.b("says")) { format!("{}.", st(at(w, 0))) } else if v.b("says") { v.s("says").into() } else if !about.is_empty() { if c.o("services").count() == 1 { about.into() } else { format!("The {k} part of this: {about}") } } else { format!("The {k} part of {}. Nothing says more about it.", if self.has(&home) { self.n(&home).s("name") } else { &self.all[oi].name }) };
                let logo = self.logo(m, &prt); let homeonly = v.b("ports") && v.l("ports").iter().all(|p| truthy(at(p, 1))); for (a, b) in obj(json!({"what": what, "icon": w.map(|w| at(w, 1)), "image": img, "ports": prt, "up": on, "file": c["file"], "machine": m, "logo": logo, "homeonly": homeonly})) { if truthy(&b) { self.set(&i, &a, b); } }
                for q in &prt { self.port.insert((m.clone(), *q), i.clone()); } self.call(m, &low, &i); self.call(m, &name, &i); for q in v.strs("ips") { self.call(m, &q, &i); } self.parts.push(Part { v, id: i, m: m.clone(), o: oi, at: dir(c.s("file")).into() });
            }
            for (name, r) in &bx { // running, but no recipe for it was found
                let low = name.to_lowercase(); if seen.contains_key(&low) || full.values().any(|x| x == name) { continue; } let img = st(at(r, 1)); let short = image(img); let w = service([low.as_str(), &short].into_iter().chain(rx!(r"[-_]").cut(&low)));
                let mut prt: Vec<i64> = rx!(r":(\d+)->").all(st(at(r, 3))).iter().filter_map(|c| c.g(1).parse().ok()).collect(); prt.sort(); prt.dedup(); let (spot, logo) = (self.spot(m), self.logo(m, &prt));
                let i = self.add(name, name, "service", &spot, json!({"what": w.map_or("A container with no compose file that I could find.".into(), |w| format!("{}.", st(at(w, 0)))), "icon": w.map(|w| at(w, 1)), "image": img, "ports": prt, "logo": logo, "up": if st(at(r, 2)) == "running" { "running" } else { "stopped" }, "machine": m})); self.call(m, &low, &i); for q in prt { self.port.insert((m.clone(), q), i.clone()); }
            }
            self.units(m, s);
            for (x, q) in KNOWN.o("ports") { let q = q.as_i64().unwrap(); // a well-known program answering on its usual door, though nothing here says who started it
                if up.contains(&q) && !self.port.contains_key(&(m.clone(), q)) && !s.v("ports").b(&q.to_string()) { let w = service([x.as_str()]); let spot = self.spot(m); let i = self.add(x, x, "service", &spot, json!({"what": w.map(|w| format!("{}.", st(at(w, 0)))), "icon": w.map(|w| at(w, 1)), "ports": [q], "up": "running", "machine": m, "guess": true})); self.port.insert((m.clone(), q), i); } }
            for (q, p) in s.o("ports") {
                let Ok(q) = q.parse::<i64>() else { continue }; let d = st(at(p, 1)); if d.is_empty() || tool(st(at(p, 0))) || self.port.contains_key(&(m.clone(), q)) { continue; }
                if let Some(o) = top(mine.iter().map(|o| &self.all[*o]).filter(|o| !o.id.is_empty() && format!("{d}/").starts_with(&format!("{}/", o.path))), |o| size(&o.path)) { let i = o.id.clone(); let mut l = self.n(&i).l("ports").to_vec(); l.push(json!(q)); self.set(&i, "ports", l); self.set(&i, "up", "running"); self.port.insert((m.clone(), q), i); }
            }
        }
        for (m, s) in self.s { if !s.b("has_docker") { self.units(m, s); } }
    }
    fn stack(&mut self, m: &str, o: usize) -> String {
        if self.has(&self.all[o].id) { return self.all[o].id.clone(); } let (name, path) = (self.all[o].name.clone(), self.all[o].path.clone()); let k = format!("stack:{m}{path}");
        if !self.at.contains_key(&k) { let up = self.spot(m); let i = self.add(&name, &plain(&name), "group", &up, json!({"path": path, "what": format!("Services started together from {path}.")})); self.at.insert(k.clone(), i); } let i = self.spot(&k); self.all[o].id = i.clone(); i
    }
    fn units(&mut self, m: &str, s: &Value) {
        let u: Vec<(usize, &Value, &str)> = s.l("units").iter().enumerate().filter_map(|(n, u)| Some((n, u, u.s("name").strip_suffix(".service")?))).collect(); let timed: HashSet<&str> = s.l("units").iter().filter_map(|u| u.s("name").strip_suffix(".timer")).collect(); let mut mine = self.on.get(m).cloned().unwrap_or_default(); mine.sort_by_key(|o| std::cmp::Reverse(size(&self.all[*o].path))); let mut own: HashMap<&str, usize> = HashMap::new();
        for (_, x, n) in &u { if let Some(o) = mine.iter().find(|o| { let o = &self.all[**o]; !o.id.is_empty() && x.l("paths").iter().any(|p| { let p = st(p); format!("{p}/").starts_with(&format!("{}/", o.path)) || format!("{p}/").to_lowercase().contains(&format!("/{}/", o.name.to_lowercase())) && (p.starts_with("/opt") || p.starts_with("/srv")) }) }) { own.insert(n, *o); } }
        let head = |n: &str| n.split(['-', '_', '@']).next().unwrap().to_lowercase(); let mut first: HashMap<String, usize> = HashMap::new(); for (_, _, n) in &u { if !own.contains_key(n) { *first.entry(head(n)).or_default() += 1; } } let mut groups: HashMap<String, String> = HashMap::new();
        for (ui, x, full) in &u {
            let n = full.trim_end_matches('@'); let t = n.split(['-', '_']).next().unwrap().to_lowercase(); let o = own.get(full).copied(); let mut up = self.spot(m); let oid = o.map_or(String::new(), |o| self.all[o].id.clone());
            if o.is_some() { let h = self.n(&oid); if h.s("machine") == m && h.s("kind") != "app" { up = oid.clone(); } }
            else if first.get(&t).is_some_and(|c| *c > 2) { up = match groups.get(&t) { Some(g) => g.clone(), None => { let l: Vec<&str> = u.iter().map(|x| x.2).filter(|n| !own.contains_key(n) && head(n) == t).collect(); let p = common(&l); let p = p.trim_matches(['-', '_', '@']); let p = if p.is_empty() { &t } else { p }; let g = self.add(p, &plain(p), "group", &up, json!({"what": "Background jobs that belong together by name."})); groups.insert(t.clone(), g.clone()); g } }; }
            let on = match x.s("up") { "active" => "running", "failed" => "failed", _ if timed.contains(n) => "on a timer", _ if x.b("once") => "runs when needed", _ => "stopped" }; let low = n.to_lowercase(); let w = service([low.as_str()]);
            if self.n.values().any(|j| j.s("kind") == "service" && j.s("machine") == m && j.s("name").to_lowercase() == low) { continue; } // the same program, set up twice
            if let Some(o) = o && slug(n) == slug(&self.all[o].name) && up == oid { self.set(&up, "up", on); self.set(&up, "unit", x["name"].clone()); self.units.insert((m.into(), *ui), up); continue; }
            let i = self.add(n, n, "service", &up, json!({"what": if x.b("what") { x.v("what") } else { w.map_or(&Value::Null, |w| at(w, 0)) }, "icon": w.map(|w| at(w, 1)), "up": on, "unit": x["name"], "machine": m})); self.units.insert((m.into(), *ui), i.clone()); self.call(m, &low, &i); if o.is_some() && up != oid { self.link(&i, &oid, "runs code from", vec![x.s("name").into()], true); }
        }
    }

    // ---- lines
    /// What an address means, seen from one machine. It starts with "site:" when it is a website I do not know.
    fn host(&mut self, m: &str, h: &str, port: &str) -> Option<String> {
        let h = h.to_lowercase(); let h = h.trim_end_matches('.'); let q: Option<i64> = port.parse().ok(); let here = |s: &Self, x: &str| match q { Some(q) => s.port.get(&(x.to_string(), q)).cloned(), None => Some(s.spot(x)) }; if LOCAL.contains(&h) { return here(self, m); }
        for (x, s) in self.s { let c = s.v("machine"); let n = c.s("name").to_lowercase(); if h == n || h.split('.').next() == Some(&n) || c.l("ips").iter().any(|i| st(i) == h) { return here(self, x).or_else(|| Some(self.spot(x))); } }
        if let Some((i, _)) = self.n.iter().find(|(_, n)| n.l("ips").iter().any(|i| st(i) == h)) { return Some(i.clone()); } if let Some(i) = self.byname.get(&(m.to_string(), h.to_string())) { return Some(i.clone()); }
        if !h.contains('.') || rx!(r"\A(?:[\d.]+|.*\.(local|lan|internal|invalid|test|example|home|arpa|ts\.net)|\.+|.*\.\..*)\z").is(h) { return None; }
        let w: Vec<&str> = h.split('.').collect(); let last = |n: usize| w[w.len().saturating_sub(n)..].join("."); let two = last(2); if let Some(c) = [h, &last(3), &two].iter().find_map(|k| KNOWN["cloud"].get(k)) { return Some(self.cloud(st(at(c, 0)), st(at(c, 1)))); }
        if KNOWN.l("noise").iter().any(|x| h == st(x) || h.ends_with(&format!(".{}", st(x)))) || !rx!(r"\A[a-z0-9.-]+\.[a-z]{2,10}\z").is(h) || !matches!(port, "" | "443") { return None; } Some(format!("site:{two}"))
    }
    fn cloud(&mut self, name: &str, what: &str) -> String {
        if !self.at.contains_key("cloud") { let i = self.add("cloud", "Cloud", "place", "home", json!({"shape": "cloud", "what": "Things outside your home that your projects use."})); self.at.insert("cloud".into(), i); } let up = self.spot("cloud");
        let k = format!("cloud:{name}"); if !self.at.contains_key(&k) { let i = self.add(name, name, "cloud", &up, json!({"what": what, "shape": "cloud"})); self.at.insert(k.clone(), i); } self.spot(&k)
    }
    /// The id of a project, and the machine and the report of its newest copy.
    fn pair(&self, x: usize) -> (String, (String, Value)) { let p = &self.p[x]; let s = &self.all[p.src]; (self.all[p.o].id.clone(), (s.m.clone(), s.o.clone())) }
    fn lines(&mut self) {
        let mut sites: IndexMap<String, Vec<(String, Vec<String>)>> = IndexMap::new(); let paths: Vec<(String, String, String)> = self.s.keys().flat_map(|m| self.on.get(m).into_iter().flatten()).map(|o| &self.all[*o]).filter(|o| self.has(&o.id)).map(|o| (o.m.clone(), o.path.clone(), o.id.clone())).collect();
        for x in 0..self.p.len() {
            let (a, (sm, src)) = self.pair(x); if !self.has(&a) { continue; } let (om, si) = (self.all[self.p[x].o].m.clone(), self.p[x].src);
            for (hp, proof) in src.o("hosts") {
                let (h, q) = end(hp); let proof = strs(proof); let mut b = self.host(&om, h, q); if b.is_none() && LOCAL.contains(&h) && let Ok(q) = q.parse::<i64>() { b = self.s.keys().find_map(|m| self.port.get(&(m.clone(), q)).cloned()); }
                let Some(b) = b else { *self.unknown.entry(hp.clone()).or_default() += (LOCAL.contains(&h) || rx!(r"\A[\d.]+\z").is(h)) as i64; continue }; if let Some(s) = b.strip_prefix("site:") { sites.entry(s.into()).or_default().push((a.clone(), proof)); continue; }
                let real: Vec<String> = proof.iter().filter(|x| used(x)).cloned().collect(); if !real.is_empty() { self.link(&a, &b, "talks to", real.clone(), true); }
                let mut more = vec![]; for v in &self.parts { // the part of the project that is given that very file does the talking
                    if v.o != si && self.all[v.o].id != a || v.id == a || v.id == b { continue; } let mine: Vec<String> = v.v.l("mounts").iter().map(st).filter(|q| q.starts_with("./") || q.starts_with("../")).map(|q| rel(&join(&v.at, q), src.s("path"))).collect(); let own: Vec<String> = real.iter().filter(|x| mine.iter().any(|m| m == file_of(x))).cloned().collect(); if !own.is_empty() { more.push((v.id.clone(), own)); } }
                for (v, own) in more { self.link(&v, &b, "talks to", own, true); }
            }
            for (x, proof) in src.o("jobs") { let proof: Vec<String> = strs(proof).into_iter().filter(|q| used(q)).collect(); let x = x.to_lowercase(); let b = self.byname.get(&(om.clone(), x.clone())).or_else(|| self.byname.get(&(sm.clone(), x))).cloned(); if let Some(b) = b && !proof.is_empty() && self.n(&b).b("unit") { self.link(&a, &b, "checks or controls", proof, true); } }
            for (p, proof) in src.o("paths") { let proof: Vec<String> = strs(proof).into_iter().filter(|q| used(q)).collect(); if proof.is_empty() { continue; } if let Some(hit) = top(paths.iter().filter(|q| q.0 == sm && format!("{p}/").starts_with(&format!("{}/", q.1))), |q| size(&q.1)) { self.link(&a, &hit.2, "uses files from", proof, true); } }
        }
        let few = sites.len() <= 8; let mut sites: Vec<_> = sites.into_iter().collect(); sites.sort_by_key(|x| std::cmp::Reverse(x.1.len())); // unknown websites: one bubble for each only when few
        for (s, l) in sites { for (a, proof) in l { let c = if few { self.cloud(&s, "A website this code asks for something. I do not know it.") } else { self.cloud("Other websites", "Websites your code names that I have no words for.") }; self.link(&a, &c, "talks to", proof.iter().take(2).map(|p| format!("{p} ({s})")).collect(), false); } }
        let by = |s: &Self, m: &str, n: &str| s.byname.get(&(m.to_string(), n.to_string())).cloned(); let mut pairs: Vec<Two> = vec![]; for m in self.s.keys() { for (a, l) in KNOWN.o("usual") { for b in l.as_array().into_iter().flatten() { if let (Some(x), Some(y)) = (by(self, m, a), by(self, m, st(b))) { pairs.push((x, y)); } } } } pairs.retain(|p| !self.l.contains_key(p) && self.has(&p.0) && self.has(&p.1));
        if !pairs.is_empty() { // these keep their links in their own private settings, which are never opened
            let mut names: Vec<String> = pairs.iter().flat_map(|p| [&p.0, &p.1]).map(|i| self.n(i).s("name").to_string()).collect(); names.sort(); names.dedup(); let last = names.pop().unwrap();
            let v = self.pick("usual", format!("Are {} and {last} joined up the usual way?", names.join(", ")), &[("yes", "Yes, the usual way"), ("no", "No, leave those lines off")], "yes", 42, "They keep this in their own private settings, which I do not open. Until you say so, those lines are drawn as guesses.".into());
            let sure = self.a.b("usual"); if v == "yes" { for (a, b) in pairs { self.link(&a, &b, "usually asks", vec![if sure { "you said so" } else { "how these programs are normally set up" }.into()], sure); } }
        }
        let mut shared: IndexMap<Two, Vec<Two>> = IndexMap::new();
        for x in 0..self.parts.len() {
            let (v, id, m) = { let p = &self.parts[x]; (p.v.clone(), p.id.clone(), p.m.clone()) }; let file = vec![format!("{} compose file", self.all[self.parts[x].o].path)]; let net = v.s("net");
            for hp in v.strs("hosts") { let (h, q) = end(&hp); if (!LOCAL.contains(&h) || h == "host.docker.internal" || net == "host") && let Some(b) = self.host(&m, h, q) && !b.starts_with("site:") { self.link(&id, &b, "talks to", file.clone(), true); } }
            for n in v.strs("names") { if let Some(b) = by(self, &m, &n) { self.link(&id, &b, "names in its settings", file.clone(), false); } } for n in v.strs("needs") { if let Some(b) = by(self, &m, &n.to_lowercase()) { self.link(&id, &b, "cannot start without", vec!["depends_on in its compose file".into()], true); } }
            if let Some(n) = net.strip_prefix("service:").or_else(|| net.strip_prefix("container:")) && let Some(b) = by(self, &m, &n.to_lowercase()) { self.link(&id, &b, "gets its network from", vec!["network_mode in its compose file".into()], true); }
            for p in v.strs("mounts") { if rx!(r"\A/(mnt|media|data|srv|storage|tank|volume\d*|pool)/\w").is(&p) { shared.entry((m.clone(), p.split('/').take(3).collect::<Vec<_>>().join("/"))).or_default().push((id.clone(), p)); } }
        }
        for ((m, p), l) in shared { let n = l.iter().map(|x| &x.0).collect::<HashSet<_>>().len(); if n > 1 { let up = self.spot(&m); let d = self.add(base(&p), &p, "data", &up, json!({"icon": "disk", "shape": "disk", "what": format!("A disk or folder that {n} services share."), "path": p, "machine": m})); for (i, q) in l { self.link(&i, &d, "keeps files on", vec![q], true); } } }
        for (m, s) in self.s { for (n, u) in s.l("units").iter().enumerate() {
            let id = self.units.get(&(m.clone(), n)).cloned().unwrap_or_default();
            for (k, p) in [("hosts", "name"), ("bodyhosts", "runs")] { for hp in u.strs(k) { let (h, q) = end(&hp); if let Some(b) = self.host(m, h, q) && !b.starts_with("site:") { self.link(&id, &b, "talks to", vec![u.s(p).into()], true); } } }
            for x in u.strs("jobs") { if let Some(b) = by(self, m, &x.to_lowercase()) { self.link(&id, &b, "checks or controls", vec![u.s("runs").into()], true); } }
            for x in u.strs("after") { if let Some(b) = s.l("units").iter().position(|w| w.s("name") == x).and_then(|w| self.units.get(&(m.clone(), w)).cloned()) { self.link(&id, &b, "starts after", vec![u.s("name").into()], true); } }
        } }
    }

    // ---- the house
    fn house(&mut self) { // each light, plug and lock, from the list Home Assistant keeps in its own folder
        for (m, s) in self.s {
            if !s.b("house") { continue; } let me = self.byname.iter().find(|((x, n), i)| x == m && rx!(HOMEY).is(n) && self.has(i)).map_or(String::new(), |x| x.1.clone()); let proof = "Home Assistant's own list of devices"; let mut rooms: HashMap<String, String> = HashMap::new();
            let up = if self.has("around-the-house") { "around-the-house".into() } else { self.add("around the house", "Around the house", "place", "home", json!({"shape": "house"})) }; self.set(&up, "what", "Lights, plugs and other devices in the house. Home Assistant keeps the list.");
            let mut size: HashMap<&str, usize> = HashMap::new(); for d in s.l("house") { *size.entry(d.s("room")).or_default() += 1; }
            for d in s.l("house") {
                let (kind, name, model, maker, room) = (d.s("kind"), d.s("name"), d.s("model"), d.s("maker"), d.s("room")); let other = kind.replace('_', " "); let (word, icon) = HOUSE.iter().find(|x| x.0 == kind).map_or((other.as_str(), "plug"), |x| (x.1, x.2)); let mut b = up.clone();
                if !room.is_empty() && size[room] > 1 { b = match rooms.get(room) { Some(r) => r.clone(), None => { let r = self.add(&format!("room {room}"), room, "group", &up, json!({"icon": "door", "what": format!("{} in this room.", many(size[room], "device"))})); rooms.insert(room.into(), r.clone()); r } }; }
                let what = format!("{} {}{word}{}.{}", a_(if maker.is_empty() { word } else { maker }), if maker.is_empty() { String::new() } else { format!("{maker} ") }, if room.is_empty() { String::new() } else { format!(" in {room}") }, if !model.is_empty() && model != name { format!(" Model: {model}.") } else { String::new() });
                let i = self.add(name, name, "device", &b, json!({"icon": icon, "topic": if kind != "router" { "house" } else { "net" }, "what": what})); self.link(&me, &i, if kind == "router" { "watches" } else { "controls" }, vec![proof.into()], true);
            }
        }
    }
    fn told(&mut self, signed: &Value) { // what Home Assistant itself says it is joined to
        let h = at(signed.v("homeassistant"), 0); let d = h.v("data"); if !truthy(d) { return; } let j: HashSet<String> = d.strs("joins").into_iter().collect(); let k = &KNOWN["joins"]; let proof = || vec!["Home Assistant's own list".to_string()]; let ips = h.strs("ips");
        let mine: Vec<Two> = self.byname.iter().filter(|((_, n), i)| rx!(HOMEY).is(n) && self.has(i)).map(|((m, _), i)| (m.clone(), i.clone())).collect(); let here = mine.iter().find(|(m, _)| self.s.v(m).v("machine").l("ips").iter().any(|i| ips.iter().any(|x| x == st(i)))).or(mine.first()).map(|x| x.1.clone()); let me = here.unwrap_or_else(|| self.add("home-assistant", "Home Assistant", "service", "home", json!({"icon": "home"})));
        let parts: Vec<String> = COUNT.iter().filter(|(k, _)| d["count"].b(k)).map(|(k, w)| { let n = d["count"].i(k); if *w == "blind or door" { format!("{n} blinds or doors") } else { many(n as usize, w) } }).collect(); let mut near: Vec<&str> = k.o("near").filter(|x| j.contains(x.0)).map(|x| st(x.1)).collect(); near.sort(); near.dedup();
        self.set(&me, "what", format!("Runs the lights and devices in the house.{}{}", if parts.is_empty() { String::new() } else { format!(" It holds {}.", parts.join(", ")) }, if near.is_empty() { String::new() } else { format!(" It also speaks to {}.", near.join(", ")) }));
        for (k, name) in k.o("service") { if !j.contains(k) { continue; } let got: Vec<String> = self.byname.iter().filter(|((_, n), i)| n == st(name) && self.has(i)).map(|x| x.1.clone()).collect(); if got.len() == 1 { self.link(&me, &got[0], "is joined to", proof(), true); } }
        for (k, c) in k.o("cloud") { if j.contains(k) { let c = self.cloud(st(at(c, 0)), st(at(c, 1))); self.link(&me, &c, "is joined to", proof(), true); } }
        if k.strs("tv").iter().any(|t| j.contains(t)) { let on = d.strs("tvs"); for t in self.tvs.clone() { if on.iter().any(|n| n == self.n(&t).s("name")) { self.link(&me, &t, "controls", proof(), true); } } }
    }
    fn hosts(&mut self, signed: &Value) { // each virtual machine goes inside the server Proxmox says it runs on
        let short = |t: &str| slug(t.split('.').next().unwrap()); let mut moved: IndexSet<String> = IndexSet::new();
        let known = |s: &Self, moved: &IndexSet<String>, name: &str| { let l: Vec<&String> = s.n.iter().filter(|(i, n)| n.s("in") == "home" && !moved.contains(*i) && (n.s("kind") == "machine" || n.s("kind") == "device" && !["tv", "phone"].contains(&n.s("shape"))) && short(n.s("name")) == short(name)).map(|x| x.0).collect(); if l.len() == 1 { Some(l[0].clone()) } else { None } };
        for h in signed.l("proxmox") {
            let d = h.v("data"); if !truthy(d) { continue; } let ips = h.strs("ips"); let mut spot: HashMap<&str, String> = HashMap::new();
            for x in d.l("nodes") {
                let name = x.s("name"); let i = known(self, &moved, name).or_else(|| if d.l("nodes").len() == 1 { self.s.iter().find(|(_, s)| s.v("machine").l("ips").iter().any(|i| ips.iter().any(|x| x == st(i)))).map(|x| self.spot(x.0)) } else { None }).unwrap_or_else(|| self.add(name, name, "machine", "home", json!({"shape": "server"}))); let count = |k: &str| d.l("guests").iter().filter(|g| g.s("node") == name && g.s("kind") == k).count();
                let w = self.n(&i).s("what"); let t = format!("{}A Proxmox server with {} and {}.", if w.is_empty() { String::new() } else { format!("{}. ", w.trim_end_matches('.')) }, many(count("qemu"), "virtual machine"), many(count("lxc"), "container")); self.set(&i, "up", if x.b("up") { "running" } else { "stopped" }); self.set(&i, "what", t); moved.insert(i.clone()); spot.insert(name, i);
            }
            for g in d.l("guests") {
                let Some(up) = spot.get(g.s("node")).cloned() else { continue }; let name = g.s("name"); let i = known(self, &moved, name).unwrap_or_else(|| self.add(name, name, "machine", &up, json!({"shape": "server"}))); let w = self.n(&i).s("what").replace("A computer that stays in one place, running", "Runs");
                let t = format!("{}{}, number {}, on {}.", if w.is_empty() { String::new() } else { format!("{}. ", w.trim_end_matches('.')) }, if g.s("kind") == "qemu" { "A virtual machine" } else { "A Proxmox container" }, said(g.v("id")), g.s("node")); self.set(&i, "in", up); self.set(&i, "up", if g.b("up") { "running" } else { "stopped" }); self.set(&i, "what", t); moved.insert(i);
            }
        }
        if !moved.is_empty() { let l = std::mem::take(&mut self.l); self.l = l.into_iter().filter(|((a, b), _)| !self.ups(b).contains(a) && !self.ups(a).contains(b)).collect(); }
    }

    // ---- the end
    fn tidy(&mut self) {
        let mut out: HashMap<String, usize> = HashMap::new(); for ((a, _), l) in &self.l { if l.why == "uses files from" { *out.entry(a.clone()).or_default() += 1; } } for ((a, _), l) in &mut self.l { if out.get(a).is_some_and(|n| *n > 7) { l.quiet = true; if l.why == "uses files from" { l.why = "looks at".into(); } } } // something that names nearly every project is looking at them, not made of them
        for i in self.n.keys().cloned().collect::<Vec<_>>() { // a project with one service of the same name is one thing
            if self.n(&i).s("kind") != "project" { continue; } let kids: Vec<String> = self.kids(&i).into_iter().filter(|k| self.n(k).s("kind") == "service").collect(); if kids.len() != 1 || slug(self.n(&kids[0]).s("name")) != slug(self.n(&i).s("name")) { continue; }
            let k = self.n.shift_remove(&kids[0]).unwrap(); for a in ["ports", "up", "image", "file", "unit", "logo", "icon"] { if let Some(v) = k.get(a) { self.set(&i, a, v.clone()); } } let old = std::mem::take(&mut self.l); let to = |x: &String| if *x == kids[0] { i.clone() } else { x.clone() };
            for ((a, b), l) in &old { self.link(&to(a), &to(b), &l.why, l.proof.clone(), l.sure); } for (k, l) in &old { if l.quiet && let Some(x) = self.l.get_mut(k) { x.quiet = true; } }
        }
        for i in self.n.iter().filter(|x| x.1.s("kind") == "group").map(|x| x.0.clone()).collect::<Vec<_>>() { let kids = self.kids(&i); if kids.len() < 2 && !self.l.keys().any(|p| p.0 == i || p.1 == i) { let up = self.n(&i).v("in").clone(); for k in kids { self.set(&k, "in", up.clone()); } self.n.shift_remove(&i); } } // a group of one is that one
        self.crowd(); let a = self.a;
        for i in self.n.keys().cloned().collect::<Vec<_>>() {
            let own = |k: &str| Some(a.v(&format!("{k}:{i}"))).filter(|v| truthy(v)); if let Some(v) = own("name") { self.set(&i, "label", v.clone()); } // the real name stays
            let n = self.n(&i); if n.s("kind") == "service" && let Some(w) = [slug(n.s("name")), image(n.s("image"))].iter().find_map(|x| KNOWN["wide"].get(x)) { self.set(&i, "wide", w.clone()); }
            if let Some(v) = own("icon") { self.set(&i, "icon", v.clone()); self.n[&i].as_object_mut().unwrap().shift_remove("logo"); self.set(&i, "picked", true); }
            if self.n(&i).s("kind") == "project" && !self.n(&i).b("what") { let l: Vec<&str> = self.n.values().filter(|x| x.s("in") == i && x.s("kind") == "service").map(|x| x.s("name")).collect(); if !l.is_empty() { let t = format!("{} set up together: {}{}.", many(l.len(), "Docker service"), l[..l.len().min(8)].join(", "), if l.len() > 8 { " and more" } else { "" }); self.set(&i, "what", t); } } // nothing says what it is, so what it runs says it
            if let Some(v) = own("in") { let v = st(v); if self.has(v) && v != i && !self.ups(v).contains(&i) { self.set(&i, "in", v); } }
        }
        for i in self.n.keys().filter(|i| a.s(&format!("show:{i}")) == "no").cloned().collect::<Vec<_>>() { self.drop(&i); }
        for x in a.l("links") { let (p, q) = (x.s("a"), x.s("b")); if x.b("no") { self.l.shift_remove(&(p.to_string(), q.to_string())); } else { self.link(p, q, x.v("why").as_str().unwrap_or("uses"), vec!["you said so".into()], true); } } // lines a person or an agent added, or took away
    }
    fn bag(&mut self, i: &str, name: &str, l: &[String], inside: &str, word: &str, more: Value) -> String {
        let mut names: Vec<&str> = l.iter().map(|x| self.n(x).s("name")).collect(); names.sort(); let mut k = obj(json!({"what": format!("{}: {}{}.", many(l.len(), word), names[..names.len().min(6)].join(", "), if l.len() > 6 { " and more" } else { "" })})); k.extend(obj(more)); let b = self.add(i, name, "group", inside, Value::Object(k)); for x in l { self.set(x, "in", b.as_str()); } b
    }
    fn crowd(&mut self) { // with a lot of machines, the first screen shows sets of them
        let tops = self.kids("home"); let busy = tops.len() > 14;
        for (shape, name, word) in [("tv", "TVs", "TV"), ("phone", "Phones and tablets", "device")] { let l: Vec<String> = tops.iter().filter(|i| self.n(i).s("kind") == "device" && self.n(i).s("shape") == shape).cloned().collect(); if l.len() > if busy { 1 } else { 4 } { self.bag(&format!("all {name}"), name, &l, "home", word, json!({"shape": shape, "icon": shape})); } }
        let ms: Vec<String> = tops.into_iter().filter(|i| self.n(i).s("kind") == "machine").collect(); if ms.len() < 9 { return; } let at: HashMap<String, String> = self.at.iter().filter(|x| self.s.contains_key(x.0)).map(|(m, i)| (i.clone(), m.clone())).collect();
        let net = |s: &Self, i: &str| { let mut ips = match at.get(i) { Some(m) => s.s.v(m).v("machine").strs("ips"), None => s.n(i).strs("ips") }; ips.retain(|x| rx!(r"\A(?:192\.168\.|10\.|172\.(1[6-9]|2\d|3[01])\.)").is(x)); ips.sort_by_key(|x| !x.starts_with("192.168.")); ips.first().map_or(String::new(), |x| format!("{}.x", x.rsplit_once('.').map_or(x.as_str(), |x| x.0))) };
        let stem = |s: &Self, i: &str| s.n(i).s("name").to_lowercase().split(|c: char| matches!(c, '-' | '_' | '.') || c.is_numeric()).next().unwrap().to_string();
        let sets = |s: &Self, l: &[String], f: &dyn Fn(&Self, &str) -> String, least: usize| { let mut g: IndexMap<String, Vec<String>> = IndexMap::new(); for i in l { g.entry(f(s, i)).or_default().push(i.clone()); } g.retain(|k, v| !k.is_empty() && v.len() >= least); g };
        let (mut nets, mut stems) = (sets(self, &ms, &net, 1), sets(self, &ms, &stem, 2)); let all = ms.len(); let fits = |g: &IndexMap<String, Vec<String>>, share: f64| (2..=14).contains(&g.len()) && g.values().map(Vec::len).sum::<usize>() as f64 >= share * all as f64;
        let guess = if fits(&nets, 0.7) && nets.values().map(Vec::len).max().unwrap() as f64 <= 0.8 * all as f64 { "network" } else if fits(&stems, 0.5) { "name" } else { "none" };
        let how = self.pick("group", format!("How should I group your {all} machines?"), &[("network", "By network"), ("name", "By the first part of their names"), ("none", "Do not group them")], guess, 95, "So the first screen stays readable.".into()); if how == "none" { return; } let by = how == "network"; let f = || json!({"shape": "folder"});
        let mut l = std::mem::take(if by { &mut nets } else { &mut stems }); l.sort_keys(); for (k, l) in l { let b = self.bag(&format!("{} {k}", if by { "network" } else { "machines" }), &if by { format!("Network {k}") } else { plain(&k) }, &l, "home", "machine", f()); if by && l.len() > 16 { let mut g = sets(self, &l, &stem, 3); g.sort_keys(); for (s, v) in g { if v.len() < l.len() { self.bag(&format!("network {k} {s}"), &plain(&s), &v, &b, "machine", f()); } } } }
        let l: Vec<String> = ms.into_iter().filter(|i| self.n(i).s("in") == "home").collect(); if l.len() > 4 { self.bag("other machines", "Other machines", &l, "home", "machine", f()); }
    }
    fn drop(&mut self, i: &str) { for k in self.kids(i) { self.drop(&k); } self.n.shift_remove(i); self.l.retain(|k, _| k.0 != i && k.1 != i); }
    fn words(&mut self) {
        for i in self.n.keys().cloned().collect::<Vec<_>>() {
            let kind = self.n(&i).s("kind").to_string(); let a = self.a; let v = a.v(&format!("what:{i}")); let code = ["project", "app", "service"].contains(&kind.as_str()); let mine = truthy(v) && (code || ["device", "group", "data", "cloud"].contains(&kind.as_str())); if mine { self.set(&i, "what", v.clone()); self.set(&i, "wrote", "you or your agent"); }
            if code && (!self.n(&i).b("what") || self.n(&i).s("wrote") == "you or your agent") { let t = format!("What is {} for?", self.n(&i).s("name")); self.ask(&format!("what:{i}"), t, &[], "", if kind != "service" { 50 } else { 20 }, "Its own files do not say.".into(), "text"); }
        }
        self.q.sort_by_key(|q| (!q["answer"].is_null(), -q.i("weight"), q.s("id").to_string()));
    }
    fn topics(&mut self) { // what each thing is for, which is its color. The closest words win: its name, then its icon, then what it says about itself, then what it is in
        let mut done: HashMap<String, String> = HashMap::new(); let ids: Vec<String> = self.n.keys().cloned().collect(); for i in &ids { self.topic(i, &mut done); }
        for i in &ids { if done[i] == "other" && self.n(i).s("kind") == "group" { let mut c: IndexMap<String, usize> = IndexMap::new(); for k in self.kids(i) { *c.entry(done[&k].clone()).or_default() += 1; } if let Some((t, _)) = top(c, |x| x.1) { done.insert(i.clone(), t); } } } // a set with no words of its own takes the color most of it has
        for i in ids { let t = done[&i].clone(); self.set(&i, "topic", t); }
    }
    fn topic(&self, i: &str, done: &mut HashMap<String, String>) -> String {
        if let Some(t) = done.get(i) { return t.clone(); } done.insert(i.into(), String::new()); let n = self.n(i); let hit = |t: &str| TOPICS.iter().find(|x| x.0.is(t)).map_or("", |x| &x.1).to_string(); let (kind, shape, said) = (n.s("kind"), n.s("shape"), self.a.s(&format!("topic:{i}")));
        let t = if KNOWN["colors"].get(said).is_some() { said } else if n.b("topic") { n.s("topic") } else if kind == "machine" || kind == "place" || kind == "device" && shape == "phone" { "machine" } else if kind == "closed" { "closed" } else if shape == "tv" { "media" } else { match kind { "cloud" => "cloud", "data" => "store", "device" => "house", _ => "" } };
        let ways: [&dyn Fn() -> String; 6] = [&|| t.into(), &|| hit(&n.s("name").replace(['-', '_', '.'], " ")), &|| if kind == "app" && self.n(n.s("in")).s("shape") == "tv" { "media".into() } else { String::new() }, &|| KNOWN["icons"].s(n.s("icon")).into(), &|| hit(n.s("image").split_once('/').map_or(n.s("image"), |x| x.1).split('@').next().unwrap()), &|| hit(cutoff(n.s("what"), 120))];
        let mut t = ways.iter().map(|f| f()).find(|t| !t.is_empty()).unwrap_or_default(); if t.is_empty() { let up = n.s("in"); if ["project", "app", "group"].contains(&self.n(up).s("kind")) { t = self.topic(up, done); } } if t.is_empty() { t = "other".into(); } done.insert(i.into(), t.clone()); t
    }
    fn data(self) -> Obj {
        let links: Vec<Value> = self.l.into_iter().map(|((a, b), l)| { let mut v = json!({"a": a, "b": b, "why": l.why, "proof": l.proof, "sure": l.sure}); if l.quiet { v["quiet"] = json!(true); } v }).collect(); let unknown: Vec<String> = self.unknown.into_iter().filter(|x| x.1 > 0).map(|x| x.0).collect();
        obj(json!({"nodes": self.n, "links": links, "questions": self.q, "unknown": unknown}))
    }
}
