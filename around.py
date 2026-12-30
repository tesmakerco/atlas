"""What else is on the network: your own machines on Tailscale, and devices that announce themselves at home. It asks Tailscale's own program and the home network who is there, and signs in nowhere."""
import collections, json, re, shutil, subprocess


def run(*c, t=10):
    try: return subprocess.run(c, capture_output=True, text=True, timeout=t, errors="replace").stdout
    except (OSError, subprocess.SubprocessError): return ""


def tail():
    try: d = json.loads(run("tailscale", "status", "--json"))
    except ValueError: return []
    if not isinstance(d, dict) or not d.get("Self"): return [] # installed, but signed out
    me = d["Self"]["UserID"]; return [{"name": p["HostName"], "os": p["OS"], "on": p["Online"], "address": p["DNSName"].rstrip("."), "ips": p.get("TailscaleIPs") or []} for p in (d.get("Peer") or {}).values() if p["UserID"] == me]


def look(tailscale=True, listen=True):
    T = tail() if tailscale else []; out = {"machines": [], "devices": []}
    for p in T:
        if p["os"] in ("linux", "macOS", "windows"): out["machines"].append({**p, "canlook": p["os"] != "windows"})
        elif p["os"] in ("android", "iOS"): out["devices"].append({"name": p["name"], "kind": "phone", "what": f"A phone or tablet on your private network, running {p['os'].replace('android', 'Android')}.", "ips": p["ips"]})
    if not listen or not shutil.which("avahi-browse"): return out
    D = collections.defaultdict(lambda: {"types": set(), "name": "", "model": ""})
    for l in run("avahi-browse", "-atrp", t=12).split("\n"):
        w = l.split(";")
        if len(w) < 10 or w[0] != "=" or w[2] != "IPv4": continue
        un = lambda t: re.sub(r"\\(\d{3})", lambda m: chr(int(m[1])), t); d = D[w[7]]; t = w[4].split(".")[0].strip("_"); d["types"].add(t); txt = dict(x.split("=", 1) for x in re.findall(r'"([^"]*)"', w[9]) if "=" in x)
        if t == "googlecast": d["name"] = txt.get("fn", ""); d["model"] = txt.get("md", "")
        elif t in ("androidtvremote2", "airplay", "sonos", "ipp", "printer") and not d["name"]: d["name"] = un(w[3])
    for ip, d in D.items():
        t = d["types"]; name = re.sub(r"[-_ ]?[0-9a-f]{12,}.*$", "", d["name"], flags=re.I); model = f" It says it is a {d['model']}." if d["model"] else ""
        if "androidtvremote2" in t or re.search(r"\bTV\b", d["name"] + " " + d["model"]) and t & {"googlecast", "airplay"}: out["devices"].append({"name": name or "TV", "kind": "tv", "what": "A TV running Google's TV software." + model, "ips": [ip]})
        elif "googlecast" in t or "sonos" in t or "airplay" in t and "_hap" not in t: out["devices"].append({"name": name or "Speaker", "kind": "speaker", "what": "A speaker or screen you can play things on." + model, "ips": [ip]})
        elif t & {"ipp", "printer", "pdl-datastream"}: out["devices"].append({"name": name or "Printer", "kind": "printer", "what": "A printer.", "ips": [ip]})
        elif t & {"matter", "hap", "matterc", "esphomelib", "shelly", "hue"} and not t & {"home-assistant", "ssh", "workstation"}: out["devices"].append({"name": "smart", "kind": "smart", "what": ""})
    return out
