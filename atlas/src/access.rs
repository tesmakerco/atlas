//! Every way in that this person already has, what each one would show, and what is in the way.
//! Nothing here is used before a yes. It never reads a key, a password or a token, and never tries one: it signs in only as `ssh <name>` already would.
use atlas_look::{rx, util::*, web};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

pub const PORTS: [(u16, &str); 24] = [(22, "SSH"), (53, "DNS"), (80, "a web page"), (443, "a web page"), (445, "shared folders"), (554, "a camera stream"), (631, "printing"), (1883, "MQTT"), (2049, "shared folders"), (3000, "a web page"), (3389, "remote desktop"), (5000, "a web page"), (5432, "a Postgres database"), (6443, "Kubernetes"),
    (8006, "Proxmox"), (8080, "a web page"), (8096, "Jellyfin"), (8123, "Home Assistant"), (8443, "a web page"), (9000, "a web page"), (9090, "a web page"), (9100, "printing"), (9443, "Portainer"), (32400, "Plex")];
const WEB: [u16; 8] = [80, 3000, 5000, 8080, 9000, 9090, 8123, 8096];
pub const MOST: u32 = 1024;
pub const SSH: [&str; 12] = ["ssh", "-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=6", "-o", "StrictHostKeyChecking=yes", "-o", "ForwardAgent=no", "-o", "ClearAllForwardings=yes"];
pub fn yes(a: &Obj, k: &str) -> bool { a.s(k) == "yes" }
pub fn good(n: &str) -> bool { rx!(r"\A\w[\w.-]{0,80}\z").is(n) }
/// May this machine be looked at: its own answer, or the one for every machine found later.
pub fn machine(a: &Obj, n: &str) -> bool { a.get(&format!("machine:{n}")).map_or_else(|| yes(a, "access:later"), |v| v == "yes") }

/// The home networks this machine is plugged into, not the ones Docker, a VPN or a virtual machine made.
pub fn nets() -> Vec<String> {
    let t = run(&["ip", "-o", "-4", "addr", "show", "scope", "global"], 5);
    once(rx!(r"(?m)^\d+:\s+(\S+)\s+inet\s+(\S+)").all(&t).iter().filter(|m| !rx!(r"\A(?:docker|br-|veth|virbr|tailscale|tun|wg|zt|podman|cni|vmnet|lo)").is(m.g(1))).filter_map(|m| { let (ip, n) = m.g(2).split_once('/')?; let n: u32 = n.parse().ok()?; let ip: Ipv4Addr = ip.parse().ok()?; Some(format!("{}/{n}", Ipv4Addr::from(u32::from(ip) & mask(n)?))) }).filter(|n| allowed(n)))
}
fn mask(n: u32) -> Option<u32> { match n { 0 => Some(0), 1..=32 => Some(u32::MAX << (32 - n)), _ => None } }
fn block(c: &str) -> Option<(u32, u32)> { let (ip, n) = c.split_once('/').unwrap_or((c, "32")); let (ip, n) = (u32::from(ip.parse::<Ipv4Addr>().ok()?), n.parse().ok()?); (ip & mask(n)? == ip).then_some((ip, n)) }
/// Only private home addresses, and not more of them than a home has.
pub fn allowed(c: &str) -> bool { block(c).is_some_and(|(ip, n)| n >= 32 - MOST.ilog2() && [(0x0A000000, 8), (0xAC100000, 12), (0xC0A80000, 16)].iter().any(|(p, m)| n >= *m && ip & mask(*m).unwrap() == *p)) }

/// Only the short names in the settings file. Not the keys, users or addresses.
pub fn sshnames() -> Vec<String> {
    let t = std::fs::read(format!("{}/.ssh/config", home())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut l: Vec<String> = rx!(r"(?im)^\s*Host\s+(.+)$").all(&t).iter().flat_map(|m| m.g(1).split_whitespace()).filter(|w| good(w) && !rx!(r"(?i)github|gitlab|bitbucket|codeberg|huggingface|aur\.").is(w)).map(String::from).collect(); l.sort(); l.dedup(); l
}
pub fn knock(ip: IpAddr, port: u16) -> bool { TcpStream::connect_timeout(&SocketAddr::new(ip, port), Duration::from_millis(500)).is_ok() }
fn title(ip: &str, port: u16) -> String { // it never follows a device somewhere else
    let u = web::Url { scheme: "http".into(), host: ip.into(), port: Some(port), ..Default::default() };
    web::plain(&u, &[], 20000, 2.0).ok().filter(|a| a.status < 300).and_then(|a| Some(html_escape::decode_html_entities(rx!(r"(?i)<title[^>]*>([^<]{2,60})").get(&String::from_utf8_lossy(&a.body))?.g(1)).trim().to_string())).unwrap_or_default()
}
fn called(ip: Ipv4Addr) -> String {
    let mut a: libc::sockaddr_in = unsafe { std::mem::zeroed() }; a.sin_family = libc::AF_INET as _; a.sin_addr.s_addr = u32::from(ip).to_be(); let mut b = [0u8; 1025];
    let r = unsafe { libc::getnameinfo(&a as *const _ as *const _, size_of_val(&a) as _, b.as_mut_ptr() as *mut _, 1025, std::ptr::null_mut(), 0, libc::NI_NAMEREQD) };
    if r != 0 { String::new() } else { String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap()).split('.').next().unwrap_or("").into() }
}
/// Which devices answer, and on which of a few well-known doors.
pub fn walk(c: &str) -> Vec<Value> {
    if !allowed(c) { return vec![]; } let (ip, n) = block(c).unwrap(); let size = 1u32 << (32 - n); let ips = if size > 2 { ip + 1..ip + size - 1 } else { ip..ip + size };
    let all: Vec<(Ipv4Addr, u16)> = ips.flat_map(|i| PORTS.map(|p| (Ipv4Addr::from(i), p.0))).collect(); let mut hit: IndexMap<Ipv4Addr, Vec<u16>> = IndexMap::new();
    for ((ip, p), ok) in all.iter().zip(each(&all, 128, |(ip, p)| knock((*ip).into(), *p))) { if ok { hit.entry(*ip).or_default().push(*p); } }
    let hit: Vec<_> = hit.into_iter().collect(); let word = |p: u16| PORTS.iter().find(|x| x.0 == p).unwrap().1;
    each(&hit, 64, |(ip, ps)| {
        let name = called(*ip); let ip = ip.to_string(); let t = ps.iter().filter(|p| WEB.contains(p)).map(|p| title(&ip, *p)).find(|t| !t.is_empty()).unwrap_or_default(); let any = |l: &[u16]| l.iter().any(|p| ps.contains(p));
        let own = ps.iter().any(|p| word(*p).starts_with(char::is_uppercase) && ![22, 53, 1883].contains(p)); let kind = if any(&[9100, 631]) { "printer" } else if any(&[554]) { "camera" } else if own || any(&[22, 445, 2049]) { "server" } else { "device" };
        let best = [&name, &t, &ip].into_iter().find(|x| !x.is_empty()); json!({"name": best, "kind": kind, "ips": [ip], "ports": ps, "ssh": any(&[22]), "what": format!("Answers on the home network with {}.{}", once(ps.iter().map(|p| word(*p))).join(", "), if t.is_empty() { String::new() } else { format!(" Its page is called {t}.") }), "via": c})
    })
}

/// A refusal in plain words, and what the person can do about it.
pub fn why(e: &str) -> (&'static str, &'static str) {
    let e = e.to_lowercase(); let has = |l: &[&str]| l.iter().any(|x| e.contains(x));
    if has(&["host key verification", "authenticity"]) { ("This machine has never been met before.", "ssh {}") }
    else if has(&["permission denied"]) { ("It does not know your key yet.", "ssh-copy-id {}") }
    else if has(&["built without the helper"]) { ("This Atlas was built without the part that looks at other machines. Build it again with ./build.sh, in the folder you downloaded.", "./build.sh") }
    else if has(&["no helper for"]) { ("It is a kind of computer I have no helper for yet.", "") }
    else if has(&["could not resolve"]) { ("Its name leads nowhere from here.", "") }
    else if has(&["timed out", "no route", "refused"]) { ("It is off, asleep, or does not take SSH.", "") }
    else { ("It did not answer in a way I understand.", "") }
}

/// The whole list, for the page, the command line and agents.
pub fn doors(scan: &Value, a: &Obj) -> Vec<Value> {
    let (near, s, no) = (scan.v("around"), scan.v("machines"), scan.v("refused")); let mut d: Vec<Value> = vec![]; const F: &str = "Finding things"; const M: &str = "Machines to look inside"; const H: &str = "What is still hidden"; const P: &str = "Programs to sign in to";
    let add = |d: &mut Vec<Value>, i: &str, group: &str, name: &str, gives: &str, on: bool, blocked: &str, fix: &str, ask: bool| d.push(json!({"id": i, "group": group, "name": name, "gives": gives, "on": on, "blocked": blocked, "fix": fix, "ask": ask}));
    for (i, name, gives) in [("access:tailscale", "Tailscale", "The names of your own machines and phones on your private network."), ("access:listen", "Devices that announce themselves", "TVs, speakers, printers and smart home devices. It asks the home network which ones are there."), ("access:ssh", "Your SSH list", "The names of machines you already sign in to. It never reads your keys."),
        ("access:logos", "Logos from the internet", "Asks a public collection, or an online service's own website, for the logo of a program you use. Those sites see your internet address and which logos are fetched. The names of your projects, machines and accounts are never sent.")] { add(&mut d, i, F, name, gives, yes(a, i), "", "", true); }
    for n in once(nets().into_iter().chain(a.keys().filter_map(|k| k.strip_prefix("lan:")).filter(|k| allowed(k)).map(String::from))) { let i = format!("lan:{n}"); add(&mut d, &i, F, &format!("Home network {n}"), &format!("Every device that answers, and which of {} well-known doors it has open. Security software may notice.", PORTS.len()), yes(a, &i), "", "", true); }
    let mut dumb = vec![];
    for m in near.l("machines") {
        let n = m.s("name"); if !good(n) { continue; } let r = no.v(n); let (b, f) = (st(at(r, 0)), st(at(r, 1))); let on = machine(a, n); let to = m.s("address");
        add(&mut d, &format!("machine:{n}"), M, n, &format!("Its projects, Docker services, jobs and open ports. It only reads.{}", if m.b("canlook") { "" } else { " Windows is not supported yet." }), on, if on { b } else { "" }, &f.replace("{}", to), m.b("canlook")); if f.starts_with("ssh-copy-id") && good(to) && on { dumb.push(to); }
    }
    dumb.sort(); if dumb.len() > 1 { add(&mut d, "fix:key", M, &format!("{} machines do not know your key yet", dumb.len()), "This gives them all your key in one go. Each asks for its own password once.", false, "", &format!("for h in {}; do ssh-copy-id $h; done", dumb.join(" ")), false); }
    add(&mut d, "access:later", M, "Any machine found later", "Looks inside by itself when your key already opens it. A machine you never met is still left alone.", yes(a, "access:later"), "", "", true);
    let door = |port: i64| -> String { s.as_object().into_iter().flatten().filter(|(_, s)| s["ports"].get(port.to_string()).is_some()).flat_map(|(_, s)| s["machine"].l("ips")).map(st).find(|i| i.starts_with("192.168.") || i.starts_with("10.")).map(String::from).or_else(|| near.l("devices").iter().find(|d| d.l("ports").iter().any(|p| p.as_i64() == Some(port)) && d.b("ips")).map(|d| st(at(d.v("ips"), 0)).into())).unwrap_or_default() };
    let key = |d: &mut Vec<Value>, app: &str, name: &str, gives: &str, port: i64, web: &str, h: &Value| {
        let ip = door(port); let url = if h.b("url") { h.s("url").into() } else if ip.is_empty() { String::new() } else { format!("{web}://{ip}:{port}") }; let ok = h.b("ok"); let i = if truthy(h) && app == "proxmox" { format!("key:{app}:{}", h.s("url")) } else { format!("key:{app}") };
        add(d, &i, P, name, gives, ok, h.s("why"), &if ok { String::new() } else { format!("atlas key {app} {}", if url.is_empty() { "<its address>" } else { &url }) }, false); d.last_mut().unwrap().as_object_mut().unwrap().extend(obj(json!({"key": true, "app": app, "url": url, "has": truthy(h)})));
    };
    let g = scan.v("signed"); let px = g.l("proxmox"); let told = "Which virtual machines and containers run on which server, by name, and whether they are on.";
    key(&mut d, "homeassistant", "Home Assistant", "What it is joined to, and how many lights, sensors and automations it has. Names, people, places and what is on or off are not kept.", 8123, "http", at(g.v("homeassistant"), 0));
    for h in px { key(&mut d, "proxmox", &format!("Proxmox at {}", h.s("url").split("//").nth(1).unwrap_or("")), told, 8006, "https", h); }
    if px.is_empty() { key(&mut d, "proxmox", "Proxmox", told, 8006, "https", &Value::Null); } else { add(&mut d, "key:proxmox", P, "Another Proxmox", "For a server that is not in the same cluster.", false, "", "atlas key proxmox <its address>", false); d.last_mut().unwrap().as_object_mut().unwrap().extend(obj(json!({"key": true, "app": "proxmox", "url": "", "has": false}))); }
    for (m, s) in s.as_object().into_iter().flatten() {
        if s.b("has_docker") { let ok = !s.v("docker").is_null(); add(&mut d, &format!("docker:{m}"), H, &format!("Docker on {m}"), "Exactly which containers run, also ones with no compose file.", ok, if ok { "" } else { "Your login there may not ask Docker. I read the compose files instead." }, if ok { "" } else { "sudo usermod -aG docker $USER" }, false); d.last_mut().unwrap()["care"] = json!("This gives your login full control of that machine."); }
        let n = s.o("ports").filter(|p| p.1.is_null()).count(); if n > 0 { add(&mut d, &format!("ports:{m}"), H, &format!("{n} open ports on {m}"), "Which program answers on each one.", false, "They belong to the system or another user, so only their numbers show.", "", false); }
    }
    d
}
