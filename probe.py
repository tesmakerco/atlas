#!/usr/bin/env python3
"""Looks at one machine and prints what it found as JSON. It only reads. It runs here, or on another machine over ssh.

From code it keeps only: file names, sizes, names of functions, which file names another, and the hosts, ports and
folders it mentions. The text it keeps is short: one sentence on what a project is, comments from compose files and the
descriptions of jobs. It also keeps a project's icon. Files that usually hold secrets are never opened.
From Home Assistant's own lists it keeps lights, plugs and the like. From a web page that runs here it keeps the logo."""
import base64, collections, concurrent.futures, functools, http.client, json, os, re, shlex, socket, subprocess, sys, time, unicodedata, urllib.parse
import html, xml.etree.ElementTree as ET

ARGS = json.loads(sys.argv[1]) if len(sys.argv) > 1 else {}
HOME = os.path.expanduser("~"); REAL = os.path.realpath(HOME)
ROOTS = [os.path.normpath(os.path.expanduser(r)) for r in ARGS.get("roots", [])] # folders the owner added by hand
def short(p): return "~" + p[len(HOME):] if (p + "/").startswith(HOME + "/") else p
def low(s): return unicodedata.normalize("NFC", s).lower() # a Mac spells an accent in two parts
def mapped(p): # the same folder, written from the home folder that everything else is written from
    p = re.sub("^//+", "/", os.path.normpath(p)); p = p[8:] if p.startswith("/private/") else p # a Mac keeps /etc and /tmp there
    real = REAL[8:] if REAL.startswith("/private/") else REAL; return HOME + p[len(real):] if (p + "/").startswith(real + "/") else p


def plainly(c): # one way to write a folder, however it was typed: ~/a/ and /home/me/a are the same one
    return low(short(mapped(os.path.expanduser(c)))) if "/" in c or c == "~" else low(c)


CLOSED = {plainly(x) for c in ARGS.get("closed", []) for x in ([c, os.path.realpath(os.path.expanduser(c))] if "/" in c or c == "~" else [c])}   # folders the owner keeps shut: the name shows, nothing inside is read
OPENED = {plainly(c) for c in ARGS.get("opened", [])}   # folders the owner opened, though the name looked private
SKIP = {"node_modules", "venv", "env", "site-packages", "__pycache__", "target", "build", "dist", "out", "vendor", "cache", "caches", "tmp", "temp", "logs",
        "library", "applications", "documents", "downloads", "pictures", "music", "videos", "movies", "desktop", "public", "templates", "games", "steam", "snap", "go", "retired", "trash", "coverage", "site", "obj", "bin_", "pods", "deriveddata"}
PRIVATE = re.compile(r"(^|[-_ .])(personal|private|financ\w*|tax(es)?|bank\w*|medical|health\w*|legal|estate|payroll|quickbooks|passwords?|secrets?|diary|journal|insurance|invoices?)([-_ .]|$)", re.I)
PRIVATE_FILE = re.compile(r"vitals|health(?!z|check|y)|medical|nutrition|fitness|weight|diagnos|tax|bank|payroll|invoice|passport", re.I)
SECRET = re.compile(r"(^|/)(\.env.*|.*\.env|.*\.(pem|key|p12|pfx|jks|keystore|kdbx|ovpn)|id_(rsa|ed25519|ecdsa).*|.*token|auth\.json|\.?credentials.*|secrets?\..*|\.netrc|\.npmrc|\.pypirc|.*\.sqlite3?|.*\.db)$", re.I)
OLD = re.compile(r"(^|[-_/. ])(_?deprecated|backups?|bak|old|archives?|copy|pre-deploy)([-_/. \d]|$)", re.I)
MARK = {"package.json", "pyproject.toml", "cargo.toml", "go.mod", "build.gradle", "build.gradle.kts", "pom.xml", "gemfile", "composer.json", "makefile", "setup.py", "requirements.txt", "cmakelists.txt", "platformio.ini", "pubspec.yaml", "package.swift", "dockerfile", "shell.nix", "flake.nix"}
COMPOSE = {"compose.yml", "compose.yaml", "docker-compose.yml", "docker-compose.yaml"}
CODE = {".gradle": "Build file", ".py": "Python", ".js": "JavaScript", ".mjs": "JavaScript", ".ts": "TypeScript", ".tsx": "TypeScript", ".jsx": "JavaScript", ".rs": "Rust", ".go": "Go", ".kt": "Kotlin", ".java": "Java", ".swift": "Swift", ".c": "C", ".h": "C", ".cpp": "C++", ".cs": "C#",
        ".rb": "Ruby", ".php": "PHP", ".lua": "Lua", ".qml": "QML", ".sh": "Shell", ".fish": "Shell", ".html": "Web page", ".css": "Styles", ".vue": "Vue", ".svelte": "Svelte", ".dart": "Dart", ".ex": "Elixir", ".sql": "SQL", ".frag": "Shader", ".glsl": "Shader", ".nix": "Nix", ".gd": "Godot"}
CONF = {".yml", ".yaml", ".toml", ".json", ".ini", ".conf", ".service", ".timer", ".socket", ".cfg"}
TESTY = re.compile(r"(^|/)(tests?|__tests__|spec|specs|fixtures?|examples?|docs?|evals?|testdata|mocks?)(/|$)|(^|/)(test_[^/]*|[^/]*[._-](test|spec)\.\w+)$", re.I)
URL = re.compile(r"\b(?:https?|wss?|mqtts?|redis|postgres(?:ql)?|mysql|mongodb|amqp|tcp|rtsp)://(?:[^\s/@\"'`]*@)?(\[?[A-Za-z0-9._-]+\]?)(?::(\d{2,5}))?")
HOSTPORT = re.compile(r"(?<![\w.@/-])([A-Za-z][A-Za-z0-9-]*(?:\.[A-Za-z0-9-]+)*|\d{1,3}(?:\.\d{1,3}){3}):(\d{2,5})(?![\w.:])")


def run(*cmd, t=12, cwd=None):
    if cmd[0] == "git": cmd = ("git", "-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "-c", "log.showSignature=false", "-c", "gpg.program=false", "-c", "gpg.ssh.program=false", "-c", "gpg.x509.program=false", *cmd[1:]) # a folder you downloaded must not make git start something
    try: return subprocess.run(cmd, capture_output=True, text=True, timeout=t, cwd=cwd, errors="replace", env={**os.environ, "GIT_OPTIONAL_LOCKS": "0", "GIT_NO_LAZY_FETCH": "1", "LC_ALL": "C"}).stdout
    except (OSError, subprocess.SubprocessError): return ""


def slurp(p, most=300_000):
    try:
        if not mayopen(p) or os.path.getsize(p) > most: return ""
        with open(p, encoding="utf8", errors="strict") as f: return f.read()
    except (OSError, UnicodeError): return ""




def ls(d):
    try: return sorted(os.scandir(d), key=lambda e: e.name)
    except OSError: return []


# ---- projects -----------------------------------------------------------------------------------------------
@functools.lru_cache(None)
def closed(d): # the folder the owner closed that d is in, or is, by its written path and by where it really is. Every way to a folder asks this before it looks inside
    for d in dict.fromkeys((mapped(d), mapped(os.path.realpath(d)))):
        while True:
            if low(short(d)) in CLOSED or low(os.path.basename(d)) in CLOSED and not (HOME + "/").startswith(d + "/"): return d
            if d == os.path.dirname(d): break
            d = os.path.dirname(d)


def shut(d): # why a folder is kept shut, or nothing. Closed wins from an opened folder inside it
    n = low(os.path.basename(d))
    if closed(d): return "you closed it"
    if n in OPENED or low(short(d)) in OPENED: return None
    if PRIVATE.search(n): return "its name looks private"
    if any(e.is_dir(follow_symlinks=False) and PRIVATE.search(e.name) for e in ls(d)): return "it holds folders that look private"


def inside(d, f): # is there a closed or private folder on the way from d to the file f
    for x in f.split("/")[:-1]:
        d += "/" + x; n, s = low(x), low(short(d))
        if n in CLOSED or s in CLOSED: return True
        if n not in OPENED and s not in OPENED and PRIVATE.search(x) and not any((r + "/").startswith(d + "/") for r in ROOTS): return True
    return False


@functools.lru_cache(None)
def opendir(d): # may files in this folder be opened: neither it nor a folder above it is kept shut
    if closed(d): return False
    at, f = (HOME, d[len(HOME) + 1:]) if (d + "/").startswith(HOME + "/") else ("", d.lstrip("/"))
    if inside(at, f + "/x" if f else "x"): return False
    while d not in ("/", "", HOME):
        if {e.name.lower() for e in ls(d)} & (MARK | COMPOSE | {".git"}) and shut(d): return False
        d = os.path.dirname(d)
    return True


def mayopen(p): # every file this program opens in someone's folders passes here first, by its written path and by where it really is
    p = os.path.normpath(p); r = mapped(os.path.realpath(p))
    if SECRET.search(p) or SECRET.search(r): return False
    if p.startswith(("/etc/", "/sys/")): return opendir(os.path.dirname(p)) and not closed(os.path.dirname(r)) and trail(p, r)
    if PRIVATE_FILE.search(os.path.basename(p)) or PRIVATE_FILE.search(os.path.basename(r)) or os.path.islink(p) and not r.startswith(HOME + "/"): return False
    return opendir(os.path.dirname(p)) and opendir(os.path.dirname(r)) and trail(p, r)


TRAIL = set() # the folders the last thing was read from. Kept with it, so that it can be dropped when one of them is closed while this machine sleeps
def trail(*files): TRAIL.update(short(os.path.dirname(f)) for f in files); return True
def came(): d = sorted(TRAIL); TRAIL.clear(); return d


def raw(p): # a picture
    if not mayopen(p): return b""
    with open(p, "rb") as f: return f.read()


def hunt(d, depth=0): # every folder that is a project by its own marks
    es = ls(d); names = {e.name.lower() for e in es}; git = ".git" in names; mark = git or names & (MARK | COMPOSE)
    if depth and mark: yield d, git; return
    if depth > 4: return
    for e in es:
        if not e.is_dir(follow_symlinks=False) or e.name.startswith(".") or e.name.lower() in SKIP or {"bin", "lib"} <= {x.name for x in ls(e.path)} and not os.path.isdir(e.path + "/.git"): continue
        if depth and shut(e.path) or shut(e.path) == "you closed it": yield e.path, False; continue
        if not depth and PRIVATE.search(e.name): continue
        yield from hunt(e.path, depth + 1)


def data_of(got): # folders that only hold what a service keeps: a compose file mounts them, or they carry the name of its container
    names, mounts = set(), []
    for p in got:
        if shut(p) or not got[p] and OLD.search(os.path.basename(p)): continue
        for e in ls(p):
            if e.name.lower() in COMPOSE:
                for k, v in compose(e.path)["services"].items(): names |= {k.lower(), v.get("called", k).lower()}; mounts += [os.path.normpath(os.path.join(p, os.path.expanduser(m))) for m in v["mounts"]]
    return names, mounts


def find():
    got = {}
    for root in [HOME, "/srv", *map(os.path.expanduser, ARGS.get("roots", []))]:
        if os.path.isdir(root): got.update({os.path.normpath(root): False} if closed(root) else dict(hunt(root)))
    names, mounts = data_of(got); homes = collections.Counter(os.path.dirname(p) for p in got) # a folder that holds several projects: what else is in it is likely one too
    for w, n in homes.items():
        if n < 3 or w == HOME: continue
        for e in ls(w):
            if e.is_dir(follow_symlinks=False) and not e.name.startswith(".") and e.path not in got and e.name.lower() not in SKIP and not any(p.startswith(e.path + "/") for p in got) and not (e.name.lower() in names or any((m + "/").startswith(e.path + "/") for m in mounts)) and ls(e.path): got[e.path] = False
    return got


def listing(p, git): return [f for f in every(p, git) if not inside(p, f)] # what is in a closed or private folder is never opened


def every(p, git):
    if git:
        out = run("git", "-C", p, "ls-files", "-z"); fs = [f for f in out.split("\0") if f]
        if fs: return fs
    fs = []
    for d, ds, ns in os.walk(p):
        ds[:] = sorted(x for x in ds if not x.startswith(".") and x.lower() not in SKIP and not inside(d, x + "/")); fs += [os.path.relpath(os.path.join(d, n), p) for n in ns if not n.startswith(".")]
        if len(fs) > 4000: break
    return fs


def about(p): # what it says about itself
    for f, pat in (("package.json", r'"description"\s*:\s*"([^"]{8,200})"'), ("pyproject.toml", r'(?m)^description\s*=\s*"([^"]{8,200})"'), ("Cargo.toml", r'(?m)^description\s*=\s*"([^"]{8,200})"')):
        m = re.search(pat, slurp(os.path.join(p, f)));
        if m: return m[1], f
    for f in ("README.md", "readme.md"): # a banner often says it best
        if m := re.search(r"""<img\b[^>]*\balt="([^"]{50,400})\"""", slurp(os.path.join(p, f))[:3000]):
            t = re.sub(r"\s+", " ", html.unescape(m[1])).strip(); w = re.split(r"(?<=[.!?])\s", t)
            if len(w) > 1 and "\u00b7" not in t:
                while len(w) > 1 and len(w[0]) < 60: w[:2] = [w[0] + " " + w[1]]
                return w[0][:200], f
    for f in ("README.md", "readme.md", "README", "QUICKSTART.md", "AGENTS.md"):
        for para in re.split(r"\n\s*\n", slurp(os.path.join(p, f))):
            if re.search(r"\d{4}-\d\d-\d\d|\S@\S|\b(?=[A-Z0-9]*\d)(?=[A-Z0-9]*[A-Z])[A-Z0-9]{9,}\b", para[:300]): continue # a dated note, an address or a serial number is not what the project is
            if re.match(r"\s*(on|in|since)\s+(\d{1,2}\s+)?(january|february|march|april|may|june|july|august|september|october|november|december)\b|\s*(i|we|my|this (directory|folder|file)|nothing|no)\s|[^.]*\bleft out\b", para, re.I): continue # a story, not a description
            t = re.sub(r"\s+", " ", re.sub(r"!?\[([^\]]*)\]\([^)]*\)|[*_`]", r"\1", para)).strip()
            if len(t) > 25 and not re.search(r"\?$|\w\.\w+/|https?:", re.split(r"(?<=[.!?])\s", t)[0]) and not re.match(r"(do not|don't|note|rule|state|warning|this file|read |see |living notes|agents?:)", t, re.I) and not re.match(r"[#<|>\-\d!=]|```", t): return re.sub(r"^(What|About|Purpose|Summary):\s*(.)", lambda m: m[2].upper(), re.split(r"(?<=[.!?])\s", t)[0])[:200], f
    own_ = sorted(x for x in ls_(p) if x.endswith((".py", ".sh")))
    for f in own_ if len(own_) < 4 else []: # a script that opens by saying what it does
        s = slurp(os.path.join(p, f)); m = re.match(r"(?:#!.*\n)?\s*(?:\"{3}|'{3})(.{20,}?)(?:\n\s*\n|\"{3}|'{3})", s, re.S) or re.match(r"(?:#!.*\n)((?:#(?!!).*\n)+)", s)
        if m and (w := words(m[1].split("\n"))): return w, f
    for f in ("README.md", "PLAN.md", "plan.md", "FINDINGS.md", "NOTES.md", *sorted(x for x in ls_(p) if x.endswith(".md"))): # only a title, but better than nothing
        if (m := re.search(r"(?m)^#\s+(.{12,140})$", slurp(os.path.join(p, f)))) and not re.search(r"\S@\S|\d{4}-\d\d", m[1]): return re.sub(r"[*_`]", "", m[1]).strip(), f
    return "", None


def gitdir(p): # where the history of a project is kept: in it, or in another folder that its .git file or link names
    d = os.path.join(p, ".git"); m = re.match(r"gitdir: (.+)", slurp(d)) if os.path.isfile(d) else None
    d = os.path.realpath(os.path.join(p, m[1].strip()) if m else d); c = slurp(os.path.join(d, "commondir")).strip(); return mapped(os.path.realpath(os.path.join(d, c)) if c else d)


def project(p, git):
    o = {"path": short(p), "git": git}; why = shut(p)
    if why: return o | {"shut": why}
    if not git and OLD.search(os.path.basename(p)): return o | {"shut": "it looks like a backup or an old copy", "old": True}
    if git and not opendir(kept := gitdir(p)): git = o["git"] = False # a second copy of a closed project keeps its history there
    if git: o["from"] = [short(kept)]
    if git:
        g = lambda *a: run("git", "-C", p, *a).strip(); o["born"] = (g("rev-list", "--max-parents=0", "HEAD").split() or [None])[-1]; o["last"], _, w = g("log", "-1", "--format=%cs %ct").partition(" "); o["when"] = int(w or 0); o["branch"] = g("branch", "--show-current"); o["tree"] = os.path.isfile(os.path.join(p, ".git"))
        m = re.search(r"(?:@|//(?:[^/@]*@)?)([\w.-]+)[:/]+([\w.-]+)/([\w.-]+?)(?:\.git)?$", g("remote", "get-url", "origin")); o["remote"] = f"{m[1]}/{m[2]}/{m[3]}" if m else None
        me = g("config", "user.email"); mail = g("log", "-300", "--format=%ae").split("\n"); o["mine"] = round(sum(x == me for x in mail) / max(1, len(mail)), 2) if me else None # only the share is kept, never an address
    return o


def read(o): # the files, what they mention, and which names which
    p = o["path"].replace("~", HOME, 1); jobs = {}; al = every(p, o["git"]); ok = [f for f in al if not inside(p, f)]; fs = [f for f in ok if not SECRET.search(f)]; o["what"], o["whatfrom"] = about(p); hosts, paths, files, texts, lang = {}, {}, [], {}, collections.Counter(); hid = len(al) - len(ok)
    for f in fs[:4000]:
        if PRIVATE_FILE.search(os.path.basename(f)): hid += 1; continue
        ext = os.path.splitext(f)[1].lower(); s = ""
        if (ext in CODE or ext in CONF or not ext) and not f.endswith(("lock.json", "-lock.yaml", ".min.js")) and len(texts) < 1500: s = slurp(os.path.join(p, f))
        if s and not ext and not s.startswith("#!"): s = ""
        n = s.count("\n") + 1 if s else 0; files.append([f, n, CODE.get(ext) or ("Shell" if s and not ext else ""), defs(s) if ext in CODE or s and not ext else []])
        if f.endswith("AndroidManifest.xml") and not TESTY.search(f): o["android"] = "tv" if "leanback" in slurp(os.path.join(p, f)).lower() else o.get("android", "phone")
        if s: texts[f] = s
        if ext in CODE or s and not ext: lang[CODE.get(ext, "Shell")] += n
    for f, s in texts.items():
        if TESTY.search(f) or f.endswith((".css", ".html")) and len(s) > 80_000: continue
        for i, l in enumerate(s.split("\n"), 1):
            if len(l) > 1500 or re.match(r"\s*(#(?!!)|//|\*|<!--|--\s|/\*)", l): continue
            for rx in (URL, HOSTPORT):
                for m in rx.finditer(l):
                    h = m[1].strip("[]").lower()
                    if h.replace("-", "") in ("host", "height", "width", "fontweight", "start", "end", "github", "top", "left", "right", "size", "line", "port", "time"): continue
                    k = f"{h}:{m[2] or ''}"
                    if len(h) > 2 and (rx is URL or h in ("localhost",) or h[0].isdigit() or m[2] and int(m[2]) > 79): hosts.setdefault(k, []).append(f"{f}:{i}") if len(hosts.get(k, [])) < 4 else None
            for m in re.finditer(r"\b([A-Za-z][\w@-]+)\.(?:service|timer)\b", l): jobs.setdefault(m[1], []).append(f"{f}:{i}")
            for m in re.finditer(r"(?:~|\$HOME|\$\{HOME\}|%h|" + re.escape(HOME) + r")/([\w.][\w./-]+)", l): paths.setdefault("~/" + m[1].rstrip("/."), []).append(f"{f}:{i}")
    when = 0
    for f in texts:
        try: when = max(when, os.path.getmtime(os.path.join(p, f)))
        except OSError: pass
    o["touched"] = time.strftime("%Y-%m-%d", time.localtime(when)) if when else None
    base = collections.defaultdict(list)
    for f, n, l, _ in files:
        if f in texts: b = os.path.basename(f); base[b].append(f); base[os.path.splitext(b)[0]].append(f)
    one = {b: v[0] for b, v in base.items() if len(set(v)) == 1 and len(b) > 2}; ties = set(); near = lambda f, w: next((g for g in base.get(w, []) if os.path.dirname(g) == os.path.dirname(f)), one.get(w))
    for f, s in texts.items(): # an import, or another file's name in quotes
        for m in re.finditer(r"(?m)^\s*(?:from\s+([\w.]+)\s+import\s+([\w, ()*]+)|import\s+([\w., ]+)|(?:pub )?mod\s+(\w+);|use\s+crate::\{?([\w:, {}]+)|(?:source|\.)\s+(\S+))|(?:from|import|require\(|src=|href=)\s*[\"']([^\"']+)[\"']|[\"'/]([\w-]+\.\w{1,6})[\"'\s)]", s):
            for w in re.split(r"[\s,{}():]+|(?<=\w)\.(?=\w+(?:$|[\s,]))", " ".join(x for x in m.groups() if x)):
                g = near(f, os.path.basename(w))
                if g and g != f: ties.add((f, g))
        if len(ties) > 4000: break
    o.update(jobs={k: v[:4] for k, v in jobs.items()}, files=files, ties=sorted(ties)[:4000], hosts=hosts, paths={k: v[:3] for k, v in paths.items()}, lang=lang.most_common(4), lines=sum(lang.values()), hidden=hid, compose=[compose(os.path.join(p, f)) for f in fs if os.path.basename(f).lower() in COMPOSE and not TESTY.search(f)])
    if not o["compose"]: o["compose"] = [compose(e.path) for e in ls(p) if e.name.lower() in COMPOSE]
    return o


DEF = re.compile(r"(?m)^[ \t]{0,8}(?:export\s+)?(?:default\s+)?(?:pub(?:\([^)]*\))?\s+|private\s+|public\s+|internal\s+|protected\s+|override\s+|static\s+|suspend\s+|data\s+|abstract\s+|async\s+)*(?:def|function\*?|fn|fun|func|class|struct|enum|trait|interface|object|impl)\s+([A-Za-z_]\w+)|^([a-zA-Z_][\w-]+)\s*\(\)\s*\{|^\s{0,4}(?:export\s+)?const\s+(\w+)\s*=\s*(?:async\s*)?(?:\([^)]*\)|\w+)\s*=>")
def defs(s): # the named pieces inside a file, and the line each starts on
    out, seen, at, line = [], set(), 0, 1
    for m in DEF.finditer(s):
        w = m[1] or m[2] or m[3]; line += s.count("\n", at, m.start(m.lastindex)); at = m.start(m.lastindex)
        if w not in seen: seen.add(w); out.append([w, line])
        if len(out) > 79: break
    return out


def words(l): # the first plain sentence of some comment lines
    t = re.sub(r"\s+", " ", " ".join(re.sub(r"^\s*#+\s?", "", x) for x in l)).strip(); t = re.sub(r"^[\w.-]+( [\w.-]+){0,2}: ", "", t); t = re.split(r"(?<=[.!?])\s", t)[0][:180]
    return "" if len(t) < 15 or re.search(r"\S@\S|https?:|\w=\S|\d{4}-\d\d|^(do not|don't|note|todo|see |run |usage|docker )|[{}<>|]", t, re.I) else t[0].upper() + t[1:]


def says(path): # what the comments in a compose file say about it, and about each service in it
    L = slurp(path).split("\n"); top, o, inside, at = [], {}, False, 0
    for l in L:
        if not l.startswith("#"): break
        if not l.strip("# "): break
        top.append(l)
    for i, l in enumerate(L):
        if re.match(r"\S", l) and not l.startswith("#"): inside = l.startswith("services:"); at = 0; continue
        m = inside and re.match(r"( +)[\"']?([\w.-]+)[\"']?:\s*(#.*)?$", l)
        if not m or at and len(m[1]) != at: continue
        at = len(m[1]); j = i
        while j and L[j - 1].strip().startswith("#"): j -= 1
        k = i + 1
        while k < len(L) and L[k].strip().startswith("#"): k += 1
        if w := words(L[j:i]) or words(L[i + 1:k]) or words([m[3]] if m[3] else []): o[m[2]] = w
    return (words(top) if top and re.match(r"#\s*[\w.-]+( [\w.-]+){0,2}: |#\s*(the|a|an) ", top[0], re.I) else ""), o


def compose(path): # enough of the format for what we need, with no library: indents, keys and lists
    rows = [(len(l) - len(l.lstrip()), l.strip()) for l in slurp(path).split("\n") if l.strip() and not l.strip().startswith("#")]; out, at, key, svc, inside = {}, 0, None, None, False
    clean = lambda v: re.sub(r"\$\{\w+:-([^}]*)\}", r"\1", re.sub(r"\s+#.*$", "", v).strip().strip("\"'"))
    for ind, l in rows:
        if ind == 0: inside = l.startswith("services:"); at = 0; continue
        if not inside: continue
        at = at or ind
        if ind == at and (m := re.match(r"[\"']?([\w.-]+)[\"']?:", l)): svc = out[m[1]] = {"image": "", "ports": [], "mounts": [], "needs": [], "hosts": {}, "build": None}; deep = None; continue
        if svc is None: continue
        deep = deep or ind
        if ind == deep and (m := re.match(r"([\w-]+):\s*(.*)$", l)):
            key, v = m[1], clean(m[2])
            if key == "image": svc["image"] = v
            elif key == "container_name": svc["called"] = v
            elif key == "build" and v: svc["build"] = v
            elif key == "network_mode": svc["net"] = v
            if key in ("environment", "command") and v:
                for rx in (URL, HOSTPORT):
                    for m in rx.finditer(l): svc["hosts"][f"{m[1].lower()}:{m[2] or ''}"] = 1
            if key == "depends_on" and v.startswith("["): svc["needs"] += [clean(x) for x in v.strip("[]").split(",")]
            continue
        v = clean(re.sub(r"^-\s*", "", l))
        if key == "ports":
            m = re.match(r"(?:([\d.]+|\[::1?\]):)?(\d+)(?:-\d+)?:(\d+)", v); w = re.match(r"published:\s*\"?(\d+)", v)
            if m: svc["ports"].append([int(m[2]), m[1] in ("127.0.0.1", "[::1]")])
            elif w: svc["ports"].append([int(w[1]), False])
        elif key == "volumes" and (m := re.match(r"(?:source:\s*)?([.~/$][^:]*)", v)): svc["mounts"].append(m[1])
        elif key == "depends_on": svc["needs"].append(v.rstrip(":")) if re.fullmatch(r"[\w.-]+:?", v) and v.rstrip(":") not in ("condition", "restart", "required") else None
        elif key == "build" and v.startswith("context:"): svc["build"] = clean(v[8:])
        if m := re.match(r"ipv4_address:\s*[\"']?([\d.]+)", l): svc.setdefault("ips", []).append(m[1])
        if key == "environment" and not re.search(r"pass|key|token|secret|auth|cred|pin\b|salt|user", l.split("=")[0].split(":")[0], re.I): # a setting that is only the name of another container
            for w in re.findall(r"[=:]\s*[\"']?([a-z][a-z0-9-]{3,40})[\"']?\s*$", l): svc.setdefault("names", []).append(w)
        if key in ("environment", "command", "extra_hosts", "labels", "healthcheck"):
            for rx in (URL, HOSTPORT):
                for m in rx.finditer(l): svc["hosts"][f"{m[1].lower()}:{m[2] or ''}"] = 1
    about_, each = says(path)
    for k, w in each.items():
        if k in out: out[k]["says"] = w
    if about_ and (m := re.match(r"#\s*([\w.-]+): ", slurp(path))):
        for k, v in out.items():
            if m[1].lower() in (k.lower(), v.get("called", "").lower()): v["says"] = about_
    return {"file": short(path), "about": about_, "services": {k: v | {"hosts": sorted(v["hosts"])} for k, v in out.items()}}


# ---- what runs ---------------------------------------------------------------------------------------------
def units():
    out = []
    for where, scope in ((HOME + "/.config/systemd/user", "user"), ("/etc/systemd/system", "system")):
        have = {}
        for l in run("systemctl", *(["--user"] if scope == "user" else []), "list-units", "--all", "--plain", "--no-legend", "--type=service,timer").split("\n"):
            w = l.split()
            if len(w) > 3: have[w[0]] = w[2]
        for e in ls(where) if not closed(where) else []:
            if e.is_symlink() or not e.name.endswith((".service", ".timer")): continue
            came(); s = slurp(e.path); g = lambda k: re.findall(rf"(?m)^{k}=(.*)$", s); ex = " ".join(g("ExecStart")); d = {"HOME": HOME}
            seen = re.findall(r"(?:%h|~|\$HOME|" + re.escape(HOME) + r"|/usr/local|/opt|/srv)/[\w./@-]+", ex + " " + " ".join(g("WorkingDirectory")))
            prog = next((x for x in [os.path.expanduser(w.strip("\"'").lstrip("-@+!:").replace("%h", HOME)) for w in ex.split()] if os.path.isfile(x) and x.startswith((HOME, "/usr/local", "/opt", "/srv")) and "/venv/" not in x and "/.venv/" not in x), None); body = "\n".join(l for l in slurp(prog).split("\n") if not re.match(r"\s*(#|//)", l)) if prog else "" # the script it runs, when anyone may read it
            out.append({"runs": short(prog) if prog else "", "jobs": sorted({m[1] for m in re.finditer(r"\b([A-Za-z][\w@-]+)\.(?:service|timer)\b", body)} - {e.name.rsplit(".", 1)[0]}), "bodyhosts": sorted({f"{m[1].lower()}:{m[2] or ''}" for m in URL.finditer(body)}), "from": came(), "name": e.name, "scope": scope, "what": (g("Description") or [""])[0][:160], "paths": [re.sub(r"^(%h|\$HOME|" + re.escape(HOME) + ")", "~", x) for x in seen], "prog": os.path.basename((shlex.split(ex.lstrip("-@+!"), posix=False) or [""])[0]) if ex and ex.count('"') % 2 == 0 else "", "up": have.get(e.name, "not running"), "once": bool(re.search(r"(?m)^Type=oneshot", s)),  "after": [x for k in ("Requires", "Wants", "After", "BindsTo") for v in g(k) for x in v.split() if x.endswith(".service")], "hosts": sorted({f"{m[1].lower()}:{m[2] or ''}" for rx in (URL, HOSTPORT) for m in rx.finditer(ex)})})
    return out


def ports():
    out = {}
    for l in run("ss", "-tlnpH").split("\n"):
        w = l.split()
        if len(w) > 3 and (m := re.search(r":(\d+)$", w[3])): p = re.search(r'\("([^"]+)",pid=(\d+)', l); out[int(m[1])] = [p[1], cwd(p[2])] if p else out.get(int(m[1]))
    return out


def cwd(pid):
    try: d = os.readlink(f"/proc/{pid}/cwd"); a = open(f"/proc/{pid}/cmdline").read().split("\0"); return next((short(x) for x in a[:4] if x.startswith(HOME)), short(d) if d.startswith(HOME + "/") else "")
    except OSError: return ""


def machine():
    kind = slurp("/sys/class/dmi/id/chassis_type").strip(); port = kind in {"8", "9", "10", "14", "30", "31", "32"}; gui = bool(run("pgrep", "-x", "Hyprland|sway|gnome-shell|kwin_wayland|plasmashell|Xorg").strip())
    name = next((m[1] for m in [re.search(r'(?m)^PRETTY_NAME="?([^"\n]+)', slurp("/etc/os-release"))] if m), sys.platform)
    return {"name": socket.gethostname().split(".")[0], "os": name, "portable": port, "screen": gui, "ips": re.findall(r"inet6? ([\da-f.:]+)/", run("ip", "-o", "addr"))}


def docker(): # only names, pictures, state and doors. Never the settings, which hold passwords
    tool = "docker" if os.path.exists("/var/run/docker.sock") else "podman" if os.path.isdir(HOME + "/.local/share/containers/storage") else None
    if not tool: return None
    try: r = subprocess.run([tool, "ps", "-a", "--format", "{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Ports}}"], capture_output=True, text=True, timeout=12)
    except (OSError, subprocess.SubprocessError): return None
    return [l.split("\t") for l in r.stdout.split("\n") if l.count("\t") == 3] if r.returncode == 0 else None


# ---- the house: what Home Assistant lists, when its files can be read. No key is needed, and nothing is asked of it
KINDS = ("light", "climate", "lock", "cover", "vacuum", "camera", "fan", "humidifier", "siren", "valve", "lawn_mower", "alarm_control_panel", "water_heater", "switch")
def house(got):
    dirs = [os.path.normpath(os.path.join(o["path"].replace("~", HOME, 1), os.path.dirname(c["file"]).replace("~", HOME, 1), os.path.expanduser(m))) for o in got for c in o.get("compose", []) for k, v in c["services"].items() if "home-assistant" in v["image"] or "homeassistant" in v["image"] for m in v["mounts"]]
    for d in dict.fromkeys(dirs + [HOME + x for x in ("/.homeassistant", "/homeassistant", "/homeassistant/config")]):
        came()
        def part(k):
            if not mayopen(f"{d}/.storage/core.{k}_registry"): raise OSError
            with open(f"{d}/.storage/core.{k}_registry", encoding="utf8") as f: return json.load(f)["data"]
        try: rooms = {a.get("id") or a.get("area_id"): a["name"] for a in part("area")["areas"]}; D = part("device")["devices"]; E = part("entity")["entities"]
        except (OSError, ValueError, KeyError, TypeError): continue
        has = collections.defaultdict(set); out = []
        for e in E:
            if not e.get("disabled_by") and not e.get("entity_category"): has[e.get("device_id")].add(e["entity_id"].split(".")[0])
        for x in D: # people, phones, watches, scales and sensors are left where they are
            by = {i[0] for i in x.get("identifiers") or [] if i}; kind = next((k for k in KINDS if k in has[x["id"]]), "router" if any(b.startswith("upnp") for b in by) else None)
            if not kind or x.get("disabled_by") or x.get("entry_type") == "service" or "mobile_app" in by: continue
            t = lambda v: str(v or "").strip()[:60]; out.append({"name": t(x.get("name_by_user") or x.get("name")) or t(x.get("model")) or kind, "kind": kind, "maker": t(x.get("manufacturer")), "model": t(x.get("model")), "room": t(rooms.get(x.get("area_id"))), "matter": "matter" in by})
        return out
    came(); return []


# ---- the icon a project already has in its own files
ICONS = re.compile(r"(^|/)(ic_launcher|favicon|apple-touch-icon|app[-_]?icon|icon|logo)([-_@]?\d+(x\d+)?)?\.(svg|png|webp|jpe?g|ico)$", re.I)
HOMES = re.compile(r"(^|/)(app/src/main|src/main|src-tauri|web|www|public|static|assets?|pics|images|img|icons?|resources|res|frontend|client|ui|app)(/|$)")
A_ = "{http://schemas.android.com/apk/res/android}"
def color(v, P): # an Android color as (rgb, how solid)
    if (m := re.match(r"@color/(\w+)$", v or "")): v = P.get(m[1], "")
    m = re.fullmatch(r"#([0-9a-fA-F]{3,8})", v or "")
    if not m or len(m[1]) not in (3, 4, 6, 8): return None
    h = m[1] if len(m[1]) > 4 else "".join(c * 2 for c in m[1]); return "#" + h[-6:], round(int(h[:2], 16) / 255, 3) if len(h) == 8 else 1


def vector(e, P, box): # an Android drawing, as the same drawing for a browser
    defs, W, H = [], float(e.get(A_ + "viewportWidth")), float(e.get(A_ + "viewportHeight")); q = lambda v: html.escape(v, quote=True); num = lambda x, k, d="0": str(float(x.get(A_ + k, d)))
    def paint(x, k):
        if g := x.find(f"{{http://schemas.android.com/aapt}}attr[@name='android:{k}']/gradient"):
            i = f"g{box}{len(defs)}"; r = g.get(A_ + "type") == "radial"; at = [(t.get(A_ + "offset", "0"), t.get(A_ + "color")) for t in g.findall("item")] or [(o, g.get(A_ + c)) for o, c in (("0", "startColor"), (".5", "centerColor"), ("1", "endColor")) if g.get(A_ + c)]
            stops = "".join(f'<stop offset="{float(o)}" stop-color="{c[0]}" stop-opacity="{c[1]}"/>' for o, v in at if (c := color(v, P))); where = f'cx="{num(g, "centerX")}" cy="{num(g, "centerY")}" r="{num(g, "gradientRadius")}"' if r else f'x1="{num(g, "startX")}" y1="{num(g, "startY")}" x2="{num(g, "endX")}" y2="{num(g, "endY")}"'
            defs.append(f'<{"radial" if r else "linear"}Gradient id="{i}" gradientUnits="userSpaceOnUse" {where}>{stops}</{"radial" if r else "linear"}Gradient>'); return f"url(#{i})", 1
        return color(x.get(A_ + k), P)
    def walk(e):
        o = ""
        for x in e:
            if x.tag == "group": px, py = num(x, "pivotX"), num(x, "pivotY"); o += f'<g transform="translate({float(num(x, "translateX")) + float(px)} {float(num(x, "translateY")) + float(py)}) rotate({num(x, "rotation")}) scale({num(x, "scaleX", "1")} {num(x, "scaleY", "1")}) translate({-float(px)} {-float(py)})">{walk(x)}</g>'
            elif x.tag == "path":
                f, s = paint(x, "fillColor"), paint(x, "strokeColor"); o += f'<path d="{q(x.get(A_ + "pathData", ""))}" fill="{f[0] if f else "none"}" fill-opacity="{(f[1] if f else 1) * float(num(x, "fillAlpha", "1"))}"' + (' fill-rule="evenodd"' if x.get(A_ + "fillType") == "evenOdd" else "") + (f' stroke="{s[0]}" stroke-opacity="{s[1] * float(num(x, "strokeAlpha", "1"))}" stroke-width="{num(x, "strokeWidth")}" stroke-linecap="{q(x.get(A_ + "strokeLineCap", "butt"))}" stroke-linejoin="{q(x.get(A_ + "strokeLineJoin", "miter"))}"' if s else "") + "/>"
        return o
    body = walk(e); return f'<svg x="0" y="0" width="108" height="108" viewBox="0 0 {W} {H}"><defs>{"".join(defs)}</defs>{body}</svg>'


def drawn(res, ref, P, deep=0): # what @drawable/icon or @mipmap/icon points at: ("svg", inside) or ("file", path)
    if c := color(ref, P): return "svg", f'<rect width="108" height="108" fill="{c[0]}" fill-opacity="{c[1]}"/>'
    m = re.fullmatch(r"@(drawable|mipmap)/(\w+)", ref or "")
    if not m or deep > 3: return None
    fs = [os.path.join(res, d, m[2] + x) for d in ls_(res) if d.split("-")[0] == m[1] and "night" not in d for x in (".xml", ".webp", ".png", ".jpg", ".jpeg") if os.path.isfile(os.path.join(res, d, m[2] + x)) and not os.path.islink(os.path.join(res, d, m[2] + x))]
    pic = [f for f in fs if not f.endswith(".xml") and os.path.getsize(f) <= 60_000]
    if pic and not (deep == 0 and any(f.endswith(".xml") for f in fs) and len(pic) < 1): return "file", max(pic, key=os.path.getsize)
    for f in fs:
        if not f.endswith(".xml") or "<!DOCTYPE" in (t := slurp(f)) or "<!ENTITY" in t: continue
        e = ET.fromstring(t)
        if e.tag == "vector": return "svg", vector(e, P, f"{deep}{abs(hash(f)) % 9999}")
        if e.tag == "adaptive-icon":
            o = ""
            for k in ("background", "foreground"):
                r = e.find(k); d = drawn(res, r.get(A_ + "drawable") if r is not None else "", P, deep + 1)
                if d and d[0] == "svg": o += d[1]
                elif d and (u := picture(raw(d[1]))): o += f'<image width="108" height="108" href="{u}"/>'
                elif k == "foreground": return None
            return "adaptive", o
        if e.tag == "bitmap": return drawn(res, e.get(A_ + "src"), P, deep + 1)
    return None


def ls_(d):
    try: return sorted(os.listdir(d))
    except OSError: return []


def ownicon(o): # of several, the one that belongs to the biggest part of the project
    p = o["path"].replace("~", HOME, 1); best = []; size = lambda d: sum(f[1] for f in o["files"] if f[2] and f[0].startswith(d))
    for f in [x[0] for x in o["files"]] + [x for x in listing(p, o["git"]) if ICONS.search(x)]:
        if TESTY.search(f) or OLD.search(f) or re.search(r"(^|/)(backups?|docs?|examples?|samples?|vendor|third[-_]party)/", f, re.I) or SECRET.search(f): continue
        if f.endswith("AndroidManifest.xml") and "/main/" in "/" + f: best.append((size(re.sub(r"(app/)?src/main/AndroidManifest\.xml$", "", f)), 2, 0, f))
        elif ICONS.search(f) and "/res/" not in "/" + f and ((m := HOMES.search(f)) or "/" not in f): best.append((size(f[:m.start()] + "/" if m and m.start() else ""), 1 if re.search(r"icon|logo", os.path.basename(f), re.I) else 0, -abs(int((re.search(r"\d+", os.path.basename(f)) or [128])[0]) - 128), f))
    for *_, f in sorted(set(best), reverse=True)[:6]:
        full = os.path.join(p, f)
        try:
            if os.path.islink(full) or not os.path.realpath(full).startswith(os.path.realpath(p) + "/"): continue
            if f.endswith(".xml"):
                t = slurp(full); m = re.search(r'<application\b[^>]*?android:icon="([^"]+)"', t, re.S); res = os.path.join(os.path.dirname(full), "res"); P = dict(re.findall(r'<color name="(\w+)">\s*(#\w+)', "".join(slurp(os.path.join(res, "values", x)) for x in ls_(res + "/values") if x.endswith(".xml"))))
                d = drawn(res, m[1], P) if m else None
                if not d: continue
                if d[0] == "file": u = picture(raw(d[1]))
                else: u = picture(f'<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="{"18 18 72 72" if d[0] == "adaptive" else "0 0 108 108"}"><clipPath id="round"><rect x="{18 if d[0] == "adaptive" else 0}" y="{18 if d[0] == "adaptive" else 0}" width="{72 if d[0] == "adaptive" else 108}" height="{72 if d[0] == "adaptive" else 108}" rx="{16 if d[0] == "adaptive" else 24}"/></clipPath><g clip-path="url(#round)">{d[1]}</g></svg>'.encode())
            else: u = picture(raw(full)) if os.path.getsize(full) <= 60_000 else None
            if u: return {"file": f, "pic": u}
        except (OSError, ValueError, TypeError, AttributeError, ET.ParseError): pass
    return None


# ---- logos: the picture a web page that runs here gives the browser for its tab
NOWEB = {21, 22, 25, 53, 139, 445, 548, 1883, 2049, 3306, 5432, 5672, 6379, 8883, 9092, 10200, 10300, 11211, 27015, 27017}
def fetch(ip, port, path, most, hops=3):
    c = http.client.HTTPConnection(ip, port, timeout=2.5)
    try:
        c.request("GET", path, headers={"User-Agent": "atlas", "Accept": "*/*"}); r = c.getresponse(); w = r.getheader("Location")
        if r.status in (301, 302, 303, 307, 308) and w and hops:
            u = urllib.parse.urlsplit(urllib.parse.urljoin(f"http://{ip}:{port}{path}", w)); return fetch(ip, port, (u.path or "/") + ("?" + u.query if u.query else ""), most, hops - 1) if u.scheme == "http" and u.hostname in (ip, "localhost") and (u.port or 80) == port else (b"", path)
        return (r.read(most + 1)[:most + 1] if r.status == 200 else b""), path
    except (OSError, http.client.HTTPException, ValueError): return b"", path
    finally: c.close()


def picture(b): # what it really is, by its first bytes. A drawing that could load or run something is refused
    k = "png" if b[:8] == b"\x89PNG\r\n\x1a\n" else "jpeg" if b[:3] == b"\xff\xd8\xff" else "webp" if b[:4] == b"RIFF" and b[8:12] == b"WEBP" else "x-icon" if b[:4] == b"\0\0\1\0" else "svg+xml" if b"<svg" in b[:1500] and not re.search(rb"<script|<foreignObject|\son\w+\s*=|<!ENTITY|href\s*=\s*[\"']\s*(?!#|data:image)", b, re.I) else None
    return f"data:image/{k};base64,{base64.b64encode(b).decode()}" if k and 60 < len(b) <= 60_000 else None


def logo(ip, port):
    page, at = fetch(ip, port, "/", 300_000); best = []
    for t in re.findall(r"<link\b[^>]*>", page.decode("utf8", "replace"), re.I):
        a = {k.lower(): v for k, _, v in re.findall(r"""([\w-]+)\s*=\s*(["']?)([^"'>\s]+(?:\s[^"'>]*)?)\2""", t)}; rel, h = a.get("rel", "").lower(), a.get("href", "")
        if "icon" not in rel or "mask" in rel or not h: continue
        u = urllib.parse.urlsplit(urllib.parse.urljoin(f"http://{ip}:{port}{at}", h)); n = int((re.search(r"\d+", a.get("sizes", "")) or [180 if "apple" in rel else 32])[0])
        if u.hostname == ip and (u.port or 80) == port: best.append((0 if ".svg" in u.path else 1, abs(n - 128), u.path + ("?" + u.query if u.query else "")))
    for p in [x[2] for x in sorted(best)][:4] + ["/favicon.ico"]:
        if d := picture(fetch(ip, port, p, 60_000)[0]): return d


def logos(got, box): # only programs someone else made: they are the ones with a logo
    at, want = {}, set()
    for l in run("ss", "-tlnH").split("\n"):
        w = l.split()
        if len(w) > 3 and (m := re.match(r"(.*):(\d+)$", w[3])) and ":" not in m[1].strip("[]"): h = m[1].split("%")[0]; at[int(m[2])] = "127.0.0.1" if h in ("0.0.0.0", "*") else h
        elif len(w) > 3 and (m := re.match(r"(?:\*|\[::\]):(\d+)$", w[3])): at.setdefault(int(m[1]), "127.0.0.1")
    theirs = lambda i: "/" in i and not i.startswith(("sha256:", "localhost/", "$"))
    for o in got:
        for c in o.get("compose", []):
            for v in c["services"].values():
                if theirs(v["image"]): want |= {p for p, _ in v["ports"]}
                if "home-assistant/" in v["image"] or "homeassistant" in v["image"]: want.add(8123)
                if "plex" in v["image"]: want.add(32400)
    for r in box or []:
        if theirs(r[1]): want |= {int(p) for p in re.findall(r":(\d+)->\d+/tcp", r[3])}
    want = sorted(p for p in want if p in at and p not in NOWEB)
    with concurrent.futures.ThreadPoolExecutor(12) as ex: return {str(p): d for p, d in zip(want, ex.map(lambda p: logo(at[p], p), want)) if d}


def main():
    m = machine(); U = units(); got = [project(p, g) for p, g in find().items()]; used = " ".join(x for u in U for x in u["paths"]) + " "; kin = collections.defaultdict(list)
    for o in got: kin[o.get("born") or o["path"]].append(o)
    for l in kin.values(): # one story, several folders: read the main one only
        l.sort(key=lambda o: (o["path"] + "/" not in used, o.get("tree", False), bool(OLD.search(o["path"])), o["path"].count("/"), len(o["path"])))
        fresh = [o for o in l if "shut" not in o and not OLD.search(o["path"])]; want = l[0] if l[0]["path"] + "/" in used or "shut" in l[0] or not fresh else max(fresh, key=lambda o: (o.get("when") or 0, o is l[0])) # what runs here, else the copy with the newest saved work
        if want is not l[0]: want["as"] = l[0]["path"] # it keeps the name of the main folder
        if len(l) > 1: want["others"] = [o["path"] for o in l if o is not want]
        for o in l:
            if o is want:
                if "shut" not in o: came(); read(o); o["icon"] = ownicon(o); o["from"] = sorted({*came(), *o.get("from", [])})
            else: o["copyof"] = want["path"]
    known = {n.lower() for o in got for c in o.get("compose", []) for k, v in c["services"].items() for n in (k, v.get("called", k))}
    for o in got: # a setting's value leaves this machine only when it is exactly the name of a container
        for c in o.get("compose", []):
            for v in c["services"].values(): v["names"] = sorted({x for x in v.get("names", []) if x in known})
    box = docker(); home = house(got); lists = came() + [o["path"] for o in got if home and any(re.search("home-?assistant", v["image"]) for c in o.get("compose", []) for v in c["services"].values())]; print(json.dumps({"machine": m, "home": sorted({HOME, REAL}), "has_docker": any(os.path.exists(x) for x in ("/var/run/docker.sock", "/run/podman/podman.sock", HOME + "/.local/share/containers/storage")), "projects": got, "units": U, "ports": ports(), "docker": box, "house": home, "housefrom": lists, "logos": logos(got, box), "closed": sorted(CLOSED)}))


if __name__ == "__main__": main()
