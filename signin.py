"""Signing in to programs the person runs: Home Assistant and Proxmox.
A key is typed by the person, kept in data/ where only their login can read it, and sent only to the address they typed.
It is never put on the page, in the map, in an answer to an agent, or in a message. Only the addresses in READS and PVE are ever asked, and only to read."""
import hashlib, http.client, ipaddress, json, os, pathlib, re, socket, ssl, urllib.error, urllib.parse, urllib.request

READS = ("/api/components", "/api/states") # not /api/config, which holds where the house is
PVE = ("/access/permissions", "/cluster/resources") # what this key may do, and the list of servers and virtual machines
NAMES = {"homeassistant": "Home Assistant", "proxmox": "Proxmox"}
COUNT = {"light": "light", "switch": "switch", "climate": "thermostat", "cover": "blind or door", "fan": "fan", "media_player": "player", "sensor": "sensor", "automation": "automation", "script": "script", "scene": "scene"}
HOME = [ipaddress.ip_network(n) for n in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "100.64.0.0/10", "127.0.0.0/8", "fc00::/7", "::1/128")]
norm = lambda t: re.sub(r"[^a-z0-9]", "", str(t).lower())


def address(url, app="homeassistant"): # the tidy address, or why it cannot be used. A key must not leave the home
    try: u = urllib.parse.urlsplit(url if "://" in url else ("https://" if app == "proxmox" else "http://") + url); host, port = u.hostname, u.port
    except ValueError: return None, "That is not an address I can read."
    if u.scheme not in ("http", "https") or not host or u.username or u.password: return None, "The address should look like http://192.168.1.10:8123"
    if app == "proxmox" and u.scheme != "https": return None, "Proxmox uses https. Try https:// at the start."
    try: ips = {ipaddress.ip_address(i[4][0].split("%")[0]) for i in socket.getaddrinfo(host, port or 8123, type=socket.SOCK_STREAM)}
    except (OSError, ValueError): return None, "That address leads nowhere from here."
    if not ips or not all(any(i in n for n in HOME if n.version == i.version) for i in ips): return None, "That address is outside your home, so I will not send a key there. Use its home address."
    h = f"[{host}]" if ":" in host else host; return f"{u.scheme}://{h}" + (f":{port}" if port else ":8006" if app == "proxmox" else ":8123" if u.scheme == "http" else ""), ""


class Stay(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_): return None # a key never follows a redirect


def home(c): # the address it is really connected to is checked again, before anything is sent
    ip = ipaddress.ip_address(c.sock.getpeername()[0].split("%")[0]); ip = getattr(ip, "ipv4_mapped", None) or ip
    if not any(ip in n for n in HOME if n.version == ip.version): c.close(); raise OSError("not a home address")

class Plain(http.client.HTTPConnection):
    def connect(self): super().connect(); home(self)
class Tls(http.client.HTTPSConnection):
    def connect(self): super().connect(); home(self)
class OpenPlain(urllib.request.HTTPHandler):
    def http_open(self, r): return self.do_open(Plain, r)
class OpenTls(urllib.request.HTTPSHandler):
    def https_open(self, r): return self.do_open(Tls, r)


def ask(url, path, key):
    assert path in READS
    with urllib.request.build_opener(urllib.request.ProxyHandler({}), Stay, OpenPlain, OpenTls).open(urllib.request.Request(url + path, headers={"Authorization": "Bearer " + key}), timeout=12) as r:
        t = r.read(40_000_001); assert len(t) <= 40_000_000; d = json.loads(t); assert isinstance(d, list); return d


def look(url, key, tvs=()): # (what is worth drawing, why not, whether the key itself was refused)
    good, why = address(url)
    if not good: return None, why, False
    try: C, E = (ask(good, p, key) for p in READS)
    except urllib.error.HTTPError as e: return None, "Home Assistant did not accept the key. Make a new one and paste it again." if e.code in (401, 403) else f"It answered with error {e.code}.", e.code in (401, 403)
    except (ssl.SSLError, ssl.CertificateError): return None, "Its certificate is not one this machine trusts.", False
    except urllib.error.URLError as e: return None, "Its certificate is not one this machine trusts." if isinstance(e.reason, ssl.SSLError) else "Home Assistant did not answer there.", False
    except (OSError, ValueError, AssertionError): return None, "Something answered there, but it is not Home Assistant.", False
    n, names = {}, set()
    for e in E: # names, states and places of single things are looked at here and dropped here
        if not isinstance(e, dict): continue
        k = str(e.get("entity_id", "")).split(".")[0]
        if k in COUNT: n[k] = n.get(k, 0) + 1
        if k in ("media_player", "remote"): names.add(norm((e.get("attributes") or {}).get("friendly_name", "")))
    return {"joins": sorted({c.split(".")[0] for c in C if isinstance(c, str) and re.fullmatch(r"[a-z0-9_]+(\.[a-z0-9_]+)?", c)}), "count": n, "tvs": sorted(t for t in tvs if norm(t) in names)}, "", False


# ---- Proxmox. It makes its own certificate, so the person checks its fingerprint once and it is held to that
class Unknown(Exception): pass

def pve(url, paths, key, pin):
    u = urllib.parse.urlsplit(url); out = []
    def reach(ctx):
        c = Tls(u.hostname, u.port or 443, timeout=12, context=ctx); c.connect(); return c
    for p in paths:
        assert p in PVE; loose = ssl.create_default_context(); loose.check_hostname = False; loose.verify_mode = ssl.CERT_NONE; c = None
        try: c = reach(loose if pin else ssl.create_default_context())
        except ssl.SSLCertVerificationError: c = reach(loose)
        else:
            if not pin: loose = None
        try:
            if loose: # nothing is sent until the certificate is the one the person agreed to
                f = hashlib.sha256(c.sock.getpeercert(True)).hexdigest()
                if f != pin: raise Unknown(f)
            c.request("GET", "/api2/json" + p, headers={"Authorization": "PVEAPIToken=" + key}); r = c.getresponse()
            if r.status != 200: raise urllib.error.HTTPError(url, r.status, "", None, None)
            t = r.read(40_000_001); assert len(t) <= 40_000_000; out.append(json.loads(t)["data"])
        finally: c.close()
    return out


def lookpve(url, key, pin=""): # the same three, and the fingerprint when the person has to check it
    good, why = address(url, "proxmox")
    if not good: return None, why, False, ""
    try:
        R, = pve(good, PVE[:1], key, pin); can = {p for x in (R or {}).values() for p in x}; more = sorted(p for p in can if not p.endswith(".Audit"))
        if more: return None, f"This key can change things ({', '.join(more[:3])}{' and more' if len(more) > 3 else ''}), so I will not use it. Make one that only has the PVEAuditor role.", False, ""
        if not can & {"VM.Audit", "Sys.Audit"}: return None, "Proxmox took the key, but it may not see anything. Give its user the PVEAuditor role on /.", False, ""
        L, = pve(good, PVE[1:], key, pin); assert isinstance(L, list)
    except Unknown as e: return None, "Its certificate is not the one you agreed to, so no key was sent." if pin else "", False, str(e)
    except urllib.error.HTTPError as e: return None, "Proxmox did not accept the key. Check both parts, or make a new one." if e.code in (401, 403) else f"It answered with error {e.code}.", e.code in (401, 403), ""
    except (ValueError, AssertionError, KeyError, TypeError, AttributeError, http.client.HTTPException): return None, "Something answered there, but it is not Proxmox.", False, ""
    except OSError: return None, "Proxmox did not answer there.", False, ""
    L = [x for x in L if isinstance(x, dict)]; t = lambda v: str(v or "")[:80]
    return {"nodes": [{"name": t(x.get("node")), "up": x.get("status") == "online"} for x in L if x.get("type") == "node"],
            "guests": [{"name": t(x.get("name")) or f"{x.get('vmid')}", "id": x.get("vmid"), "node": t(x.get("node")), "kind": x["type"], "up": x.get("status") == "running"} for x in L if x.get("type") in ("qemu", "lxc") and not x.get("template")]}, "", False, ""


# ---- where the keys are kept: one file for each program, a list of {url, key}
def store(data, app): assert app in NAMES; return pathlib.Path(data) / (app + ".key")

def kept(data, app):
    try: return [x for x in json.loads(store(data, app).read_text()) if x["url"] and x["key"]]
    except (OSError, ValueError, KeyError, TypeError): return []

def keep(data, app, d): # one key for one address. Home Assistant has only one
    save(data, app, [x for x in kept(data, app) if app != "homeassistant" and x["url"] != d["url"]] + [d])

def save(data, app, l):
    p = store(data, app)
    if not l: return p.unlink(missing_ok=True)
    p.parent.mkdir(mode=0o700, exist_ok=True); t = p.with_suffix(".new.key"); t.unlink(missing_ok=True)
    with os.fdopen(os.open(t, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as f: json.dump(l, f)
    t.replace(p)

def forget(data, app, url=""): save(data, app, [x for x in kept(data, app) if url and x["url"] != url])
