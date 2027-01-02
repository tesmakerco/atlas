//! The promises in the README, checked. No internet is needed: cargo test --release
use atlas::{access, core::{self, Atlas}, logos, net, peek, serve, signin};
use atlas_look::{icon, util::*, web::{self, Url}};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, io::{Read, Write}, net::TcpListener, os::unix::fs::{PermissionsExt, symlink}, path::{Path, PathBuf}, process::Command, sync::{Arc, LazyLock, Mutex}};

static HOME: LazyLock<PathBuf> = LazyLock::new(|| { let d = std::env::temp_dir().join(format!("atlas-promises-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); unsafe { std::env::set_var("HOME", &d) }; d }); // never the real home folder
fn fresh(n: &str) -> Atlas { Atlas::new(HOME.join(".data").join(n)) }
fn write(p: PathBuf, t: &str) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap(); }
fn one(k: &str, v: Value) -> Obj { obj(json!({k: v})) }

// ---- nothing beyond this machine before a yes
#[test] fn first_look() { // the whole program, where every way out leaves a mark
    let d = HOME.join("first"); let bin = d.join("bin"); let mark = d.join("mark"); for p in ["ssh", "tailscale", "avahi-browse", "nmap", "curl", "dns-sd", "ping", "arp-scan"] { let f = bin.join(p); write(f.clone(), &format!("#!/bin/sh\necho {p} >> {}\n", mark.display())); fs::set_permissions(f, fs::Permissions::from_mode(0o755)).unwrap(); }
    write(d.join(".ssh/config"), "Host nas\n  HostName 192.168.1.9\n"); let l = TcpListener::bind("127.0.0.1:0").unwrap(); let proxy = format!("http://{}", l.local_addr().unwrap()); let seen = Arc::new(Mutex::new(0)); let s = seen.clone(); std::thread::spawn(move || for _ in l.incoming() { *s.lock().unwrap() += 1; });
    let go = |a: &[&str]| { let r = Command::new(env!("CARGO_BIN_EXE_atlas")).args(a).env("HOME", &d).env("ATLAS_DATA", d.join("data")).env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap())).env("HTTPS_PROXY", &proxy).env("https_proxy", &proxy).output().unwrap(); assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr)); String::from_utf8(r.stdout).unwrap() };
    go(&["scan"]); let t = go(&["access", "--all"]); assert!(!t.contains("nas"), "{t}"); assert_eq!(fs::read_to_string(&mark).unwrap_or_default(), ""); assert_eq!(*seen.lock().unwrap(), 0);
    let a = Atlas::new(d.join("data")); let c = a.chart(false); assert!(c.l("access").iter().all(|x| !(x.b("on") && x.b("ask")))); assert!(a.settle(&one("access:logos", json!("no"))).is_empty());
}
#[test] fn an_agent_cannot_say_yes() {
    let a = fresh("agent"); a.chart(false); for (i, v) in [("access:logos", "yes"), ("access:later", "yes"), ("machine:nas", "yes"), ("lan:192.168.1.0/24", "yes"), ("closed:~/finance", "open"), ("folders", "/"), ("folders", "closed")] { assert!(serve::tool(&a, "answer", &json!({"id": i, "value": v})).unwrap().contains("the person has to do it"), "{i}"); } assert!(a.book().is_empty());
}
#[test] fn closing_is_saved_one_way() {
    let a = fresh("closing"); let d = HOME.join("code/thing"); write(d.join("compose.yaml"), "services:\n  thingservice:\n    image: example/thingservice\n    ports:\n      - \"9310:80\"\n"); a.chart(false); let scan = || fs::read_to_string(a.data.join("scan.json")).unwrap(); assert!(scan().contains("thingservice"));
    for t in ["~/code/thing/", &d.to_string_lossy(), "~/code/x/../thing"] { let k = format!("closed:{t}"); assert!(a.settle(&one(&k, json!("closed"))).is_empty()); assert_eq!(a.book().keys().filter(|k| k.starts_with("closed:")).collect::<Vec<_>>(), ["closed:~/code/thing"]); assert!(!scan().contains("thingservice")); a.settle(&one(&k, Value::Null)); assert!(scan().contains("thingservice")); }
    assert!(a.settle(&one("closed:~/code/typo", json!("closed")))[0].contains("no such folder"));
}
#[test] fn closed_while_a_machine_sleeps() { for c in ["~/a/shop", "~/a", "~/a/shop/sub", "shop", "sub"] { let t = core::shutold(json!({"projects": [{"path": "~/a/shop", "git": true, "files": [["sub/x.py", 1, "", []]], "what": "Words"}, {"path": "~/b", "what": "Kept"}]}), &[c.to_string()]).to_string(); assert!(!t.contains("Words") && t.contains("Kept"), "{c}"); } }
#[test] fn closing_home_is_saved() {
    let a = Atlas::new(HOME.join(".whole/data")); let d = HOME.join(".whole/home"); write(d.join("code/thing/compose.yaml"), "services:\n  thingservice:\n    image: example/thingservice\n"); let atlas = |w: &[&str]| { let r = Command::new(env!("CARGO_BIN_EXE_atlas")).args(w).env("HOME", &d).env("ATLAS_DATA", &a.data).output().unwrap(); assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout)); String::from_utf8(r.stdout).unwrap() }; let scan = || fs::read_to_string(a.data.join("scan.json")).unwrap();
    atlas(&["scan"]); let first = scan(); assert!(first.contains("thingservice")); let p = d.to_string_lossy(); for t in ["~", &p, &format!("{p}/")] { fs::remove_file(a.data.join(core::BOOK)).ok(); atlas(&["answer", &format!("closed:{t}"), "closed"]); assert_eq!(a.book().keys().collect::<Vec<_>>(), ["closed:~"]); assert!(!scan().contains("thingservice")); assert!(atlas(&["find", "home folder"]).contains("home-folder")); }
    fs::write(a.data.join("scan.json"), &first).unwrap(); a.shed(); assert!(!scan().contains("thingservice")); // before any new look
}
/// What a sleeping machine showed before, for a folder closed at every level.
#[test] fn closed_everywhere_while_a_machine_sleeps() {
    let t = HOME.join(".sleeps"); let d = t.join("home"); let extra = t.join("extra"); let shop = d.join("work/shop"); write(extra.join("thing/compose.yaml"), "services:\n  addedservice:\n    image: example/added\n"); write(shop.join("compose.yaml"), "services:\n  shopfront:\n    image: example/shop\n"); write(shop.join("README.md"), "# Shop\n\nReadmeword is a sentence that says what this is.\n"); write(shop.join("run.sh"), "#!/bin/sh\ncurl http://scripthost:9501\nsystemctl start jobword.service\n"); write(d.join(".config/systemd/user/a.service"), &format!("[Service]\nExecStart={}/run.sh\n", shop.display()));
    for (n, x) in [("device", json!({"devices": [{"id": "a", "name": "Lampword", "identifiers": [["hue", "1"]]}]})), ("entity", json!({"entities": [{"entity_id": "light.x", "device_id": "a"}]})), ("area", json!({"areas": []}))] { write(shop.join(format!("config/.storage/core.{n}_registry")), &json!({"data": x}).to_string()); } write(d.join("work/ha/compose.yaml"), "services:\n  homeassistant:\n    image: homeassistant/home-assistant\n    volumes:\n      - ../shop/config:/config\n");
    let a = Atlas::new(t.join("data")); write(a.data.join(core::BOOK), &json!({"folders": [extra]}).to_string()); let r = Command::new(env!("CARGO_BIN_EXE_atlas")).arg("scan").env("HOME", &d).env("ATLAS_DATA", &a.data).output().unwrap(); assert!(r.status.success()); let was = a.load("scan.json")["machines"].as_object().unwrap().values().next().unwrap().clone(); let words = ["Readmeword", "scripthost", "jobword", "Lampword", "shopfront"]; for w in words { assert!(was.to_string().contains(w), "{w}"); }
    let p = |p: &Path| p.to_string_lossy().into_owned(); let no = |c: &str, w: &[&str]| { let t = core::shutold(was.clone(), &[c.to_string()]).to_string(); for w in w { assert!(!t.contains(w), "{w} after closing {c}"); } }; for c in ["~", &p(&d), &p(&t), "/", "~/work", &p(&d.join("work")), "~/work/shop", "~/Work/SHOP", &p(&shop), "shop"] { no(c, &words); } no("~/work/shop/config", &["Lampword"]); for c in [&extra, &t, &extra.join("thing")] { no(&p(c), &["addedservice"]); } no("/", &["addedservice"]);
    let mut old = was.clone(); old.as_object_mut().unwrap().retain(|k, _| !["home", "housefrom"].contains(&k.as_str())); let t = core::shutold(old, &[p(&shop)]).to_string(); for w in words { assert!(!t.contains(w), "{w}, when its home folder is not known"); }
}
/// Someone who had the Python version builds this one in the same folder: what they closed there stays closed.
#[test] fn what_the_python_version_closed_stays_closed() {
    let t = HOME.join(".upgrade"); let repo = t.join("atlas"); let d = t.join("home"); let exe = repo.join("target/release/atlas"); write(d.join("code/thing/compose.yaml"), "services:\n  thingservice:\n    image: example/thingservice\n"); write(repo.join("data/answers.json"), "{\"closed:~/code/thing\": \"closed\"}");
    fs::create_dir_all(exe.parent().unwrap()).unwrap(); fs::copy(env!("CARGO_BIN_EXE_atlas"), &exe).unwrap(); let usual = d.join(".local/share/atlas");
    let scan = || { let r = Command::new(&exe).arg("scan").env("HOME", &d).env_remove("ATLAS_DATA").env_remove("XDG_DATA_HOME").output().unwrap(); assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr)); };
    scan(); assert!(!usual.exists()); assert!(!fs::read_to_string(repo.join("data/scan.json")).unwrap().contains("thingservice"));
    fs::create_dir_all(usual.parent().unwrap()).unwrap(); fs::rename(repo.join("data"), &usual).unwrap(); scan(); assert!(!repo.join("data").exists()); assert!(!fs::read_to_string(usual.join("scan.json")).unwrap().contains("thingservice")); // and after it is moved
}
#[test] fn an_odd_address_is_not_visited() {
    let a = fresh("odd"); write(a.data.join("scan.json"), &json!({"at": "2026-01-01T00:00", "refused": {}, "signed": {}, "around": {"devices": [], "machines": [{"name": "nas", "address": "-oProxyCommand=touch hit", "ips": [], "canlook": true}]}, "machines": {"nas": {"machine": {"name": "nas", "os": "Linux", "ips": []}, "units": [], "ports": {}, "logos": {}, "projects": [{"path": "~/code/shop", "git": true, "lines": 99, "files": [["a.py", 99, "Python", []]]}]}}}).to_string());
    assert_eq!(a.code("shop:a.py")["why"], "I cannot reach that machine now.");
}
#[test] fn one_name_on_three_machines() { // two different projects with one name, each on two machines: the answer for one says nothing about the other
    let a = fresh("names"); let p = |path: &str, born: &str, n: i64| json!({"path": path, "name": "shop", "git": true, "born": born, "lines": n, "files": [[format!("{born}.py"), n, "Python", []]], "touched": "2026-01-01", "last": "2026-01-01"}); let m = |n: &str, l: Vec<Value>| json!({"machine": {"name": n, "os": "Linux", "ips": []}, "units": [], "ports": {}, "logos": {}, "projects": l});
    write(a.data.join("scan.json"), &json!({"at": "2026-01-01T00:00", "refused": {}, "signed": {}, "around": {"devices": [], "machines": []}, "machines": {"desk": m("desk", vec![p("~/a/shop", "one", 100)]), "nas": m("nas", vec![p("~/a/shop", "one", 100), p("~/b/shop", "two", 900)]), "pi": m("pi", vec![p("~/b/shop", "two", 900)])}}).to_string());
    for answer in [None, Some("desk")] { if let Some(x) = answer { write(a.data.join(core::BOOK), &json!({"home:shop": x}).to_string()); } let r = Command::new(env!("CARGO_BIN_EXE_atlas")).args(["find", "shop"]).env("ATLAS_DATA", &a.data).output().unwrap(); let t = String::from_utf8_lossy(&r.stdout).into_owned(); assert!(r.status.success() && t.lines().filter(|l| l.ends_with("> shop. ") || l.ends_with("> shop.")).count() == 2, "{t}{}", String::from_utf8_lossy(&r.stderr)); }
}
#[test] fn only_home_networks() { for n in ["8.8.8.0/24", "10.0.0.0/8", "0.0.0.0/0", "::/0", "words"] { assert!(!access::allowed(n), "{n}"); } assert!(access::allowed("192.168.1.0/24")); }
/// The helper leaves nothing behind, whatever the shell, and what it is told cannot run as a command.
#[test] fn the_helper_cleans_up() {
    if core::HELPERS.iter().all(|h| h.is_empty()) { let e = core::reach(&["false".into()], &["look", "{}"], 5).unwrap_err(); assert_eq!(access::why(&e).1, "./build.sh"); } assert!(!core::HELPERS[0].is_empty(), "This one needs the helpers inside the program. Run ./build.sh once, then the tests."); let d = HOME.join("far"); let t = d.join("tmp"); fs::create_dir_all(&t).unwrap(); write(d.join("p/a.py"), "x = 1\n"); let p = d.join("p").to_string_lossy().into_owned();
    let (made, path) = (d.join("made"), std::env::var("PATH").unwrap()); let m = d.join("bin/mktemp"); write(m.clone(), &format!("#!/bin/sh\nPATH='{path}'; p=$(mktemp \"$@\") && echo \"$p\" >> '{}' && echo \"$p\"\n", made.display())); fs::set_permissions(m, fs::Permissions::from_mode(0o755)).unwrap(); // writes down every folder the helper makes
    let ssh: Vec<String> = ["env", &format!("PATH={}:{path}", d.join("bin").display()), &format!("XDG_RUNTIME_DIR={}", t.display()), &format!("HOME={}", d.display()), "sh", "-c"].map(String::from).into();
    let r = core::reach(&ssh, &["read", &p, "a.py"], 30).unwrap(); assert_eq!(serde_json::from_str::<Value>(&r).unwrap()["text"], "x = 1\n"); assert!(core::reach(&ssh, &["read", "'; touch hit; '", "$(touch hit)"], 30).unwrap().contains("why")); assert!(core::reach(&ssh, &["odd"], 30).is_err()); let made = fs::read_to_string(made).unwrap(); assert!(made.lines().count() >= 3 && made.starts_with(&*t.to_string_lossy()), "{made}"); for m in made.lines() { assert!(!Path::new(m).exists(), "{m} was left behind"); } assert_eq!(fs::read_dir(&t).unwrap().count(), 0); assert!(!Path::new("hit").exists());
}

// ---- logos
#[test] fn no_account_is_looked_up() { assert!(logos::want(&json!({"name": "thing", "kind": "service", "in": "home", "image": "ghcr.io/someone/thing:1"}), &Obj::new(), &json!({"cloud": {}}), &HashMap::new()).is_none()); }
#[test] fn stays_on_the_site() {
    let on = |u: &str| Url::read(u).is_some_and(|u| logos::on(&u, "example.com")); for u in ["https://example.com/a.png", "https://www.example.com/"] { assert!(on(u), "{u}"); } for u in ["http://example.com/", "https://other.com/", "https://example.com.other.com/", "https://badexample.com/", "https://192.168.1.1/", "https://me@example.com/", "https://example.com:8443/", "file:///etc/passwd"] { assert!(!on(u), "{u}"); }
}
#[test] fn an_icon_elsewhere_is_not_fetched() {
    let asked = Mutex::new(vec![]); logos::get("site", "example.com", &[], &|u, _, _| { let mut a = asked.lock().unwrap(); a.push(format!("{}://{}{}", u.scheme, u.host, u.ask())); Some(if a.len() == 1 { (br#"<link rel="icon" href="https://192.168.1.1/x.png"><link rel="icon" href="https://other.com/y.png">"#.to_vec(), Url::read("https://example.com/")?) } else { (vec![], u.clone()) }) }); assert_eq!(*asked.lock().unwrap(), ["https://example.com/", "https://example.com/favicon.ico"]);
}
#[test] fn a_drawing_that_runs_something() { assert!(icon::picture(format!("<svg xmlns='http://www.w3.org/2000/svg'><script>1</script>{}</svg>", " ".repeat(80)).as_bytes(), 100_000).is_none()); }

// ---- reading one file
#[test] fn stays_in_the_folder() {
    let t = HOME.join("peek1"); let d = t.join("p"); write(t.join("out.py"), "outside"); write(d.join(".env"), "A=1"); write(d.join("id_ed25519"), "x"); write(d.join("ok.py"), "fine"); write(d.join("medical/a.py"), "private"); symlink(t.join("out.py"), d.join("link.py")).unwrap(); symlink(d.join("medical/a.py"), d.join("b.py")).unwrap();
    let p = d.to_string_lossy(); assert_eq!(peek::read(&p, "ok.py", None)["text"], "fine"); for f in ["../out.py", "link.py", &t.join("out.py").to_string_lossy(), ".env", "id_ed25519", "b.py"] { assert!(peek::read(&p, f, None).get("text").is_none(), "{f}"); }
}
#[test] fn covers_secrets() {
    let made = ["hunter2hunter2".to_string(), format!("gh{}{}", "p_", "a1".repeat(12)), format!("sk{}{}", "-", "b2".repeat(12)), "letmein99".into()]; let d = HOME.join("peek2"); write(d.join("a.py"), &format!("password = \"{}\"\nx = \"{}\"\ny = \"{}\"\nz = \"postgres://me:{}@db:5432\"\nname = \"plain\"\n", made[0], made[1], made[2], made[3])); let r = peek::read(&d.to_string_lossy(), "a.py", None); let t = r["text"].as_str().unwrap(); assert!(t.contains("plain")); for w in &made { assert!(!t.contains(w), "{w}"); }
}
#[test] fn what_a_machine_sends_is_checked() {
    for (sent, want) in [("{\"text\": \"a\", \"hid\": \"<img src=x>\"}", None), ("{\"text\": \"a\", \"hid\": 2, \"more\": 1}", Some(json!({"text": "a", "hid": 2}))), ("[1]", None), ("\"x\"", None), ("{}", None)] { assert_eq!(peek::clean(sent), want, "{sent}"); }
    let m = |l: Value, f: Value| core::tidy(json!({"machine": {"name": "m", "ips": []}, "units": [], "ports": {}, "logos": l, "projects": [{"icon": {"pic": "javascript:1"}, "files": f}]})); let d = m(json!({"1": "x\" onerror=\"alert(1)", "2": "data:image/png;base64,AAAA"}), json!([["a", 1, "", [["f", 2]]]])).unwrap(); assert_eq!(d.o("logos").map(|x| x.0.as_str()).collect::<Vec<_>>(), ["2"]); assert!(d["projects"][0]["icon"].is_null()); assert!(m(json!({}), json!([["a", 1, "", [["f", "1\"><script>"]]]])).is_none());
}
#[test] fn no_file_from_a_closed_thing() { assert!(peek::known(&obj(json!({"x": {"kind": "closed", "path": "~/x", "machine": "m", "files": [["a.py", 1, "", []]]}})), "x:a.py").is_none()); }

// ---- a key stays in the home
#[test] fn addresses() { for u in ["http://8.8.8.8:8123", "https://1.1.1.1", "ftp://192.168.1.5", "http://me:pw@192.168.1.5"] { assert!(signin::address(u, "").is_err(), "{u}"); } assert_eq!(signin::address("192.168.1.5", "").unwrap(), "http://192.168.1.5:8123"); assert!(signin::address("http://192.168.1.5:8006", "proxmox").is_err()); }
#[test] fn checked_again_when_connected() { // a name that looked like home, but the line goes somewhere else: it is hung up before a word is said
    for ip in ["8.8.8.8", "2001:4860:4860::8888", "::ffff:8.8.8.8", "172.32.0.1"] { assert!(!signin::athome(ip.parse().unwrap()), "{ip}"); }
    let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = l.local_addr().unwrap().to_string(); let (say, heard) = std::sync::mpsc::channel(); std::thread::spawn(move || for mut s in l.incoming().flatten() { let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3))); let mut b = vec![0; 4000]; let n = s.read(&mut b).unwrap_or(0); say.send(String::from_utf8_lossy(&b[..n]).into_owned()).unwrap(); });
    let next = || heard.recv_timeout(std::time::Duration::from_secs(10)).unwrap(); let (ha, pve, pin) = (format!("http://{at}"), format!("https://{at}"), "0".repeat(64)); assert!(signin::look_(&ha, "made-up", &[], |_| false).data.is_null()); assert_eq!(next(), ""); for p in ["", &pin] { assert!(signin::lookpve_(&pve, "made-up", p, |_| false).data.is_null()); assert_eq!(next(), ""); }
    signin::look(&ha, "made-up", &[]); assert!(next().contains("Bearer made-up")); // and at home it is sent, so the silence above means something
}
#[test] fn people_and_places_are_dropped() { let d = signin::sum(&[json!("light"), json!("hue.light")], &[json!({"entity_id": "person.anna", "state": "Townville", "attributes": {"friendly_name": "Anna"}}), json!({"entity_id": "light.annas_lamp", "state": "on"})], &[]); assert_eq!(d["count"], json!({"light": 1})); let t = d.to_string().to_lowercase(); assert!(!t.contains("anna") && !t.contains("townville")); }
#[test] fn forgetting_an_address_it_cannot_read() { let a = fresh("forget"); core::folder(&a.data); signin::keep(&a.data, "proxmox", json!({"url": "https://192.168.1.9:8006", "key": "made-up"})); assert_eq!(serve::signhere(&a, "proxmox", "http://", true), 2); assert_eq!(signin::kept(&a.data, "proxmox").len(), 1); let m = fs::metadata(a.data.join("proxmox.key")).unwrap().permissions().mode(); assert_eq!(m & 0o077, 0); } // and only the owner can read it
static TRUSTED: LazyLock<(rustls::pki_types::CertificateDer<'static>, Vec<u8>)> = LazyLock::new(|| { let c = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()]).unwrap(); let f = HOME.join("trusted.pem"); write(f.clone(), &format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", b64(c.cert.der()))); unsafe { std::env::set_var("SSL_CERT_FILE", f) }; (c.cert.der().clone(), c.signing_key.serialize_der()) }); // a certificate this machine trusts, as long as nothing was connected to before
#[test] fn a_trusted_certificate_is_shown_too() { // no key before the person has seen the fingerprint, whoever signed it
    let (c, k) = &*TRUSTED; let conf = Arc::new(rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![c.clone()], rustls::pki_types::PrivateKeyDer::Pkcs8(k.clone().into())).unwrap());
    let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = l.local_addr().unwrap(); let got = Arc::new(Mutex::new(vec![])); let g = got.clone(); std::thread::spawn(move || for s in l.incoming().flatten() { let mut t = rustls::StreamOwned::new(rustls::ServerConnection::new(conf.clone()).unwrap(), s); let mut b = vec![0; 4000]; if let Ok(n) = t.read(&mut b) && n > 0 { g.lock().unwrap().push(String::from_utf8_lossy(&b[..n]).into_owned()); let _ = t.write_all(b"HTTP/1.1 401 no\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); } });
    assert!(net::tls(std::net::TcpStream::connect(at).unwrap(), "127.0.0.1", false).is_ok(), "this machine should trust it"); let u = format!("https://{at}"); let new = signin::lookpve(&u, "made-up", "").new; assert_eq!(new.len(), 64); assert!(got.lock().unwrap().is_empty()); assert!(signin::lookpve(&u, "made-up", &new).refused); assert_eq!(got.lock().unwrap().len(), 1);
}
#[test] fn proxmox_certificate() { LazyLock::force(&TRUSTED); // a certificate nobody agreed to gets no key
    let c = rcgen::generate_simple_self_signed(vec!["test".to_string()]).unwrap(); let conf = Arc::new(rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![c.cert.der().clone()], rustls::pki_types::PrivateKeyDer::Pkcs8(c.signing_key.serialize_der().into())).unwrap());
    let l = TcpListener::bind("127.0.0.1:0").unwrap(); let u = format!("https://{}", l.local_addr().unwrap()); let got = Arc::new(Mutex::new(vec![])); let g = got.clone();
    std::thread::spawn(move || for s in l.incoming().flatten() { let mut t = rustls::StreamOwned::new(rustls::ServerConnection::new(conf.clone()).unwrap(), s); let mut b = vec![0; 4000]; let Ok(n) = t.read(&mut b) else { continue }; if n == 0 { continue; } g.lock().unwrap().push(String::from_utf8_lossy(&b[..n]).into_owned()); let _ = t.write_all(b"HTTP/1.1 401 no\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); });
    let new = signin::lookpve(&u, "made-up", "").new; assert_eq!(new.len(), 64); signin::lookpve(&u, "made-up", &"0".repeat(64)); assert!(got.lock().unwrap().is_empty()); let r = signin::lookpve(&u, "made-up", &new); assert!(r.refused); let g = got.lock().unwrap(); assert_eq!(g.len(), 1); assert!(g[0].contains("PVEAPIToken=made-up"));
}

// ---- the page on this machine
#[test] fn the_page() {
    let a = Arc::new(fresh("page")); a.chart(false); let ips: Vec<String> = a.load("scan.json").o("machines").flat_map(|(_, s)| s.v("machine").strs("ips")).filter(|i| !i.contains(':') && !i.starts_with("127.")).collect(); let l = TcpListener::bind("127.0.0.1:0").unwrap(); let port = l.local_addr().unwrap().port(); std::thread::spawn(move || serve::listen(a, l)); let u = |p: &str| Url::read(&format!("http://127.0.0.1:{port}{p}")).unwrap();
    let ask = |how: &str, p: &str, h: &[(&str, &str)], host: &str| { let mut s = web::dial("127.0.0.1", port, 60.0).unwrap(); web::talk(&mut s, how, host, p, h, (how == "POST").then_some(b"{}"), 50_000_000).unwrap() }; let me = format!("127.0.0.1:{port}");
    assert_eq!(ask("GET", "/", &[], &me).status, 200); assert_eq!(ask("GET", "/", &[], "evil.example").status, 403); assert_eq!(ask("GET", "/code?id=x:y", &[], &me).status, 404); for p in ["/answer", "/key", "/scan", "/label"] { assert_eq!(ask("POST", p, &[], &me).status, 403); assert_eq!(ask("POST", p, &[("X-Atlas", "wrong")], &me).status, 403); }
    let r = net::own(&u("/"), "GET", &[("Accept", "text/html")], None, 50_000_000, 60.0).unwrap(); let c = r.head("Content-Security-Policy").unwrap(); let n = c.split("'nonce-").nth(1).unwrap().split('\'').next().unwrap(); assert!(c.contains("connect-src 'self'") && !c.contains("script-src 'unsafe-inline'")); assert_eq!(String::from_utf8_lossy(&r.body).matches(&format!("<script nonce=\"{n}\">")).count(), 1);
    for ip in ips { assert!(!access::knock(ip.parse().unwrap(), port), "{ip}"); } // this machine only
}
