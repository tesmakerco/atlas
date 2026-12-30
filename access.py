"""Every way in that this person already has, what each one would show, and what is in the way.
Nothing here is used before a yes. It never reads a key, a password or a token, and never tries one: it signs in only as `ssh <name>` already would."""
import concurrent.futures as cf, html, ipaddress, os, pathlib, re, socket, subprocess, urllib.request

PORTS = {22: "SSH", 53: "DNS", 80: "a web page", 443: "a web page", 445: "shared folders", 554: "a camera stream", 631: "printing", 1883: "MQTT", 2049: "shared folders", 3000: "a web page", 3389: "remote desktop", 5000: "a web page", 5432: "a Postgres database", 6443: "Kubernetes",
         8006: "Proxmox", 8080: "a web page", 8096: "Jellyfin", 8123: "Home Assistant", 8443: "a web page", 9000: "a web page", 9090: "a web page", 9100: "printing", 9443: "Portainer", 32400: "Plex"}
WEB = {80, 3000, 5000, 8080, 9000, 9090, 8123, 8096}; MOST = 1024
SSH = ["ssh", "-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=6", "-o", "StrictHostKeyChecking=yes", "-o", "ForwardAgent=no", "-o", "ClearAllForwardings=yes"]
yes = lambda A, k, d="no": A.get(k, d) == "yes"
good = lambda name: bool(re.fullmatch(r"\w[\w.-]{0,80}", name or ""))


def nets(): # the home networks this machine is plugged into, not the ones Docker, a VPN or a virtual machine made
    try: t = subprocess.run(["ip", "-o", "-4", "addr", "show", "scope", "global"], capture_output=True, text=True, timeout=5).stdout
    except (OSError, subprocess.SubprocessError): return []
    out = []
    for i, a in re.findall(r"^\d+:\s+(\S+)\s+inet\s+(\S+)", t, re.M):
        if re.match(r"docker|br-|veth|virbr|tailscale|tun|wg|zt|podman|cni|vmnet|lo", i): continue
        n = ipaddress.ip_interface(a).network
        if allowed(str(n)) and str(n) not in out: out.append(str(n))
    return out


def allowed(cidr): # only private home addresses, and not more of them than a home has
    try: n = ipaddress.ip_network(cidr, strict=True)
    except ValueError: return False
    return n.version == 4 and n.num_addresses <= MOST and any(n.subnet_of(ipaddress.ip_network(p)) for p in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"))


def sshnames(): # only the short names in the settings file. Not the keys, users or addresses
    try: t = (pathlib.Path.home() / ".ssh/config").read_text(errors="replace")
    except OSError: return []
    names = [w for l in re.findall(r"(?im)^\s*Host\s+(.+)$", t) for w in l.split()]; return sorted({w for w in names if good(w) and not re.search(r"github|gitlab|bitbucket|codeberg|huggingface|aur\.", w, re.I)})


def knock(ip, port):
    try:
        with socket.create_connection((ip, port), timeout=.5): return True
    except OSError: return False


def title(ip, port):
    try:
        class Stay(urllib.request.HTTPRedirectHandler):
            def redirect_request(self, *_): return None # never follow a device somewhere else
        with urllib.request.build_opener(urllib.request.ProxyHandler({}), Stay).open(f"http://{ip}:{port}/", timeout=2) as r: m = re.search(r"<title[^>]*>([^<]{2,60})", r.read(20000).decode("utf8", "replace"), re.I); return html.unescape(m[1]).strip() if m else ""
    except (OSError, ValueError): return ""


def walk(cidr): # which devices answer, and on which of a few well-known doors
    if not allowed(cidr): return []
    ips = [str(i) for i in ipaddress.ip_network(cidr).hosts()] or [cidr.split("/")[0]]; hit = {}
    with cf.ThreadPoolExecutor(128) as ex:
        for (ip, p), ok in zip([(i, p) for i in ips for p in PORTS], ex.map(lambda t: knock(*t), [(i, p) for i in ips for p in PORTS])):
            if ok: hit.setdefault(ip, []).append(p)
        def tell(ip):
            ps = hit[ip]
            try: name = socket.gethostbyaddr(ip)[0].split(".")[0]
            except OSError: name = ""
            t = next((x for p in ps if p in WEB and (x := title(ip, p))), ""); own = [PORTS[p] for p in ps if PORTS[p][0].isupper() and p not in (22, 53, 1883)]
            kind = "printer" if 9100 in ps or 631 in ps else "camera" if 554 in ps else "server" if 22 in ps or own or 445 in ps or 2049 in ps else "device"
            return {"name": name or t or ip, "kind": kind, "ips": [ip], "ports": ps, "ssh": 22 in ps, "what": f"Answers on the home network with {', '.join(dict.fromkeys(PORTS[p] for p in ps))}." + (f" Its page is called {t}." if t else ""), "via": cidr}
        return list(ex.map(tell, hit))


def why(err): # a refusal in plain words, and what the person can do about it
    e = err.lower()
    if "host key verification" in e or "authenticity" in e: return "This machine has never been met before.", "ssh {}"
    if "permission denied" in e: return "It does not know your key yet.", "ssh-copy-id {}"
    if "python3" in e and "not found" in e: return "It has no Python 3, which the look needs.", ""
    if "could not resolve" in e: return "Its name leads nowhere from here.", ""
    if "timed out" in e or "no route" in e or "refused" in e: return "It is off, asleep, or does not take SSH.", ""
    return "It did not answer in a way I understand.", ""


def doors(scan, A): # the whole list, for the page, the command line and agents
    near, S, no = scan["around"], scan["machines"], scan.get("refused", {}); D = []
    add = lambda i, group, name, gives, on, blocked="", fix="", ask=True: D.append({"id": i, "group": group, "name": name, "gives": gives, "on": on, "blocked": blocked, "fix": fix, "ask": ask})
    add("access:tailscale", "Finding things", "Tailscale", "The names of your own machines and phones on your private network.", yes(A, "access:tailscale"))
    add("access:listen", "Finding things", "Devices that announce themselves", "TVs, speakers, printers and smart home devices. It asks the home network which ones are there.", yes(A, "access:listen"))
    add("access:ssh", "Finding things", "Your SSH list", "The names of machines you already sign in to. It never reads your keys.", yes(A, "access:ssh"))
    add("access:logos", "Finding things", "Logos from the internet", "Asks a public collection, or an online service's own website, for the logo of a program you use. Those sites see your internet address and which logos are fetched. The names of your projects, machines and accounts are never sent.", yes(A, "access:logos"))
    for n in dict.fromkeys(nets() + [k[4:] for k in A if k.startswith("lan:") and allowed(k[4:])]): add("lan:" + n, "Finding things", f"Home network {n}", f"Every device that answers, and which of {len(PORTS)} well-known doors it has open. Security software may notice.", yes(A, "lan:" + n))
    for m in near.get("machines", []):
        if not good(m["name"]): continue
        b, f = no.get(m["name"], ("", "")); add("machine:" + m["name"], "Machines to look inside", m["name"], "Its projects, Docker services, jobs and open ports. It only reads." + ("" if m.get("canlook") else " Windows is not supported yet."), yes(A, "machine:" + m["name"], A.get("access:later", "no")), b if yes(A, "machine:" + m["name"], A.get("access:later", "no")) else "", f.format(m["address"]) if f else "", bool(m.get("canlook")))
    dumb = sorted(m["address"] for m in near.get("machines", []) if no.get(m["name"], ("", ""))[1].startswith("ssh-copy-id") and good(m["address"]) and yes(A, "machine:" + m["name"], A.get("access:later", "no")))
    if len(dumb) > 1: add("fix:key", "Machines to look inside", f"{len(dumb)} machines do not know your key yet", "This gives them all your key in one go. Each asks for its own password once.", False, "", f"for h in {' '.join(dumb)}; do ssh-copy-id $h; done", False)
    add("access:later", "Machines to look inside", "Any machine found later", "Looks inside by itself when your key already opens it. A machine you never met is still left alone.", yes(A, "access:later"))
    G = scan.get("signed") or {}
    def door(port): return next((i for s in S.values() if str(port) in s["ports"] for i in s["machine"]["ips"] if i.startswith(("192.168.", "10."))), None) or next((d["ips"][0] for d in near.get("devices", []) if port in d.get("ports", []) and d.get("ips")), "")
    def key(app, name, gives, port, web, h=None):
        ip = door(port); url = (h or {}).get("url") or (f"{web}://{ip}:{port}" if ip else ""); ok = bool(h and h.get("ok"))
        add(f"key:{app}" + (f":{h['url']}" if h and app == "proxmox" else ""), "Programs to sign in to", name, gives, ok, (h or {}).get("why", ""), "" if ok else f"python3 atlas.py key {app} {url or '<its address>'}", False); D[-1].update({"key": True, "app": app, "url": url, "has": bool(h)})
    key("homeassistant", "Home Assistant", "What it is joined to, and how many lights, sensors and automations it has. Names, people, places and what is on or off are not kept.", 8123, "http", next(iter(G.get("homeassistant") or []), None))
    P = G.get("proxmox") or []; told = "Which virtual machines and containers run on which server, by name, and whether they are on."
    for h in P: key("proxmox", "Proxmox at " + h["url"].split("//")[1], told, 8006, "https", h)
    if P: add("key:proxmox", "Programs to sign in to", "Another Proxmox", "For a server that is not in the same cluster.", False, "", "python3 atlas.py key proxmox <its address>", False); D[-1].update({"key": True, "app": "proxmox", "url": "", "has": False})
    else: key("proxmox", "Proxmox", told, 8006, "https")
    for m, s in S.items():
        if s.get("has_docker"): add("docker:" + m, "What is still hidden", f"Docker on {m}", "Exactly which containers run, also ones with no compose file.", s["docker"] is not None, "" if s["docker"] is not None else "Your login there may not ask Docker. I read the compose files instead.", "" if s["docker"] is not None else "sudo usermod -aG docker $USER", False); D[-1]["care"] = "This gives your login full control of that machine."
        n = sum(p is None for p in s["ports"].values())
        if n: add("ports:" + m, "What is still hidden", f"{n} open ports on {m}", "Which program answers on each one.", False, "They belong to the system or another user, so only their numbers show.", "", False)
    return D
