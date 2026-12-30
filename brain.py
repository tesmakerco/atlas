"""Turns what the machines reported into one map: things, the lines between them with their proof, and the questions worth asking.
Every question carries the guess already in use, so an unanswered one never blocks anything."""
import collections, json, os, pathlib, re
from signin import COUNT

HERE = pathlib.Path(__file__).resolve().parent; KNOWN = json.loads((HERE / "known.json").read_text())
ROOTS = {"projects", "code", "src", "dev", "repos", "git", "work", "docker", "stacks", "apps", "services", "containers", "compose", "home", "srv", "github", "workspace"}
SHELLS = {"claude", "adb", "code", "node", "bash", "zsh", "fish", "ssh", "cursor", "codex", "grok", "opencode", "nvim"}  # a tool someone has open in a folder, not a service of that folder
USED = re.compile(r"\.(py|m?js|tsx?|jsx|rs|go|kt|java|swift|cs?|h|cpp|rb|php|lua|qml|sh|fish|html|vue|svelte|dart|ex|service|timer|socket|conf|ini|cfg|gd|nix)$|compose\.ya?ml$|(^|/)[^/.]+$|(config|settings|serve|options)[^/]*\.(json|toml|ya?ml)$", re.I)  # a file that acts on what it names. Other data files often only list things
HOUSE = {"light": ("light", "bulb"), "switch": ("plug or switch", "plug"), "climate": ("thermostat", "sliders"), "lock": ("lock", "lock"), "cover": ("blind or door", "door"), "vacuum": ("vacuum", "broom"), "camera": ("camera", "camera"), "fan": ("fan", "snow"), "router": ("router", "wifi")}
LOCAL = {"localhost", "127.0.0.1", "0.0.0.0", "::1", "host.docker.internal"}
slug = lambda t: re.sub(r"[^a-z0-9]+", "-", t.lower()).strip("-") or "x"
base = lambda p: p.rstrip("/").rsplit("/", 1)[-1]
plain = lambda n: (n[0].upper() + n[1:]).replace("-", " ").replace("_", " ") if n.islower() else n
many = lambda n, w: f"{n:,} {w}{'' if n == 1 else 's'}"


class Map:
    def __init__(self, scans, around, answers, signed=None): # scans: {machine: probe}, around: other machines and devices
        self.S, self.around, self.A, self.N, self.L, self.Q = scans, around, answers, {}, {}, []; self.where = {}; self.unknown = collections.Counter()
        self.add("home", "Everything", "place", None); self.machines(); self.devices(); self.projects(); self.running(); self.lines(); self.told(signed or {}); self.house(); self.hosts(signed or {}); self.tidy(); self.words(); self.topics()

    # ---- small tools
    def add(self, i, name, kind, inside, **k):
        i = slug(i); j = i; c = 2
        while j in self.N: j = f"{i}-{c}"; c += 1
        self.N[j] = {"id": j, "name": name, "kind": kind, "in": inside, **{a: b for a, b in k.items() if b not in (None, "", [], {})}}; return j

    def ask(self, i, text, options, guess, weight, why="", kind="pick"): # returns the answer, or the guess
        said = self.A.get(i); ok = said is not None and (kind == "text" or said in [o[0] for o in options])
        if not any(q["id"] == i for q in self.Q): self.Q.append({"id": i, "ask": text, "why": why, "kind": kind, "options": options, "guess": guess, "answer": said if ok else None, "weight": weight}); return said if ok else guess

    def link(self, a, b, why, proof=(), sure=True):
        if self.A.get("unlink:" + str(a) + ">" + str(b)): return
        if a == b or not a or not b or a in self.ups(b) or b in self.ups(a): return
        l = self.L.setdefault((a, b), {"a": a, "b": b, "why": why, "proof": [], "sure": sure}); l["proof"] += [p for p in proof if p not in l["proof"]]; l["sure"] |= sure

    def ups(self, i):
        out = []
        while i := self.N[i]["in"]: out.append(i)
        return out

    # ---- machines and devices
    def machines(self):
        for m, s in self.S.items():
            x = s["machine"]; self.where[m] = self.add(m, x["name"].split("-")[0] if len(x["name"]) > 14 else x["name"], "machine", "home", shape="laptop" if x["portable"] else "server", what=f"{'A laptop or tablet' if x['portable'] else 'A computer that stays in one place'}, running {x['os']}.")
        for d in self.around.get("machines", []): d.get("canlook") and self.ask("machine:" + d["name"], f"May I look at {d['name']} too?", [["yes", "Yes, look"], ["no", "No"]], "no", 100, "It is on your private network. I would sign in with the key you already use and only read.")

    def devices(self):
        mine = {i for s in self.S.values() for i in s["machine"]["ips"]}; self.around["devices"] = [d for d in self.around.get("devices", []) if not mine & set(d.get("ips") or [])]
        up, kinds = None, collections.defaultdict(list); self.tvs, self.phones = [], []
        for d in self.around.get("devices", []):
            if self.A.get("device-shown:" + slug(d["name"])) == "no": continue
            if d["kind"] == "tv": self.tvs.append(self.add(d["name"], d["name"], "device", "home", shape="tv", what=d["what"], ips=d.get("ips")))
            elif d["kind"] == "phone": self.phones.append(self.add(d["name"], d["name"], "device", "home", shape="phone", what=d["what"], ips=d.get("ips")))
            elif d["kind"] == "server": self.add(d["name"], d["name"], "machine", "home", shape="server", what=d["what"], ips=d.get("ips"), ports=d.get("ports"))
            else: kinds[d["kind"]].append(d)
        if kinds:
            up = self.add("around the house", "Around the house", "place", "home", shape="house", what="Devices that announce themselves on your home network.")
            for k, l in sorted(kinds.items()):
                if k == "smart" and any(s.get("house") for s in self.S.values()): continue # Home Assistant knows them by name
                if k == "smart": self.add("smart devices", "Lights, plugs and sensors", "device", up, icon="bulb", what=f"{many(len(l), 'device')} announcing on the network. Their names are kept out.")
                else:
                    box = self.add(k + " devices", {"device": "Other devices"}.get(k, plain(k) + "s"), "group", up, what=many(len(l), "device") + " of this kind.") if len(l) > 6 else up
                    for d in l: self.add(d["name"], d["name"], "device", box, what=d["what"], ips=d.get("ips"), icon={"speaker": "sound"}.get(k))

    # ---- projects
    def projects(self):
        copies = collections.defaultdict(list); shut = []
        for m, s in self.S.items():
            lived = " ".join(x for u in s["units"] for x in u["paths"]) + " " + " ".join(p[1] + "/ " for p in s["ports"].values() if p and p[0] not in SHELLS)
            for o in s["projects"]:
                o["m"] = m; o["name"] = "Home folder" if o["path"] == "~" else base(o.get("as") or o["path"])
                if o.get("shut"): shut.append(o); continue
                if o.get("copyof"): continue
                o["lives"] = o["path"] + "/" in lived.replace(" ", "/ ") or s["has_docker"] and any(q in self.open(m) for c in o["compose"] for v in c["services"].values() for q, _ in v["ports"])
                key = next((k for k, l in copies.items() if any(self.same(o, q) for q in l)), (m, o["path"])); copies[key].append(o)
        for o in shut:
            if o.get("old"): continue
            why = o["shut"]; v = self.ask("closed:" + o["path"], f"May I look inside {o['name']}?", [["closed", "Keep it closed"], ["open", "Open it"], ["hide", "Leave it off the map"]], "closed", 70, f"I kept it closed because {why}." if "you" not in why else "You closed it.")
            if v != "hide" and not (why.startswith("it holds") and o["path"].count("/") > 2): self.add(o["name"], o["name"], "closed", self.where[o["m"]], shape="folder", icon="lock", what=f"Closed: {why}. Nothing inside was read.", path=o["path"], machine=o["m"])
        self.P, bare = [], []
        for l in copies.values():
            l.sort(key=lambda o: (not o["lives"], -int((o.get("last") or "0").replace("-", "")), not o["git"])); src = max(l, key=lambda o: (o.get("when") or 0, o.get("last") or "", o["lives"], o["lines"])); o = l[0]; names = [x["m"] for x in l]
            if src["lines"] < 30 and not o["git"] and not any(c["services"] for x in l for c in x["compose"]): bare.append(o); continue
            if src.get("mine") == 0 and src.get("remote") and self.ask("theirs:" + slug(o["name"]), f"{o['name']} looks like someone else's project. Show it?", [["no", "Leave it out"], ["yes", "Show it"]], "no", 30, "None of its recent changes were saved under your name.") == "no": continue
            if len(set(names)) > 1 and not src.get("android"):
                pick = self.ask("home:" + slug(o["name"]), f"{o['name']} is on {' and '.join(dict.fromkeys(names))}. Where does it really live?", [[m, m] for m in dict.fromkeys(names)], o["m"], 40 if any(x["lives"] for x in l) and not all(x["lives"] for x in l) else 65, "Something from it is running there." if o["lives"] else "That copy was changed most recently."); o = next(x for x in l if x["m"] == pick)
            self.P.append((o, src, l))
        if bare:
            v = self.ask("bare", f"{many(len(bare), 'folder')} hold no code, only notes, pictures or data. Show them?", [["no", "Leave them out"], ["yes", "Show them"]], "no", 35, ", ".join(sorted({o["name"] for o in bare})[:12]))
            if v == "yes": self.P += [(o, o, [o]) for o in bare]
        folder = collections.Counter((o["m"], os.path.dirname(o["path"])) for o, _, _ in self.P if not o.get("android") and not (o["compose"] and not o["lines"])); groups = {}
        for o, src, l in sorted(self.P, key=lambda t: t[0]["path"]):
            up = self.where[o["m"]]; d = (o["m"], os.path.dirname(o["path"])); kind = "project"
            if src.get("android"): up = self.placed(o, src) or up; kind = "app"
            elif folder[d] > 1 and base(d[1]).lower() not in ROOTS and d[1] != "~" and not base(d[1]).startswith("_"): up = groups.get(d) or groups.setdefault(d, self.add(base(d[1]) + " folder", plain(base(d[1])), "group", up, what=f"Projects kept together in {d[1]}.", path=d[1]))
            i = self.add(o["name"], o["name"], kind, up, path=o["path"], machine=o["m"], what=src.get("what"), lines=src["lines"], last=src.get("last"), touched=max(filter(None, (x.get("touched") for x in l)), default=None), lang=[x[0] for x in src["lang"][:3]], also=[f"{x['m']}:{x['path']}" for x in l if x is not o] + [f"{x['m']}:{q}" for x in l for q in x.get("others", [])], branch=src.get("branch"), code=[src["m"], src["path"]] if src is not o else None, hidden=src.get("hidden"), remote=src.get("remote"), wrote=src.get("whatfrom"))
            o["id"] = src["id"] = i; [x.__setitem__("id", i) for x in l]
            code = [f for f in src["files"] if f[2] and f[1]]
            if src.get("icon"): self.N[i]["art"] = src["icon"]
            if code: self.N[i]["files"] = code; self.N[i]["ties"] = src["ties"]

    def same(self, a, b):
        if a.get("born") and b.get("born"): return a["born"] == b["born"]
        if a["m"] == b["m"] or a["name"].lower() != b["name"].lower(): return False
        x, y = {f[0] for f in a["files"]}, {f[0] for f in b["files"]}; return len(x & y) >= .5 * max(1, min(len(x), len(y)))

    def placed(self, o, src): # an app for a TV or a phone sits on that device
        l = self.tvs if src["android"] == "tv" else self.phones; opts = [[i, self.N[i]["name"]] for i in self.tvs + self.phones] + [["none", "Not on a device"]]
        if len(opts) == 1: return None
        named = src["android"] == "phone" and re.search(r"\b(Pixel (?:\d+\w?|Tablet|Fold)|iPhone \d+|iPad|Galaxy [A-Z]\w+)\b", src.get("what") or "")
        if named: # its own words name the phone, which beats a guess
            i = next((x[0] for x in opts if x[1].lower() == named[1].lower()), None)
            if not i: i = self.add(named[1], named[1], "device", "home", shape="phone", what=f"Named in the notes of {o['name']}. I did not see it on the network."); self.phones.append(i); opts.insert(0, [i, named[1]])
            l = [i]
        v = self.ask("device:" + slug(o["name"]), f"{o['name']} is an app for {'a TV' if src['android'] == 'tv' else 'a phone or tablet'}. Which one is it on?", opts, l[0] if l else "none", 45 if src["android"] == "tv" and len(l) == 1 else 60, "Its own files say what kind of screen it is for."); return None if v == "none" else v

    # ---- what runs
    def open(self, m): return {int(p) for p in self.S[m]["ports"]}

    def logo(self, m, ports): return next((f"{m}:{p}" for p in ports if str(p) in self.S[m].get("logos", {})), None)

    def running(self):
        self.port, self.byname = {}, {}
        for m, s in self.S.items():
            seen = collections.defaultdict(list); up = self.open(m); box = {r[0]: r for r in s["docker"] or []}; sure = s["docker"] is not None # it told us everything it has
            for o in s["projects"]:
                for c in o.get("compose", []):
                    for k, v in c["services"].items(): seen[(v.get("called") or k).lower()].append((o, c, k, v))
            if not s["has_docker"]: continue # the recipes are here, but nothing here can run them
            twice = collections.defaultdict(set)
            full = {k: b for b in box for l in seen.values() for _, c, k, _ in l if b.lower() in (f"{base(os.path.dirname(c['file'])).lower()}-{k.lower()}-1", f"{base(os.path.dirname(c['file'])).lower()}_{k.lower()}_1")} # the name compose gives when the recipe gives none
            for name, l in seen.items():
                for o, c, k, v in l: twice[name].add(o["path"])
            rival = collections.Counter(tuple(sorted(v)) for v in twice.values() if len(v) > 1); live = lambda o: (o["git"], o["path"].count("/"))
            tops, sets = {}, collections.defaultdict(list)
            for t, n in rival.items(): a, b = sorted((next(o for o in s["projects"] if o["path"] == p) for p in t), key=live)[:2]; sets[b["path"]].append((t, n, a, b))
            for l in sets.values():
                n = sum(x[1] for x in l); b = l[0][3]; al = [x[2]["path"] for x in l]; an = al[0] if len(al) == 1 else os.path.dirname(al[0])
                v = self.ask(f"stack:{slug(m)}:{slug(b['path'])}", f"The Docker setup for {many(n, 'service')} is in both {an} and {b['path']}. Which one is used?", [[an, an], [b["path"], b["path"]]], an, 55, "The other is then treated as a saved copy.")
                for t, _, a, _ in l: tops[t] = b["path"] if v == b["path"] and v != an else a["path"]
            for name, l in seen.items():
                if sure and name not in box and not any(b.lower().endswith((f"-{k.lower()}-1", f"_{k.lower()}_1")) for b in box for _, _, k, _ in l): continue
                l.sort(key=lambda t: (t[0]["path"] != tops.get(tuple(sorted(twice[name]))), live(t[0]))); o, c, k, v = l[0]; prt = [p for p, _ in v["ports"]] or [p for x in (name, k.lower(), base(v["image"].split(":")[0]).lower()) if (p := KNOWN["ports"].get(x)) and p in up][:1]; row = box.get(name) or box.get(full.get(k)); on = ("running" if row[2] == "running" else "stopped") if row else "running" if not sure and set(prt) & up else "stopped" if prt else ""
                if on == "stopped" and not sure and not o.get("id"): continue
                img = base(v["image"].split("@")[0].split(":")[0]).lower(); w = next((KNOWN["service"][x] for x in (name, k.lower(), img, *re.split(r"[-_]", name), *(re.split(r"[-_]", img) if "/" not in v["image"] or not v["build"] else [])) if x in KNOWN["service"]), None)
                home = o.get("id"); home = self.stack(m, o) if not home or o["lines"] < 30 and len(o["compose"][0]["services"]) > 1 or home and self.N[home].get("lines") == 0 else home
                if home in self.N and not self.N[home].get("lines") and self.N[home]["kind"] == "project" and sum(len(x["services"]) for x in o["compose"]) == 1: self.N[home].update(kind="service", name=name if name != k else self.N[home]["name"]); i = home
                else: i = self.add(name, name, "service", home)
                byname_ = any(x in KNOWN["service"] for x in (name, k.lower(), *re.split(r"[-_]", name)))
                what_ = w and (byname_ or not v.get("says")) and w[0] + "." or v.get("says") or c.get("about") and (c["about"] if len(c["services"]) == 1 else f"The {k} part of this: {c['about']}") or f"The {k} part of {self.N[home]['name'] if home in self.N else o['name']}. Nothing says more about it."
                self.N[i].update({a: b for a, b in dict(what=what_, icon=w and w[1], image=v["image"], ports=prt, up=on, file=c["file"], machine=m, logo=self.logo(m, prt), homeonly=bool(v["ports"]) and all(x for _, x in v["ports"])).items() if b not in (None, "", [], False)}); v["id"] = i; v["m"] = m; v["o"] = o; v["at"] = os.path.dirname(c["file"])
                for q in prt: self.port[(m, q)] = i
                for q in {k.lower(), name}: self.byname.setdefault((m, q), i)
                for q in v.get("ips", []): self.byname.setdefault((m, q), i)
                self.box = getattr(self, "box", []) + [v]
            for name, r in box.items(): # running, but no recipe for it was found
                if name.lower() in seen or name in full.values(): continue
                img = base(r[1].split("@")[0].split(":")[0]).lower(); w = next((KNOWN["service"][x] for x in (name.lower(), img, *re.split(r"[-_]", name.lower())) if x in KNOWN["service"]), None); prt = sorted({int(p) for p in re.findall(r":(\d+)->", r[3])}); i = self.add(name, name, "service", self.where[m], what=(w[0] + "." if w else "A container with no compose file that I could find."), icon=w and w[1], image=r[1], ports=prt, logo=self.logo(m, prt), up="running" if r[2] == "running" else "stopped", machine=m); self.byname.setdefault((m, name.lower()), i)
                for q in prt: self.port[(m, q)] = i
            self.units(m, s)
            for x, q in KNOWN["ports"].items(): # a well-known program answering on its usual door, though nothing here says who started it
                if q in up and (m, q) not in self.port and not s["ports"].get(str(q)): w = KNOWN["service"].get(x); self.port[(m, q)] = self.add(x, x, "service", self.where[m], what=w and w[0] + ".", icon=w and w[1], ports=[q], up="running", machine=m, guess=True)
            for q, p in s["ports"].items():
                if p and p[1] and p[0] not in SHELLS and (m, int(q)) not in self.port:
                    o = max((o for o in s["projects"] if o.get("id") and (p[1] + "/").startswith(o["path"] + "/")), key=lambda o: len(o["path"]), default=None)
                    if o: self.port[(m, int(q))] = o["id"]; self.N[o["id"]].setdefault("ports", []).append(int(q)); self.N[o["id"]]["up"] = "running"
        for m, s in self.S.items():
            if not s["has_docker"]: self.units(m, s)

    def stack(self, m, o):
        k = "stack:" + m + o["path"]
        if o.get("id") and o["id"] in self.N: return o["id"]
        if k not in self.where: self.where[k] = self.add(o["name"], plain(o["name"]), "group", self.where[m], path=o["path"], what=f"Services started together from {o['path']}.")
        o["id"] = self.where[k]; return o["id"]

    def units(self, m, s):
        U = [u for u in s["units"] if u["name"].endswith(".service")]; timed = {u["name"][:-6] for u in s["units"] if u["name"].endswith(".timer")}; own = {}
        for u in U:
            for o in sorted(s["projects"], key=lambda o: -len(o["path"])):
                if o.get("id") and any((p + "/").startswith(o["path"] + "/") or "/" + o["name"].lower() + "/" in (p + "/").lower() and p.startswith(("/opt", "/srv")) for p in u["paths"]): own[u["name"]] = o; break
        first = collections.Counter(re.split(r"[-_@]", u["name"][:-8])[0].lower() for u in U if u["name"] not in own); groups = {}
        for u in U:
            n = u["name"][:-8].rstrip("@"); t = re.split(r"[-_]", n)[0].lower(); o = own.get(u["name"]); up = self.where[m]
            if o: up = o["id"] if self.N[o["id"]].get("machine") == m and self.N[o["id"]]["kind"] != "app" else up
            elif first[t] > 2:
                pre = os.path.commonprefix([x["name"][:-8] for x in U if x["name"] not in own and re.split(r"[-_@]", x["name"][:-8])[0].lower() == t]).strip("-_@") or t; up = groups.get(t) or groups.setdefault(t, self.add(pre, plain(pre), "group", up, what="Background jobs that belong together by name."))
            on = "running" if u["up"] == "active" else "failed" if u["up"] == "failed" else "on a timer" if n in timed else "runs when needed" if u.get("once") else "stopped"; w = KNOWN["service"].get(n.lower())
            if any(self.N[j]["name"].lower() == n.lower() and self.N[j].get("machine") == m and self.N[j]["kind"] == "service" for j in self.N): continue # the same program, set up twice
            if o and slug(n) == slug(o["name"]) and up == o["id"]: self.N[up].update(up=on, unit=u["name"]); u["id"] = up; continue
            i = u["id"] = self.add(n, n, "service", up, what=u["what"] or (w and w[0]), icon=w and w[1], up=on, unit=u["name"], machine=m); self.byname.setdefault((m, n.lower()), i)
            if o and up != o["id"]: self.link(i, o["id"], "runs code from", [f"{u['name']}"])

    # ---- lines
    def host(self, m, h, port): # what an address means, seen from one machine. "?" when it is nothing I know
        h = h.lower().rstrip("."); q = int(port) if port else None; here = lambda x: self.port.get((x, q)) or (None if q else self.where[x])
        if h in LOCAL: return here(m)
        for x, s in self.S.items():
            n = s["machine"]["name"].lower()
            if h == n or h.split(".")[0] == n or h in s["machine"]["ips"]: return here(x) or self.where[x]
        for i, n in self.N.items():
            if h in n.get("ips", []): return i
        if (m, h) in self.byname: return self.byname[(m, h)]
        if "." in h and not re.fullmatch(r"[\d.]+|.*\.(local|lan|internal|invalid|test|example|home|arpa|ts\.net)|\.+|.*\.\..*", h):
            two = ".".join(h.split(".")[-2:]); hit = next((KNOWN["cloud"][k] for k in (h, ".".join(h.split(".")[-3:]), two) if k in KNOWN["cloud"]), None)
            if hit: return self.cloud(*hit)
            if any(h == x or h.endswith("." + x) for x in KNOWN["noise"]) or not re.fullmatch(r"[a-z0-9.-]+\.[a-z]{2,10}", h) or port not in (None, "", "443"): return None
            return "site:" + two
        return None

    def cloud(self, name, what="A website this code asks for something. I do not know it."):
        up = self.where.get("cloud") or self.where.setdefault("cloud", self.add("cloud", "Cloud", "place", "home", shape="cloud", what="Things outside your home that your projects use."))
        k = "cloud:" + name
        if k not in self.where: self.where[k] = self.add(name, name, "cloud", up, what=what, shape="cloud")
        return self.where[k]

    def lines(self):
        sites = collections.defaultdict(list); paths = {(m, o["path"]): o["id"] for m, s in self.S.items() for o in s["projects"] if o.get("id") and o["id"] in self.N}
        for o, src, l in self.P:
            a = o.get("id")
            if a not in self.N: continue
            for hp, proof in src["hosts"].items():
                h, _, q = hp.rpartition(":"); b = self.host(o["m"], h, q)
                if b is None and h in LOCAL and q: b = next((self.port[(m, int(q))] for m in self.S if (m, int(q)) in self.port), None)
                if b is None: self.unknown[hp] += h in LOCAL or bool(re.fullmatch(r"[\d.]+", h)); continue
                if b.startswith("site:"): sites[b[5:]].append((a, proof)); continue
                real = [x for x in proof if USED.search(x.rsplit(":", 1)[0])]
                if real: self.link(a, b, "talks to", real)
                for v in getattr(self, "box", []): # the part of the project that is given that very file does the talking
                    if v["o"] is not src and v["o"].get("id") != a or v["id"] in (a, b): continue
                    mine = {os.path.relpath(os.path.normpath(os.path.join(v["at"], q)), src["path"]) for q in v["mounts"] if q.startswith("./") or q.startswith("../")}
                    if own := [x for x in real if x.rsplit(":", 1)[0] in mine]: self.link(v["id"], b, "talks to", own)
            for x, proof in src.get("jobs", {}).items():
                proof = [q for q in proof if USED.search(q.rsplit(":", 1)[0])]; b = self.byname.get((o["m"], x.lower())) or self.byname.get((src["m"], x.lower()))
                if proof and b and self.N[b].get("unit"): self.link(a, b, "checks or controls", proof)
            for p, proof in src["paths"].items():
                proof = [x for x in proof if USED.search(x.rsplit(":", 1)[0])]
                if not proof: continue
                hit = max((q for q in paths if q[0] == src["m"] and (p + "/").startswith(q[1] + "/")), key=lambda q: len(q[1]), default=None)
                if hit: self.link(a, paths[hit], "uses files from", proof)
        for s, l in sorted(sites.items(), key=lambda t: -len(t[1])): # unknown websites: one bubble for each only when few
            for a, proof in l: self.link(a, self.cloud("Other websites", "Websites your code names that I have no words for.") if len(sites) > 8 else self.cloud(s), "talks to", [f"{p} ({s})" for p in proof[:2]], sure=False)
        pairs = [(self.byname[(m, a)], self.byname[(m, b)]) for m in self.S for a, l in KNOWN["usual"].items() for b in l if (m, a) in self.byname and (m, b) in self.byname]; pairs = [p for p in pairs if p not in self.L and p[0] in self.N and p[1] in self.N]
        if pairs: # these keep their links in their own private settings, which are never opened
            names = sorted({self.N[i]["name"] for p in pairs for i in p}); v = self.ask("usual", f"Are {', '.join(names[:-1])} and {names[-1]} joined up the usual way?", [["yes", "Yes, the usual way"], ["no", "No, leave those lines off"]], "yes", 42, "They keep this in their own private settings, which I do not open. Until you say so, those lines are drawn as guesses.")
            if v == "yes":
                for a, b in pairs: self.link(a, b, "usually asks", ["you said so" if self.A.get("usual") else "how these programs are normally set up"], sure=bool(self.A.get("usual")))
        shared = collections.defaultdict(list)
        for v in getattr(self, "box", []):
            for hp in v["hosts"]:
                h, _, q = hp.rpartition(":"); b = self.host(v["m"], h, q) if h not in LOCAL or h == "host.docker.internal" or v.get("net") == "host" else None
                if b and not b.startswith("site:"): self.link(v["id"], b, "talks to", [v["o"]["path"] + " compose file"])
            for n in v.get("names", []):
                if b := self.byname.get((v["m"], n)): self.link(v["id"], b, "names in its settings", [v["o"]["path"] + " compose file"], sure=False)
            for n in v["needs"]:
                if b := self.byname.get((v["m"], n.lower())): self.link(v["id"], b, "cannot start without", ["depends_on in its compose file"])
            if (n := v.get("net", "")).startswith(("service:", "container:")) and (b := self.byname.get((v["m"], n.split(":", 1)[1].lower()))): self.link(v["id"], b, "gets its network from", ["network_mode in its compose file"])
            for p in v["mounts"]:
                if re.match(r"/(mnt|media|data|srv|storage|tank|volume\d*|pool)/\w", p): shared[(v["m"], "/".join(p.split("/")[:3]))].append((v["id"], p))
        for (m, p), l in shared.items():
            if len({i for i, _ in l}) > 1:
                d = self.add(base(p), p, "data", self.where[m], icon="disk", shape="disk", what=f"A disk or folder that {len({i for i, _ in l})} services share.", path=p, machine=m)
                for i, q in l: self.link(i, d, "keeps files on", [q])
        for m, s in self.S.items():
            for u in s["units"]:
                for hp in u["hosts"]:
                    h, _, q = hp.rpartition(":"); b = self.host(m, h, q)
                    if b and not b.startswith("site:"): self.link(u.get("id"), b, "talks to", [u["name"]])
                for hp in u.get("bodyhosts", []):
                    h, _, q = hp.rpartition(":"); b = self.host(m, h, q)
                    if b and not b.startswith("site:"): self.link(u.get("id"), b, "talks to", [u["runs"]])
                for x in u.get("jobs", []):
                    if b := self.byname.get((m, x.lower())): self.link(u.get("id"), b, "checks or controls", [u["runs"]])
                for x in u["after"]:
                    b = next((w.get("id") for w in s["units"] if w["name"] == x), None)
                    if b: self.link(u.get("id"), b, "starts after", [u["name"]])

    # ---- the end
    def house(self): # each light, plug and lock, from the list Home Assistant keeps in its own folder
        for m, s in self.S.items():
            if not s.get("house"): continue
            me = next((i for (x, n), i in self.byname.items() if x == m and re.fullmatch(r"home-?assistant", n) and i in self.N), None); proof = ["Home Assistant's own list of devices"]; rooms = {}
            up = next((i for i, n in self.N.items() if i == "around-the-house"), None) or self.add("around the house", "Around the house", "place", "home", shape="house")
            self.N[up]["what"] = "Lights, plugs and other devices in the house. Home Assistant keeps the list."
            size = collections.Counter(d["room"] for d in s["house"])
            for d in s["house"]:
                word, icon = HOUSE.get(d["kind"], (d["kind"].replace("_", " "), "plug")); box = up
                if d["room"] and size[d["room"]] > 1: box = rooms.get(d["room"]) or rooms.setdefault(d["room"], self.add("room " + d["room"], d["room"], "group", up, icon="door", what=f"{many(size[d['room']], 'device')} in this room."))
                i = self.add(d["name"], d["name"], "device", box, icon=icon, topic="house" if d["kind"] != "router" else "net", what=f"{'An' if (d['maker'] or word)[0].lower() in 'aeiou' else 'A'} {(d['maker'] + ' ') if d['maker'] else ''}{word}" + (f" in {d['room']}" if d["room"] else "") + "." + (f" Model: {d['model']}." if d["model"] and d["model"] != d["name"] else ""))
                self.link(me, i, "watches" if d["kind"] == "router" else "controls", proof)

    def topics(self): # what each thing is for, which is its color. The closest words win: its name, then its icon, then what it says about itself, then what it is in
        T = [(re.compile(a, re.I), b) for a, b in KNOWN["topics"]]; hit = lambda t: next((b for a, b in T if a.search(t)), None); done = {}
        def topic(i):
            if i in done: return done[i]
            n = self.N[i]; done[i] = None; name = re.sub(r"[-_.]", " ", n["name"]); said = self.A.get("topic:" + i)
            t = said if said in KNOWN["colors"] else n.get("topic") or ("machine" if n["kind"] in ("machine", "place") or n["kind"] == "device" and n.get("shape") == "phone" else "closed" if n["kind"] == "closed" else "media" if n.get("shape") == "tv" else "cloud" if n["kind"] == "cloud" else "store" if n["kind"] == "data" else "house" if n["kind"] == "device" else None)
            t = t or hit(name) or n["kind"] == "app" and self.N[n["in"]].get("shape") == "tv" and "media" or KNOWN["icons"].get(n.get("icon", "")) or hit(re.sub(r"^[^/]*/", "", n.get("image") or "").split("@")[0]) or hit((n.get("what") or "")[:120])
            if not t: up = n["in"]; t = up and up in self.N and self.N[up]["kind"] in ("project", "app", "group") and topic(up) or "other"
            done[i] = t; return t
        for i in self.N: topic(i)
        for i, n in self.N.items(): # a set with no words of its own takes the color most of it has
            if done[i] == "other" and n["kind"] == "group" and (l := [done[k] for k, x in self.N.items() if x["in"] == i]): done[i] = collections.Counter(l).most_common(1)[0][0]
        for i in self.N: self.N[i]["topic"] = done[i]

    def told(self, signed): # what Home Assistant itself says it is joined to
        h = next(iter(signed.get("homeassistant") or []), {}); d = h.get("data")
        if not d: return
        J, K, proof = set(d["joins"]), KNOWN["joins"], ["Home Assistant's own list"]; ips = set(h.get("ips") or [])
        mine = [(m, i) for (m, n), i in self.byname.items() if re.fullmatch(r"home-?assistant", n) and i in self.N]; here = [i for m, i in mine if ips & set(self.S[m]["machine"]["ips"])]
        me = (here or [i for _, i in mine][:1] or [None])[0] or self.add("home-assistant", "Home Assistant", "service", "home", icon="home")
        parts = [many(d["count"][k], w) if w != "blind or door" else f"{d['count'][k]} blinds or doors" for k, w in COUNT.items() if d["count"].get(k)]; near = sorted({v for k, v in K["near"].items() if k in J})
        self.N[me]["what"] = "Runs the lights and devices in the house." + (f" It holds {', '.join(parts)}." if parts else "") + (f" It also speaks to {', '.join(near)}." if near else "")
        for k, name in K["service"].items():
            got = [i for (_, n), i in self.byname.items() if n == name and i in self.N] if k in J else []
            if len(got) == 1: self.link(me, got[0], "is joined to", proof)
        for k, (name, what) in K["cloud"].items():
            if k in J: self.link(me, self.cloud(name, what), "is joined to", proof)
        for t in self.tvs:
            if self.N[t]["name"] in d["tvs"] and J & set(K["tv"]): self.link(me, t, "controls", proof)

    def hosts(self, signed): # each virtual machine goes inside the server Proxmox says it runs on
        short = lambda t: slug(t.split(".")[0]); moved = set()
        for h in signed.get("proxmox") or []:
            d = h.get("data")
            if not d: continue
            def known(name):
                l = [i for i, n in self.N.items() if n["in"] == "home" and i not in moved and (n["kind"] == "machine" or n["kind"] == "device" and n.get("shape") not in ("tv", "phone")) and short(n["name"]) == short(name)]; return l[0] if len(l) == 1 else None
            at = {}
            for x in d["nodes"]:
                ips = set(h.get("ips") or []); i = known(x["name"]) or len(d["nodes"]) == 1 and next((self.where[m] for m, s in self.S.items() if ips & set(s["machine"]["ips"])), None) or self.add(x["name"], x["name"], "machine", "home", shape="server")
                n = self.N[i]; at[x["name"]] = i; moved.add(i); mine = [g for g in d["guests"] if g["node"] == x["name"]]; n["up"] = "running" if x["up"] else "stopped"
                n["what"] = (n.get("what", "").rstrip(".") + ". " if n.get("what") else "") + f"A Proxmox server with {many(sum(g['kind'] == 'qemu' for g in mine), 'virtual machine')} and {many(sum(g['kind'] == 'lxc' for g in mine), 'container')}."
            for g in d["guests"]:
                up = at.get(g["node"])
                if not up: continue
                i = known(g["name"]) or self.add(g["name"], g["name"], "machine", up, shape="server"); n = self.N[i]; n["in"] = up; n["up"] = "running" if g["up"] else "stopped"; moved.add(i)
                n["what"] = (n.get("what", "").replace("A computer that stays in one place, running", "Runs").rstrip(".") + ". " if n.get("what") else "") + f"{'A virtual machine' if g['kind'] == 'qemu' else 'A Proxmox container'}, number {g['id']}, on {g['node']}."
        if moved: self.L = {k: l for k, l in self.L.items() if k[0] not in self.ups(k[1]) and k[1] not in self.ups(k[0])}

    def tidy(self):
        out = collections.Counter(a for (a, b), l in self.L.items() if l["why"] == "uses files from")
        for (a, b), l in self.L.items(): # something that names nearly every project is looking at them, not made of them
            if out[a] > 7: l["quiet"] = True; l["why"] = "looks at" if l["why"] == "uses files from" else l["why"]
        for i, n in list(self.N.items()): # a project with one service of the same name is one thing
            kids = [k for k, x in self.N.items() if x["in"] == i and x["kind"] == "service"]
            if n["kind"] == "project" and len(kids) == 1 and slug(self.N[kids[0]]["name"]) == slug(n["name"]):
                k = self.N.pop(kids[0]); n.update({a: k[a] for a in ("ports", "up", "image", "file", "unit", "logo", "icon") if a in k}); old = self.L; self.L = {}
                for (a, b), l in old.items(): self.link(*(i if x == kids[0] else x for x in (a, b)), l["why"], l["proof"], l["sure"])
                for l in old.values():
                    if l.get("quiet") and (l["a"], l["b"]) in self.L: self.L[(l["a"], l["b"])]["quiet"] = True
        for i in [i for i, n in self.N.items() if n["kind"] == "group"]: # a group of one is that one
            kids = [k for k, n in self.N.items() if n["in"] == i]
            if len(kids) < 2 and not any(i in p for p in self.L):
                for k in kids: self.N[k]["in"] = self.N[i]["in"]
                del self.N[i]
        self.crowd()
        for i, n in self.N.items():
            if v := self.A.get("name:" + i): n["label"] = v # the real name stays
            if n["kind"] == "service" and (w := next((KNOWN["wide"][x] for x in (slug(n["name"]), base((n.get("image") or "").split("@")[0].split(":")[0]).lower()) if x in KNOWN["wide"]), None)): n["wide"] = w
            if v := self.A.get("icon:" + i): n["icon"] = v; n.pop("logo", None); n["picked"] = True
            if n["kind"] == "project" and not n.get("what"): # nothing says what it is, so what it runs says it
                l = [x for x in self.N.values() if x["in"] == i and x["kind"] == "service"]
                if l: n["what"] = f"{many(len(l), 'Docker service')} set up together: {', '.join(x['name'] for x in l[:8])}{' and more' if len(l) > 8 else ''}."
            if v := self.A.get("in:" + i):
                if v in self.N and i not in [v, *self.ups(v)]: n["in"] = v
        for i in [i for i in self.N if self.A.get("show:" + i) == "no"]: self.drop(i)
        for a in self.A.get("links", []): # lines a person or an agent added, or took away
            if a.get("no"): self.L.pop((a["a"], a["b"]), None)
            elif a["a"] in self.N and a["b"] in self.N: self.link(a["a"], a["b"], a.get("why", "uses"), ["you said so"])

    def crowd(self): # with a lot of machines, the first screen shows sets of them
        top = [i for i, n in self.N.items() if n["in"] == "home"]; busy = len(top) > 14
        def box(i, name, l, inside="home", word="machine", **k):
            b = self.add(i, name, "group", inside, what=f"{many(len(l), word)}: {', '.join(sorted(self.N[x]['name'] for x in l)[:6])}{' and more' if len(l) > 6 else ''}.", **k)
            for x in l: self.N[x]["in"] = b
            return b
        for shape, name in (("tv", "TVs"), ("phone", "Phones and tablets")):
            l = [i for i in top if self.N[i]["kind"] == "device" and self.N[i].get("shape") == shape]
            if len(l) > (1 if busy else 4): box("all " + name, name, l, word={"tv": "TV"}.get(shape, "device"), shape=shape, icon=shape)
        M = [i for i in top if self.N[i]["kind"] == "machine"]
        if len(M) < 9: return
        at = {i: m for m, i in self.where.items() if m in self.S}
        def net(i):
            ips = self.S[at[i]]["machine"]["ips"] if i in at else self.N[i].get("ips", []); ips = sorted((x for x in ips if re.match(r"192\.168\.|10\.|172\.(1[6-9]|2\d|3[01])\.", x)), key=lambda x: not x.startswith("192.168."))
            return ips[0].rsplit(".", 1)[0] + ".x" if ips else ""
        def stem(i): return re.split(r"[-_.\d]", self.N[i]["name"].lower())[0]
        def sets(l, f, least):
            g = collections.defaultdict(list)
            for i in l: g[f(i)].append(i)
            return {k: v for k, v in g.items() if k and len(v) >= least}
        N, W = sets(M, net, 1), sets(M, stem, 2); fits = lambda g, share: 2 <= len(g) <= 14 and sum(map(len, g.values())) >= share * len(M)
        guess = "network" if fits(N, .7) and max(map(len, N.values())) <= .8 * len(M) else "name" if fits(W, .5) else "none"
        how = self.ask("group", f"How should I group your {len(M)} machines?", [["network", "By network"], ["name", "By the first part of their names"], ["none", "Do not group them"]], guess, 95, "So the first screen stays readable.")
        if how == "none": return
        for k, l in sorted((N if how == "network" else W).items()):
            b = box(("network " if how == "network" else "machines ") + k, "Network " + k if how == "network" else plain(k), l, shape="folder")
            if how == "network" and len(l) > 16:
                for s, v in sorted(sets(l, stem, 3).items()): len(v) < len(l) and box(f"network {k} {s}", plain(s), v, b, shape="folder")
        l = [i for i in M if self.N[i]["in"] == "home"]
        if len(l) > 4: box("other machines", "Other machines", l, shape="folder")

    def drop(self, i):
        for k in [k for k, n in self.N.items() if n["in"] == i]: self.drop(k)
        self.N.pop(i, None); self.L = {k: l for k, l in self.L.items() if i not in k}

    def words(self):
        for i, n in self.N.items():
            if n["kind"] in ("project", "app", "service", "device", "group", "data", "cloud") and (v := self.A.get("what:" + i)): n["what"] = v; n["wrote"] = "you or your agent"
            if n["kind"] in ("project", "app", "service") and (not n.get("what") or n.get("wrote") == "you or your agent"): self.ask("what:" + i, f"What is {n['name']} for?", [], "", 50 if n["kind"] != "service" else 20, "Its own files do not say.", "text")
        self.Q.sort(key=lambda q: (q["answer"] is not None, -q["weight"], q["id"]))

    def data(self): return {"nodes": self.N, "links": list(self.L.values()), "questions": self.Q, "unknown": [k for k, v in self.unknown.items() if v]}
