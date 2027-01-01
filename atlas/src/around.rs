//! What else is on the network: your own machines on Tailscale, and devices that announce themselves at home.
//! It asks Tailscale's own program and the home network who is there, and signs in nowhere.
use atlas_look::{rx, util::*};
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};

fn tail() -> Vec<Value> {
    let Ok(d) = serde_json::from_str::<Value>(&run(&["tailscale", "status", "--json"], 10)) else { return vec![] }; if !d.b("Self") { return vec![]; } // installed, but signed out
    let me = d["Self"].v("UserID"); d.o("Peer").filter(|(_, p)| p.v("UserID") == me).map(|(_, p)| json!({"name": p.s("HostName"), "os": p.s("OS"), "on": p.b("Online"), "address": p.s("DNSName").trim_end_matches('.'), "ips": p.l("TailscaleIPs")})).collect()
}
#[derive(Default)]
struct Seen { types: IndexSet<String>, name: String, model: String }

pub fn look(tailscale: bool, listen: bool) -> (Vec<Value>, Vec<Value>) {
    let (mut m, mut d) = (vec![], vec![]);
    for mut p in if tailscale { tail() } else { vec![] } {
        let os = p.s("os").to_string();
        if matches!(os.as_str(), "linux" | "macOS" | "windows") { p["canlook"] = json!(os != "windows"); m.push(p); }
        else if os == "android" || os == "iOS" { d.push(json!({"name": p["name"], "kind": "phone", "what": format!("A phone or tablet on your private network, running {}.", os.replace("android", "Android")), "ips": p["ips"]})); }
    }
    if !listen || !which("avahi-browse") { return (m, d); }
    let mut all: IndexMap<String, Seen> = IndexMap::new();
    for l in run(&["avahi-browse", "-atrp"], 12).split('\n') {
        let w: Vec<&str> = l.split(';').collect(); if w.len() < 10 || w[0] != "=" || w[2] != "IPv4" { continue; }
        let x = all.entry(w[7].into()).or_default(); let t = w[4].split('.').next().unwrap().trim_matches('_'); x.types.insert(t.into());
        let txt = |k: &str| rx!(r#""([^"]*)""#).all(w[9]).iter().filter_map(|c| c.g(1).split_once('=')).filter(|c| c.0 == k).last().map_or(String::new(), |c| c.1.to_string());
        if t == "googlecast" { x.name = txt("fn"); x.model = txt("md"); } else if matches!(t, "androidtvremote2" | "airplay" | "sonos" | "ipp" | "printer") && x.name.is_empty() { x.name = rx!(r"\\(\d{3})").sub(w[3], |c| c.g(1).parse::<u32>().ok().and_then(char::from_u32).map_or(String::new(), String::from)); }
    }
    for (ip, x) in all {
        let t = |l: &[&str]| l.iter().any(|k| x.types.contains(*k)); let name = rx!(r"(?i)[-_ ]?[0-9a-f]{12,}.*$").sub(&x.name, |_| String::new()); let model = if x.model.is_empty() { String::new() } else { format!(" It says it is a {}.", x.model) };
        let mut add = |usual: &str, kind: &str, what: String| d.push(json!({"name": if name.is_empty() { usual } else { &name }, "kind": kind, "what": what, "ips": [ip]}));
        if t(&["androidtvremote2"]) || rx!(r"\bTV\b").is(&format!("{} {}", x.name, x.model)) && t(&["googlecast", "airplay"]) { add("TV", "tv", format!("A TV running Google's TV software.{model}")); }
        else if t(&["googlecast", "sonos"]) || t(&["airplay"]) && !t(&["_hap"]) { add("Speaker", "speaker", format!("A speaker or screen you can play things on.{model}")); }
        else if t(&["ipp", "printer", "pdl-datastream"]) { add("Printer", "printer", "A printer.".into()); }
        else if t(&["matter", "hap", "matterc", "esphomelib", "shelly", "hue"]) && !t(&["home-assistant", "ssh", "workstation"]) { d.push(json!({"name": "smart", "kind": "smart", "what": ""})); }
    }
    (m, d)
}
