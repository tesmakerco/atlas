//! Signing in to programs the person runs: Home Assistant and Proxmox.
//! A key is typed by the person, kept where only their login can read it, and sent only to the address they typed.
//! It is never put on the page, in the map, in an answer to an agent, or in a message. Only the addresses below are ever asked, and only to read.
use crate::net;
use atlas_look::{rx, util::*, web::{self, Url}};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};

const READS: [&str; 2] = ["/api/components", "/api/states"]; // not /api/config, which holds where the house is
const MAY: &str = "/access/permissions"; // what this key may do
const LIST: &str = "/cluster/resources"; // the servers and virtual machines
pub const NAMES: [&str; 2] = ["homeassistant", "proxmox"];
pub const COUNT: [(&str, &str); 10] = [("light", "light"), ("switch", "switch"), ("climate", "thermostat"), ("cover", "blind or door"), ("fan", "fan"), ("media_player", "player"), ("sensor", "sensor"), ("automation", "automation"), ("script", "script"), ("scene", "scene")];
fn norm(t: &str) -> String { t.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect() }
/// Is this an address in the home, or on the owner's own private network?
pub fn athome(ip: IpAddr) -> bool {
    match ip { IpAddr::V4(i) => { let o = i.octets(); i.is_private() || i.is_loopback() || o[0] == 100 && o[1] & 0xC0 == 64 } IpAddr::V6(i) => match i.to_ipv4_mapped() { Some(i) => athome(i.into()), None => i.is_loopback() || i.octets()[0] & 0xFE == 0xFC } }
}
/// The tidy address, or why it cannot be used. A key must not leave the home.
pub fn address(url: &str, app: &str) -> Result<String, String> {
    let no = |t: &str| Err(t.to_string()); let full = if url.contains("://") { url.to_string() } else { format!("{}{url}", if app == "proxmox" { "https://" } else { "http://" }) };
    let Some(u) = Url::read(&full) else { return no("That is not an address I can read.") }; let https = u.scheme == "https";
    if !(https || u.scheme == "http") || u.host.is_empty() || u.user.as_ref().is_some_and(|x| !x.is_empty()) || u.pass.as_ref().is_some_and(|x| !x.is_empty()) { return no("The address should look like http://192.168.1.10:8123"); }
    if app == "proxmox" && !https { return no("Proxmox uses https. Try https:// at the start."); }
    let Ok(ips) = (u.host.as_str(), u.port.unwrap_or(8123)).to_socket_addrs() else { return no("That address leads nowhere from here.") }; let ips: Vec<_> = ips.collect();
    if ips.is_empty() || !ips.iter().all(|i| athome(i.ip())) { return no("That address is outside your home, so I will not send a key there. Use its home address."); }
    let h = if u.host.contains(':') { format!("[{}]", u.host) } else { u.host.clone() }; let p = match u.port { Some(p) => format!(":{p}"), None if app == "proxmox" => ":8006".into(), None if !https => ":8123".into(), None => String::new() }; Ok(format!("{}://{h}{p}", u.scheme))
}
/// A line to it. The address it is really connected to is checked again, before anything is sent.
type Near = fn(IpAddr) -> bool; // always athome, except in the test that shows nothing is sent when it says no
fn dial(u: &Url, near: Near) -> io::Result<TcpStream> { let s = web::dial(&u.host, u.door(), 12.0)?; if near(s.peer_addr()?.ip()) { Ok(s) } else { Err(io::Error::new(ErrorKind::PermissionDenied, "not a home address")) } }

const BIG: usize = 40_000_000;
enum Bad { Code(u16), Cert, Gone, Odd }
impl From<io::Error> for Bad { fn from(e: io::Error) -> Bad { if net::cert(&e) { Bad::Cert } else if e.kind() == ErrorKind::InvalidData { Bad::Odd } else { Bad::Gone } } }
fn ask(url: &str, path: &str, key: &str, near: Near) -> Result<Vec<Value>, Bad> {
    let u = Url { path: path.into(), ..Url::read(url).ok_or(Bad::Odd)? }; let k = format!("Bearer {key}"); let h = [("Authorization", k.as_str())]; let s = dial(&u, near)?;
    let a = if u.scheme == "https" { web::talk(&mut net::tls(s, &u.host, false)?, "GET", &web::host_line(&u), path, &h, None, BIG)? } else { let mut s = s; web::talk(&mut s, "GET", &web::host_line(&u), path, &h, None, BIG)? }; // a key never follows a redirect
    if a.status != 200 { return Err(Bad::Code(a.status)); } if a.body.len() > BIG { return Err(Bad::Odd); } serde_json::from_slice(&a.body).map_err(|_| Bad::Odd)
}
pub struct Look { pub data: Value, pub why: String, pub refused: bool, pub new: String } // what is worth drawing, why not, whether the key itself was refused, and a fingerprint the person has to check
fn bad(why: String, refused: bool) -> Look { Look { data: Value::Null, why, refused, new: String::new() } }

pub fn look(url: &str, key: &str, tvs: &[String]) -> Look { look_(url, key, tvs, athome) }
pub fn look_(url: &str, key: &str, tvs: &[String], near: Near) -> Look {
    let u = match address(url, "") { Ok(u) => u, Err(w) => return bad(w, false) };
    match ask(&u, READS[0], key, near).and_then(|c| Ok((c, ask(&u, READS[1], key, near)?))) {
        Ok((c, e)) => Look { data: sum(&c, &e, tvs), why: String::new(), refused: false, new: String::new() },
        Err(Bad::Code(c)) => { let r = c == 401 || c == 403; bad(if r { "Home Assistant did not accept the key. Make a new one and paste it again.".into() } else { format!("It answered with error {c}.") }, r) }
        Err(Bad::Cert) => bad("Its certificate is not one this machine trusts.".into(), false), Err(Bad::Gone) => bad("Home Assistant did not answer there.".into(), false), Err(Bad::Odd) => bad("Something answered there, but it is not Home Assistant.".into(), false),
    }
}
/// Names, states and places of single things are looked at here and dropped here.
pub fn sum(c: &[Value], e: &[Value], tvs: &[String]) -> Value {
    let (mut n, mut names) = (Obj::new(), HashSet::new());
    for e in e { let k = e.s("entity_id").split('.').next().unwrap(); if COUNT.iter().any(|x| x.0 == k) { n.insert(k.into(), json!(n.i(k) + 1)); } if k == "media_player" || k == "remote" { names.insert(norm(e.v("attributes").s("friendly_name"))); } }
    let mut j: Vec<&str> = c.iter().filter_map(|c| c.as_str()).filter(|c| rx!(r"\A[a-z0-9_]+(\.[a-z0-9_]+)?\z").is(c)).map(|c| c.split('.').next().unwrap()).collect(); j.sort(); j.dedup(); let mut t: Vec<&String> = tvs.iter().filter(|t| names.contains(&norm(t))).collect(); t.sort(); json!({"joins": j, "count": n, "tvs": t})
}

// ---- Proxmox. It makes its own certificate, so the person checks its fingerprint once and it is held to that
enum Pve { Bad(Bad), New(String) }
impl<T: Into<Bad>> From<T> for Pve { fn from(e: T) -> Pve { Pve::Bad(e.into()) } }
fn pve(url: &str, path: &str, key: &str, pin: &str, near: Near) -> Result<Value, Pve> {
    let u = Url::read(url).ok_or(Bad::Odd)?; let mut any = !pin.is_empty(); let mut s = match net::tls(dial(&u, near)?, &u.host, any) { Err(e) if net::cert(&e) => { any = true; net::tls(dial(&u, near)?, &u.host, true)? } r => r? };
    if any { let f = net::fingerprint(&s); if f != pin { return Err(Pve::New(f)); } } // nothing is sent until the certificate is the one the person agreed to
    let k = format!("PVEAPIToken={key}"); let a = web::talk(&mut s, "GET", &web::host_line(&u), &format!("/api2/json{path}"), &[("Authorization", &k)], None, BIG)?; if a.status != 200 { return Err(Bad::Code(a.status).into()); } if a.body.len() > BIG { return Err(Bad::Odd.into()); }
    serde_json::from_slice::<Value>(&a.body).ok().and_then(|mut v| v.get_mut("data").map(Value::take)).ok_or_else(|| Bad::Odd.into())
}
pub fn lookpve(url: &str, key: &str, pin: &str) -> Look { lookpve_(url, key, pin, athome) }
pub fn lookpve_(url: &str, key: &str, pin: &str, near: Near) -> Look {
    let u = match address(url, "proxmox") { Ok(u) => u, Err(w) => return bad(w, false) };
    let r = pve(&u, MAY, key, pin, near).and_then(|r| {
        let can: HashSet<&String> = r.as_object().into_iter().flatten().flat_map(|(_, x)| x.as_object().into_iter().flatten().map(|p| p.0)).collect(); let mut more: Vec<&&String> = can.iter().filter(|p| !p.ends_with(".Audit")).collect(); more.sort();
        if !more.is_empty() { return Ok(Err(format!("This key can change things ({}{}), so I will not use it. Make one that only has the PVEAuditor role.", more.iter().take(3).map(|x| x.as_str()).collect::<Vec<_>>().join(", "), if more.len() > 3 { " and more" } else { "" }))); }
        if !can.iter().any(|p| *p == "VM.Audit" || *p == "Sys.Audit") { return Ok(Err("Proxmox took the key, but it may not see anything. Give its user the PVEAuditor role on /.".into())); }
        match pve(&u, LIST, key, pin, near)? { Value::Array(l) => Ok(Ok(l)), _ => Err(Bad::Odd.into()) }
    });
    let l = match r { Ok(Ok(l)) => l, Ok(Err(w)) => return bad(w, false), Err(Pve::New(f)) => return Look { new: f, ..bad(if pin.is_empty() { String::new() } else { "Its certificate is not the one you agreed to, so no key was sent.".into() }, false) },
        Err(Pve::Bad(Bad::Code(c))) => { let r = c == 401 || c == 403; return bad(if r { "Proxmox did not accept the key. Check both parts, or make a new one.".into() } else { format!("It answered with error {c}.") }, r) } Err(Pve::Bad(Bad::Odd)) => return bad("Something answered there, but it is not Proxmox.".into(), false), Err(Pve::Bad(_)) => return bad("Proxmox did not answer there.".into(), false) };
    let t = |v: &Value| cutoff(&if truthy(v) { said(v) } else { String::new() }, 80).to_string(); let of = |k: &[&str]| l.iter().filter(|x| k.contains(&x.s("type"))).collect::<Vec<_>>();
    let nodes: Vec<Value> = of(&["node"]).iter().map(|x| json!({"name": t(x.v("node")), "up": x.s("status") == "online"})).collect();
    let guests: Vec<Value> = of(&["qemu", "lxc"]).iter().filter(|x| !x.b("template")).map(|x| { let n = t(x.v("name")); json!({"name": if n.is_empty() { said(x.v("vmid")) } else { n }, "id": x.v("vmid"), "node": t(x.v("node")), "kind": x.s("type"), "up": x.s("status") == "running"}) }).collect(); Look { data: json!({"nodes": nodes, "guests": guests}), why: String::new(), refused: false, new: String::new() }
}

// ---- where the keys are kept: one file for each program, a list of {url, key}
fn store(data: &Path, app: &str) -> PathBuf { assert!(NAMES.contains(&app)); data.join(format!("{app}.key")) }
pub fn kept(data: &Path, app: &str) -> Vec<Value> { std::fs::read(store(data, app)).ok().and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok()).unwrap_or_default().into_iter().filter(|x| x.b("url") && x.b("key")).collect() }
/// One key for one address. Home Assistant has only one.
pub fn keep(data: &Path, app: &str, d: Value) { let mut l: Vec<Value> = kept(data, app).into_iter().filter(|x| app != "homeassistant" && x["url"] != d["url"]).collect(); l.push(d); save(data, app, l); }
fn save(data: &Path, app: &str, l: Vec<Value>) {
    use std::io::Write; use std::os::unix::fs::OpenOptionsExt; let p = store(data, app); if l.is_empty() { let _ = std::fs::remove_file(p); return; }
    crate::core::folder(data); let t = p.with_extension("new.key"); let _ = std::fs::remove_file(&t); let r = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&t).and_then(|mut f| f.write_all(json!(l).to_string().as_bytes())); if r.is_ok() { let _ = std::fs::rename(t, p); }
}
pub fn forget(data: &Path, app: &str, url: &str) { save(data, app, kept(data, app).into_iter().filter(|x| !url.is_empty() && x.s("url") != url).collect()); }
