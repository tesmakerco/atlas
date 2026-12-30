"""Finds logos for well-known programs and online services by itself, and keeps them fresh.
The list of names comes here and is searched on this machine. Only then is a logo asked for, by its public name: never the name of a project, a machine, an account or a person. Only the site that was asked may answer: a redirect or an icon elsewhere is refused."""
import base64, concurrent.futures as cf, datetime, json, pathlib, re, urllib.error, urllib.parse, urllib.request

FROM = "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons@main/" # a public collection made for home servers, Apache 2.0
CDN = "cdn.jsdelivr.net"; MOST = 110_000; NOTONE = {"linuxserver", "hotio", "home-assistant", "home-assistant-libs", "library"} # these pack other people's programs
END = r"(?:[-_](?:server|ce|ee|docker|client|gateway|daemon|web|app|api|bin|dedicated))+$"
key = lambda t: re.sub(r"[^a-z0-9]", "", (t or "").lower())
base = lambda image: re.sub(r"@.*$|:[^/]*$", "", image or "").rsplit("/", 1)[-1]
theirs = lambda image: "/" in (image or "") and not image.startswith(("sha256:", "localhost", "$", "127."))


def at(url, site): # is this address on that site
    try: u = urllib.parse.urlsplit(url); h = (u.hostname or "").lower(); return u.scheme == "https" and u.port in (None, 443) and not u.username and (h == site or h.endswith("." + site))
    except ValueError: return False


def fetch(url, most, site):
    if not at(url, site): raise ValueError("another site")
    class Safe(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, r, f, c, m, h, new): return super().redirect_request(r, f, c, m, h, new) if at(new, site) else None
    with urllib.request.build_opener(Safe).open(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (compatible; atlas)"}), timeout=8) as r: b = r.read(most + 1); return b if len(b) <= most else b"", r.geturl()


def picture(b): # what it really is, by its first bytes. A drawing that could load or run something is refused
    k = "png" if b[:8] == b"\x89PNG\r\n\x1a\n" else "jpeg" if b[:3] == b"\xff\xd8\xff" else "webp" if b[:4] == b"RIFF" and b[8:12] == b"WEBP" else "x-icon" if b[:4] == b"\0\0\1\0" else "svg+xml" if b"<svg" in b[:1500] and not re.search(rb"<script|<foreignObject|\son\w+\s*=|<!ENTITY|href\s*=\s*[\"']\s*(?!#|data:image)", b, re.I) else None
    return f"data:image/{k};base64,{base64.b64encode(b).decode()}" if k and 60 < len(b) <= MOST else None


def names(C): # the ways a name in the collection can be written, on this machine
    A, also = {}, {}
    for n, x in C.items():
        A.setdefault(key(n), n)
        for a in x[1]: also.setdefault(key(a), set()).add(n)
    return {**{a: min(n) for a, n in also.items() if len(n) == 1 and len(a) > 3}, **A}


def want(n, N, known, A): # where its logo could be: ("list", name) or ("site", domain)
    if n["kind"] == "cloud":
        k = known.get("logos", {}).get(key(n["name"])) or A.get(key(n["name"])); d = next((d for d, x in known["cloud"].items() if x[0] == n["name"]), None)
        return ("list", k) if k else ("site", d) if d else None
    if n["kind"] != "service": return None
    img = n.get("image") or ""; b = base(img).lower() if theirs(img) else ""; own = N.get(n["in"], {}).get("kind") in ("project", "app") and not b
    for w in ([b, re.sub(END, "", b)] if b else []) + ([] if own or img and not b else [n["name"].lower(), re.sub(END, "", n["name"].lower())]):
        if k := w and (known.get("logos", {}).get(key(w)) or A.get(key(w))): return "list", k
    o = img.split("/")[-2].lower() if b and "/" in img else "" # nothing for the program itself, so whoever made it
    if o and o not in NOTONE and (k := A.get(key(o))): return "list", k
    return None


def get(how, what, forms):
    if how == "list":
        for f in ("svg", "webp", "png"):
            if f in forms and (p := picture(fetch(FROM + f"{f}/{urllib.parse.quote(what)}.{f}", MOST, CDN)[0])): return p
    else: # what its own front page gives the browser for its tab
        b, came = fetch(f"https://{what}/", 2_000_000, what); best = []
        for t in re.findall(r"<link\b[^>]*>", b.decode("utf8", "replace"), re.I):
            a = {k.lower(): v for k, _, v in re.findall(r"""([\w-]+)\s*=\s*(["']?)([^"'>\s]+(?:\s[^"'>]*)?)\2""", t)}; rel = a.get("rel", "").lower()
            if "icon" in rel and "mask" not in rel and a.get("href"): best.append((0 if ".svg" in a["href"] else 1, abs(int((re.search(r"\d+", a.get("sizes", "")) or [180 if "apple" in rel else 32])[0]) - 128), urllib.parse.urljoin(came, a["href"].replace("&amp;", "&"))))
        for u in [x[2] for x in sorted(best)][:3] + [urllib.parse.urljoin(came, "/favicon.ico")]:
            try:
                if at(u, what) and (p := picture(fetch(u, MOST, what)[0])): return p
            except (OSError, ValueError): pass


def renew(N, known, K, now=None): # K is what is kept from before. Gives back what to keep, and what happened
    now = now or datetime.datetime.now().astimezone(); K = {"list": K.get("list", {}), "at": K.get("at", ""), "got": dict(K.get("got", {}))}
    old = lambda t, days: not t or now - datetime.datetime.fromisoformat(t) > datetime.timedelta(days=days); said = []
    if old(K["at"], 7):
        try:
            with cf.ThreadPoolExecutor(2) as ex: m, t = [json.loads(x[0]) for x in ex.map(lambda p: fetch(FROM + p, 8_000_000, CDN), ("metadata.json", "tree.json"))]
            T = {f: {x.rsplit(".", 1)[0] for x in t[f]} for f in ("svg", "webp", "png")}; L = {n: [[f for f in T if n in T[f]], [a for a in x.get("aliases") or [] if isinstance(a, str)], str((x.get("update") or {}).get("timestamp", ""))] for n, x in m.items() if re.fullmatch(r"[\w.+-]+", n)}
            if len(L) > 100: K["list"], K["at"] = L, now.isoformat(timespec="minutes")
        except (OSError, ValueError, KeyError, TypeError, AttributeError): said.append("The logo collection did not answer. The logos from before are kept.")
    A = names(K["list"]); jobs = {}
    for n in N.values():
        if w := want(n, N, known, A): jobs[":".join(w)] = w
    def one(k):
        how, what = jobs[k]; x = K["got"].get(k, {}); L = K["list"].get(what, [[], [], ""]) if how == "list" else [[], [], ""]
        if x and not (how == "list" and L[0] and x.get("stamp") != L[2]) and not old(x["at"], 30 if x.get("pic") else 7): return k, x, False
        try: p = get(how, what, L[0])
        except (OSError, ValueError): return k, x, False # try again next time
        return k, {"pic": p or x.get("pic"), "at": now.isoformat(timespec="minutes"), "stamp": L[2]}, bool(p and p != x.get("pic"))
    with cf.ThreadPoolExecutor(8) as ex: R = list(ex.map(one, jobs))
    K["got"] = {k: x for k, x, _ in R if x}; new = sum(n for *_, n in R); said.append(f"logos: {sum(bool(x.get('pic')) for x in K['got'].values())} found online" + (f", {new} new or changed" if new else "")); return K, said


def own(n, N, known, K): # the logo kept for one thing, or nothing
    w = want(n, N, known, names_(K)); x = K.get("got", {}).get(":".join(w), {}) if w else {}; return (":".join(w), x["pic"]) if x.get("pic") else None


def names_(K, _c={}): # the same list is not read twice
    if _c.get("at") != (K.get("at"), len(K.get("list", {}))): _c.update(at=(K.get("at"), len(K.get("list", {}))), A=names(K.get("list", {})))
    return _c["A"]
