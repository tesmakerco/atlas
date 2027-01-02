//! What is in a closed or private folder is not opened, checked from outside in a made-up home folder.
use serde_json::{Value, json};
use std::{fs, os::unix::fs::{PermissionsExt, symlink}, path::{Path, PathBuf}, process::Command};

fn write(p: PathBuf, t: &str) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap(); }
fn compose(n: &str, port: u16) -> String { format!("services:\n  {n}:\n    image: example/{n}\n    ports:\n      - \"{port}:80\"\n") }
fn git(d: &Path, a: &[&str]) { assert!(Command::new("git").arg("-C").arg(d).args(a).status().unwrap().success()); }
struct Home(PathBuf);
impl Drop for Home { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
impl std::ops::Deref for Home { type Target = Path; fn deref(&self) -> &Path { &self.0 } }
impl Home {
    fn new(n: &str) -> Home {
        let h = Home(std::env::temp_dir().join(format!("atlas-closed-{}-{n}", std::process::id()))); let _ = fs::remove_dir_all(&h.0); let w = |f: &str, t: &str| write(h.join(f), t);
        w("work/finance/compose.yaml", &compose("secretledger", 9301)); w("work/shutbyme/compose.yaml", &compose("shutservice", 9302)); w("work/shop/compose.yaml", &compose("shopfront", 9303)); w("work/shop/app.py", &"print('http://openhost:9400')\n".repeat(40)); w("work/shop/parts/medical/compose.yaml", &compose("nestedprivate", 9304)); w("work/shop/parts/medical/a.py", "x = 'http://privatehost:9401'\n");
        w("work/shop/mine/compose.yaml", &compose("nestedclosed", 9305)); w("work/shop/mine/b.py", "x = 'http://closedhost:9402'\n"); git(&h.join("work/shop"), &["init", "-q"]); git(&h.join("work/shop"), &["add", "-A"]); h
    }
    fn look(&self, a: Value) -> String { self.look_(a, &std::env::var("PATH").unwrap()) }
    fn look_(&self, a: Value, path: &str) -> String { let r = Command::new(env!("CARGO_BIN_EXE_atlas-look")).args(["look", &a.to_string()]).env("HOME", &self.0).env("PATH", path).output().unwrap(); assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr)); String::from_utf8(r.stdout).unwrap() }
    fn s(&self, f: &str) -> String { self.join(f).to_string_lossy().into() }
}
fn has(t: &str, w: &[&str]) { for w in w { assert!(t.contains(w), "{w} is missing"); } }
fn hasnt(t: &str, w: &[&str]) { for w in w { assert!(!t.contains(w), "{w} is in it"); } }

#[test] fn not_in_the_result() {
    let h = Home::new("a"); let t = h.look(json!({"closed": ["~/work/shutbyme", "~/work/shop/mine"]})); has(&t, &["shopfront", "openhost"]); hasnt(&t, &["secretledger", "shutservice", "nestedprivate", "privatehost", "nestedclosed", "closedhost"]);
    let d: Value = serde_json::from_str(&t).unwrap(); let s = d["projects"].as_array().unwrap().iter().find(|o| o["path"].as_str().unwrap().ends_with("/shop")).unwrap(); assert_eq!(s["hidden"], 4);
}
#[test] fn not_even_opened() { // the system itself says which files were opened
    let h = Home::new("b"); let n = unsafe { libc::inotify_init1(libc::IN_NONBLOCK) }; assert!(n >= 0); let mut w = vec![]; for d in ["work/shop", "work/finance", "work/shutbyme", "work/shop/parts/medical", "work/shop/mine"] { let c = std::ffi::CString::new(h.s(d)).unwrap(); w.push((unsafe { libc::inotify_add_watch(n, c.as_ptr(), libc::IN_OPEN) }, d)); }
    h.look(json!({"closed": ["~/work/shutbyme", "~/work/shop/mine"]})); let mut b = vec![0u8; 1 << 16]; let mut seen = vec![];
    loop { let k = unsafe { libc::read(n, b.as_mut_ptr() as *mut _, b.len()) }; if k <= 0 { break; } let mut i = 0; while i < k as usize { let x = |o: usize| i32::from_ne_bytes(b[i + o..i + o + 4].try_into().unwrap()); let (wd, mask, len) = (x(0), x(4) as u32, x(12) as usize); if mask & libc::IN_ISDIR == 0 { seen.push((w.iter().find(|y| y.0 == wd).unwrap().1, String::from_utf8_lossy(&b[i + 16..i + 16 + len]).trim_end_matches('\0').to_string())); } i += 16 + len; } }
    unsafe { libc::close(n) }; assert!(seen.iter().any(|x| x.0 == "work/shop" && x.1 == "compose.yaml"), "{seen:?}"); assert!(seen.iter().all(|x| x.0 == "work/shop"), "{seen:?}");
}
#[test] fn a_job_script_in_a_closed_folder() {
    let h = Home::new("c"); write(h.join("work/finance/run.sh"), "#!/bin/sh\ncurl http://ledgerhost:9500\n"); write(h.join("work/shop/run.sh"), "#!/bin/sh\ncurl http://shophost:9501\n"); for (n, p) in [("a", "finance"), ("b", "shop")] { write(h.join(format!(".config/systemd/user/{n}.service")), &format!("[Service]\nExecStart={}/run.sh\n", h.s(&format!("work/{p}")))); } let t = h.look(json!({})); has(&t, &["shophost"]); hasnt(&t, &["ledgerhost"]);
}
#[test] fn however_it_is_typed() { let h = Home::new("d"); let p = h.s("work/shop"); for c in ["~/work/shop/", &p, &format!("{p}/"), "~/work/x/../shop", "SHOP", "~/Work/Shop"] { hasnt(&h.look(json!({"closed": [c]})), &["shopfront"]); } has(&h.look(json!({"opened": ["~/work/finance/"]})), &["secretledger"]); has(&h.look(json!({"opened": ["~/work/finance"]})), &["secretledger"]); }
#[test] fn private_file_names_say_nothing() { let h = Home::new("e"); write(h.join("work/plain/medical-notes.md"), "# Quietnote about something long enough\n"); write(h.join("work/plain/tax.py"), "\"\"\"Quietscript that does a thing long enough to keep.\"\"\"\n"); write(h.join("work/plain/compose.yaml"), &compose("plainone", 9308)); let t = h.look(json!({})); has(&t, &["plainone"]); hasnt(&t, &["Quiet"]); }
#[test] fn an_old_copy() { let h = Home::new("f"); write(h.join("work/shop-old/compose.yaml"), &compose("oldcopy", 9306)); hasnt(&h.look(json!({})), &["oldcopy"]); }
#[test] fn in_a_folder_of_backups() { // also deeper in it, unless it has git or the owner named the folder
    let h = Home::new("f2"); for (f, n) in [("backups/shop", "inbackups"), ("old/deep/er/shop", "deepinold"), ("work/Archive/shop", "inarchive")] { write(h.join(f).join("compose.yaml"), &compose(n, 9306)); } write(h.join("backups/kept/compose.yaml"), &compose("withgit", 9307)); git(&h.join("backups/kept"), &["init", "-q"]); git(&h.join("backups/kept"), &["add", "-A"]);
    let t = h.look(json!({})); has(&t, &["withgit", "shopfront"]); hasnt(&t, &["inbackups", "deepinold", "inarchive"]); for a in [json!({"roots": ["~/backups"]}), json!({"opened": ["~/backups"]})] { let t = h.look(a); has(&t, &["inbackups"]); hasnt(&t, &["deepinold", "inarchive"]); }
    write(h.join("backups/shop/old/compose.yaml"), &compose("oldinside", 9308)); hasnt(&h.look(json!({"roots": ["~/backups"]})), &["oldinside"]);
}
#[test] fn an_old_folder_in_a_project() { // left out without git. With git it was put there on purpose, and is part of the project
    let h = Home::new("f3"); write(h.join("work/plain/compose.yaml"), &compose("plainone", 9308)); write(h.join("work/plain/old/x.py"), "x = 'http://oldhost:9403'\n"); write(h.join("work/shop/archive/x.py"), "x = 'http://partofit:9404'\n"); git(&h.join("work/shop"), &["add", "-A"]); let t = h.look(json!({})); has(&t, &["plainone", "partofit"]); hasnt(&t, &["oldhost"]);
}
fn lamp(d: PathBuf, name: &str) { for (n, x) in [("device", json!({"devices": [{"id": "a", "name": name, "identifiers": [["hue", "1"]]}]})), ("entity", json!({"entities": [{"entity_id": "light.x", "device_id": "a"}]})), ("area", json!({"areas": []}))] { write(d.join(format!(".storage/core.{n}_registry")), &json!({"data": x}).to_string()); } }
#[test] fn home_assistant_in_its_usual_place() { let h = Home::new("g"); lamp(h.join("homeassistant"), "Closedlamp"); has(&h.look(json!({})), &["Closedlamp"]); hasnt(&h.look(json!({"closed": ["~/homeassistant"]})), &["Closedlamp"]); }
#[test] fn home_assistant_through_a_mount() { // an open compose file that points into a closed or a private folder, also by a link
    let h = Home::new("h"); let c = |m: &str| write(h.join("work/ha/compose.yaml"), &format!("services:\n  homeassistant:\n    image: homeassistant/home-assistant\n    volumes:\n      - {m}:/config\n")); lamp(h.join("work/finance/config"), "Privatelamp"); fs::create_dir(h.join("work/ha")).unwrap(); symlink(h.join("work/finance/config"), h.join("work/ha/link")).unwrap();
    for m in ["../finance/config", "./link"] { c(m); hasnt(&h.look(json!({})), &["Privatelamp"]); } lamp(h.join("work/ha/config"), "Openlamp"); c("./config"); has(&h.look(json!({})), &["Openlamp"]); hasnt(&h.look(json!({"closed": ["~/work/ha"]})), &["Openlamp"]);
}
#[test] fn links_out_of_an_open_project() {
    let h = Home::new("i"); let shop = h.join("work/shop"); write(h.join("work/finance/x.yml"), "a: http://linkedprivate:9601\n"); write(shop.join(".env"), "A=http://linkedsecret:9602\n"); write(h.join("notes/ok.yml"), "a: http://linkedfine:9603\n");
    for (n, to) in [("one.yml", h.join("work/finance/x.yml")), ("two.yml", shop.join(".env")), ("three.yml", h.join("notes/ok.yml")), ("four.yml", shop.join("parts/medical/a.py"))] { symlink(to, shop.join(n)).unwrap(); } git(&shop, &["add", "-A"]); let t = h.look(json!({})); has(&t, &["linkedfine"]); hasnt(&t, &["linkedprivate", "linkedsecret", "privatehost"]);
}
#[test] fn a_private_folder_added_by_hand() { let h = Home::new("j"); write(h.join("deep/legal/firm/compose.yaml"), &compose("addedbyhand", 9307)); has(&h.look(json!({"roots": ["~/deep/legal"]})), &["addedbyhand"]); }
#[test] fn git_settings_in_a_folder_start_nothing() {
    let h = Home::new("k"); let (hit, bad) = (h.s("started"), h.join("bad.sh")); write(bad.clone(), &format!("#!/bin/sh\ntouch {hit}\n")); fs::set_permissions(&bad, fs::Permissions::from_mode(0o755)).unwrap(); let b = bad.to_string_lossy(); for (k, v) in [("core.fsmonitor", &*b), ("log.showSignature", "true"), ("gpg.program", &b)] { git(&h.join("work/shop"), &["config", k, v]); } h.look(json!({})); assert!(!Path::new(&hit).exists());
}

/// One of everything that is read from a folder, with a word in it that shows it was read.
fn full(h: &Home) {
    let shop = h.join("work/shop"); write(shop.join("README.md"), "# Shop\n\nReadmeword is a sentence that says what this is.\n"); write(shop.join("run.sh"), "#!/bin/sh\ncurl http://scripthost:9501\nsystemctl start jobword.service\n"); write(h.join(".config/systemd/user/a.service"), &format!("[Unit]\nDescription=Plain\n[Service]\nExecStart={}/run.sh\n", shop.display()));
    lamp(shop.join("config"), "Lampword"); write(h.join("work/ha/compose.yaml"), "services:\n  homeassistant:\n    image: homeassistant/home-assistant\n    volumes:\n      - ../shop/config:/config\n"); let second = h.s("code/second");
    for a in [&["checkout", "-qb", "branchword"][..], &["remote", "add", "origin", "https://example.com/me/remoteword.git"], &["add", "-A"], &["-c", "user.name=a", "-c", "user.email=a@example.com", "commit", "-qm", "commitword"], &["worktree", "add", "-q", &second, "-b", "secondbranch"]] { git(&shop, a); } fs::remove_file(h.join("code/second/README.md")).unwrap();
}
const WORDS: [&str; 10] = ["Readmeword", "scripthost", "jobword", "Lampword", "branchword", "remoteword", "commitword", "secondbranch", "shopfront", "openhost"];
#[test] fn closed_at_every_level() {
    let h = Home::new("l"); full(&h); symlink(h.join("work/shop"), h.join("link")).unwrap(); symlink(h.join("work"), h.join("linkwork")).unwrap(); has(&h.look(json!({})), &["Readmeword", "scripthost", "jobword", "Lampword", "branchword", "remoteword", "shopfront", "openhost"]); let (me, up) = (h.s(""), h.parent().unwrap().to_string_lossy().into_owned());
    for c in ["~", "~/", me.trim_end_matches('/'), &me, &up, "/", "~/work", "~/work/", &h.s("work"), "~/work/shop", "~/Work/SHOP", "~/work/x/../shop", "~/link", "~/linkwork/shop"] {
        let t = h.look(json!({"closed": [c]})); hasnt(&t, &["Readmeword", "Lampword", "branchword", "remoteword", "commitword", "secondbranch"]); // the second copy has files of its own, but its history is kept in the closed one
        let mut d: Value = serde_json::from_str(&t).unwrap(); d["projects"].as_array_mut().unwrap().retain(|o| o["path"] != "~/code/second"); hasnt(&d.to_string(), &WORDS);
    }
}
#[test] fn a_part_of_a_project_closed() { let h = Home::new("m"); full(&h); let t = h.look(json!({"closed": ["~/work/shop/config"]})); has(&t, &["Readmeword"]); hasnt(&t, &["Lampword"]); }
#[test] fn a_folder_added_by_hand_closed() { // one outside the home folder, itself and the one above it
    let (h, x) = (Home::new("n"), Home::new("n-extra")); write(x.join("extra/thing/compose.yaml"), &compose("addedservice", 9311)); let (r, top) = (x.s("extra"), x.s("").trim_end_matches('/').to_string()); has(&h.look(json!({"roots": [r]})), &["addedservice"]); for c in [&r, &format!("{r}/"), &top, &format!("{r}/thing"), "/"] { hasnt(&h.look(json!({"roots": [r], "closed": [c]})), &["addedservice"]); }
}
#[test] fn closed_wins_from_opened() { hasnt(&Home::new("o").look(json!({"closed": ["~/work"], "opened": ["~/work/finance"]})), &["secretledger"]); }
#[test] fn accents_in_two_parts() { let h = Home::new("p"); write(h.join("work/caf\u{e9}/compose.yaml"), &compose("accentservice", 9312)); has(&h.look(json!({})), &["accentservice"]); hasnt(&h.look(json!({"closed": ["~/work/cafe\u{301}"]})), &["accentservice"]); }
fn program(d: &Path, n: &str, t: &str) { write(d.join(n), t); fs::set_permissions(d.join(n), fs::Permissions::from_mode(0o755)).unwrap(); }
#[test] fn nothing_is_asked_of_git_in_a_closed_home() {
    let h = Home::new("q"); full(&h); let (bin, mark) = (Home::new("q-bin"), h.s("asked")); program(&bin, "git", &format!("#!/bin/sh\necho x >> {mark}\n")); let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    h.look_(json!({"closed": ["~"]}), &path); assert!(!Path::new(&mark).exists()); h.look_(json!({}), &path); assert!(Path::new(&mark).exists());
}
#[test] fn the_last_container_without_a_door() { // Docker ends its line with an empty column
    let (h, bin) = (Home::new("r"), Home::new("r-bin")); fs::create_dir_all(h.join(".local/share/containers/storage")).unwrap(); for n in ["docker", "podman"] { program(&bin, n, "#!/bin/sh\nprintf 'one\\timg\\tUp\\t80/tcp\\ntwo\\timg\\tUp\\t\\n'\n"); }
    let d: Value = serde_json::from_str(&h.look_(json!({}), &format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()))).unwrap(); assert_eq!(d["docker"], json!([["one", "img", "Up", "80/tcp"], ["two", "img", "Up", ""]]));
}
#[test] fn people_phones_and_sensors_stay_out() {
    let h = Home::new("s"); let d = h.join("homeassistant"); let dev = |i: &str, n: &str, by: &str| json!({"id": i, "name": n, "identifiers": [[by, i]]}); let ent = |e: &str, d: &str| json!({"entity_id": e, "device_id": d});
    for (n, x) in [("device", json!({"devices": [dev("a", "Goodlamp", "hue"), dev("b", "Annasphone", "mobile_app"), dev("c", "Bedscale", "withings"), dev("d", "Halltemperature", "zha")]})), ("entity", json!({"entities": [ent("light.x", "a"), ent("switch.phone", "b"), ent("sensor.weight", "c"), ent("sensor.t", "d"), ent("person.anna", "b")]})), ("area", json!({"areas": []}))] { write(d.join(format!(".storage/core.{n}_registry")), &json!({"data": x}).to_string()); }
    write(d.join("automations.yaml"), "- trigger: sensor.automationword\n"); let t = h.look(json!({})); has(&t, &["Goodlamp"]); hasnt(&t, &["Annasphone", "Bedscale", "Halltemperature", "anna", "automationword"]);
}
