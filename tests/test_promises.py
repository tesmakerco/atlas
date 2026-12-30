"""The promises in the README, checked. No internet, nothing installed: python3 -m unittest discover tests"""
import http.client, http.server, json, os, pathlib, shutil, socket, ssl, subprocess, sys, tempfile, threading, time, unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent.parent; sys.path.insert(0, str(HERE)); sys.dont_write_bytecode = True
TMP = tempfile.TemporaryDirectory(); os.environ.update(ATLAS_DATA=TMP.name + "/data", HOME=TMP.name) # never the real home folder
import access, atlas, logos, peek, signin

COMPOSE = "services:\n  {0}:\n    image: example/{0}\n    ports:\n      - \"{1}:80\"\n"


def write(p, t): p.parent.mkdir(parents=True, exist_ok=True); p.write_text(t)


def probe(home, **arg): # the look itself, in a made-up home folder
    r = subprocess.run([sys.executable, "-I", str(HERE / "probe.py"), json.dumps(arg)], capture_output=True, text=True, timeout=60, env={**os.environ, "HOME": str(home)}); assert r.returncode == 0, r.stderr; return json.loads(r.stdout)


class Closed(unittest.TestCase): # what is in a closed or private folder is not opened
    def setUp(self):
        self.t = tempfile.TemporaryDirectory(); self.home = h = pathlib.Path(self.t.name)
        write(h / "work/finance/compose.yaml", COMPOSE.format("secretledger", 9301)); write(h / "work/shutbyme/compose.yaml", COMPOSE.format("shutservice", 9302))
        write(h / "work/shop/compose.yaml", COMPOSE.format("shopfront", 9303)); write(h / "work/shop/app.py", "print('http://openhost:9400')\n" * 40)
        write(h / "work/shop/parts/medical/compose.yaml", COMPOSE.format("nestedprivate", 9304)); write(h / "work/shop/parts/medical/a.py", "x = 'http://privatehost:9401'\n")
        write(h / "work/shop/mine/compose.yaml", COMPOSE.format("nestedclosed", 9305)); write(h / "work/shop/mine/b.py", "x = 'http://closedhost:9402'\n")
        subprocess.run(["git", "init", "-q", str(h / "work/shop")], check=True); subprocess.run(["git", "-C", str(h / "work/shop"), "add", "-A"], check=True)
    def tearDown(self): self.t.cleanup()

    def test_not_in_the_result(self):
        d = probe(self.home, closed=["~/work/shutbyme", "~/work/shop/mine"]); t = json.dumps(d); shop = next(o for o in d["projects"] if o["path"].endswith("/shop"))
        self.assertIn("shopfront", t); self.assertIn("openhost", t); self.assertEqual(shop["hidden"], 4)
        for w in ("secretledger", "shutservice", "nestedprivate", "privatehost", "nestedclosed", "closedhost"): self.assertNotIn(w, t)

    def test_not_even_opened(self): # every file that is opened, seen from inside Python
        spy = "import sys,json\nS=[]\nsys.addaudithook(lambda e,a: S.append(str(a[0])) if e=='open' else None)\nsys.argv=['probe.py',%r]\nexec(compile(open(%r).read(),'probe.py','exec'))\nsys.stderr.write('\\n'.join(S))\n" % (json.dumps({"closed": ["~/work/shutbyme", "~/work/shop/mine"]}), str(HERE / "probe.py"))
        r = subprocess.run([sys.executable, "-I", "-c", spy], capture_output=True, text=True, timeout=60, env={**os.environ, "HOME": str(self.home)}); self.assertEqual(r.returncode, 0, r.stderr[-500:])
        self.assertIn("/work/shop/compose.yaml", r.stderr)
        for w in ("/finance/", "/shutbyme/", "/medical/", "/mine/"): self.assertNotIn(w, r.stderr)

    def test_a_job_script_in_a_closed_folder(self):
        write(self.home / "work/finance/run.sh", "#!/bin/sh\ncurl http://ledgerhost:9500\n"); write(self.home / "work/shop/run.sh", "#!/bin/sh\ncurl http://shophost:9501\n")
        for n, p in (("a", "finance"), ("b", "shop")): write(self.home / f".config/systemd/user/{n}.service", f"[Service]\nExecStart={self.home}/work/{p}/run.sh\n")
        t = json.dumps(probe(self.home)); self.assertIn("shophost", t); self.assertNotIn("ledgerhost", t)

    def test_however_it_is_typed(self):
        for c in ("~/work/shop/", str(self.home / "work/shop"), str(self.home / "work/shop") + "/", "~/work/x/../shop", "SHOP", "~/Work/Shop"): self.assertNotIn("shopfront", json.dumps(probe(self.home, closed=[c])), c)
        self.assertIn("secretledger", json.dumps(probe(self.home, opened=["~/work/finance/"])))

    def test_private_file_names_say_nothing(self): # not even as the sentence on what a project is
        for f, x in (("medical-notes.md", "# Quietnote about something long enough\n"), ("tax.py", '"""Quietscript that does a thing long enough to keep."""\n')): write(self.home / "work/plain" / f, x)
        write(self.home / "work/plain/compose.yaml", COMPOSE.format("plainone", 9308)); t = json.dumps(probe(self.home)); self.assertIn("plainone", t); self.assertNotIn("Quiet", t)

    def test_an_old_copy(self): # it is on the map by name only
        write(self.home / "work/shop-old/compose.yaml", COMPOSE.format("oldcopy", 9306)); self.assertNotIn("oldcopy", json.dumps(probe(self.home)))

    def lamp(self, d, name): # what Home Assistant keeps, made up
        for n, x in (("device", {"devices": [{"id": "a", "name": name, "identifiers": [["hue", "1"]]}]}), ("entity", {"entities": [{"entity_id": "light.x", "device_id": "a"}]}), ("area", {"areas": []})): write(d / f".storage/core.{n}_registry", json.dumps({"data": x}))

    def test_home_assistant_in_its_usual_place(self):
        self.lamp(self.home / "homeassistant", "Closedlamp"); self.assertIn("Closedlamp", json.dumps(probe(self.home))); self.assertNotIn("Closedlamp", json.dumps(probe(self.home, closed=["~/homeassistant"])))

    def test_home_assistant_through_a_mount(self): # an open compose file that points into a closed or a private folder, also by a link
        self.lamp(self.home / "work/finance/config", "Privatelamp"); (self.home / "work/ha").mkdir(); (self.home / "work/ha/link").symlink_to(self.home / "work/finance/config")
        for m in ("../finance/config", "./link"): write(self.home / "work/ha/compose.yaml", f"services:\n  homeassistant:\n    image: homeassistant/home-assistant\n    volumes:\n      - {m}:/config\n"); self.assertNotIn("Privatelamp", json.dumps(probe(self.home)), m)
        self.lamp(self.home / "work/ha/config", "Openlamp"); write(self.home / "work/ha/compose.yaml", "services:\n  homeassistant:\n    image: homeassistant/home-assistant\n    volumes:\n      - ./config:/config\n"); self.assertIn("Openlamp", json.dumps(probe(self.home))); self.assertNotIn("Openlamp", json.dumps(probe(self.home, closed=["~/work/ha"])))

    def test_links_out_of_an_open_project(self):
        shop = self.home / "work/shop"; write(self.home / "work/finance/x.yml", "a: http://linkedprivate:9601\n"); write(shop / ".env", "A=http://linkedsecret:9602\n"); write(self.home / "notes/ok.yml", "a: http://linkedfine:9603\n")
        for n, to in (("one.yml", self.home / "work/finance/x.yml"), ("two.yml", shop / ".env"), ("three.yml", self.home / "notes/ok.yml"), ("four.yml", shop / "parts/medical/a.py")): (shop / n).symlink_to(to)
        subprocess.run(["git", "-C", str(shop), "add", "-A"], check=True); t = json.dumps(probe(self.home)); self.assertIn("linkedfine", t)
        for w in ("linkedprivate", "linkedsecret", "privatehost"): self.assertNotIn(w, t)

    def full(self): # one of everything that is read from a folder, with a word in it that shows it was read
        h = self.home; shop = h / "work/shop"; write(shop / "README.md", "# Shop\n\nReadmeword is a sentence that says what this is.\n"); write(shop / "run.sh", "#!/bin/sh\ncurl http://scripthost:9501\nsystemctl start jobword.service\n"); write(h / ".config/systemd/user/a.service", f"[Unit]\nDescription=Plain\n[Service]\nExecStart={shop}/run.sh\n")
        self.lamp(shop / "config", "Lampword"); write(h / "work/ha/compose.yaml", "services:\n  homeassistant:\n    image: homeassistant/home-assistant\n    volumes:\n      - ../shop/config:/config\n"); g = ["git", "-C", str(shop), "-c", "user.name=a", "-c", "user.email=a@example.com"]
        for c in (["checkout", "-qb", "branchword"], ["remote", "add", "origin", "https://example.com/me/remoteword.git"], ["add", "-A"], ["commit", "-qm", "commitword"], ["worktree", "add", "-q", str(h / "code/second"), "-b", "secondbranch"]): subprocess.run([*g, *c], check=True, capture_output=True)
        (h / "code/second/README.md").unlink()
    WORDS = ("Readmeword", "scripthost", "jobword", "Lampword", "branchword", "remoteword", "commitword", "secondbranch", "shopfront", "openhost")
    LEVELS = ("~", "~/", "HOME", "HOME/", "UP", "/", "~/work", "~/work/", "WORK", "~/work/shop", "~/Work/SHOP", "~/work/x/../shop", "~/link", "~/linkwork/shop")
    def typed(self, c): h = str(self.home); return {"HOME": h, "HOME/": h + "/", "UP": os.path.dirname(h), "WORK": h + "/work"}.get(c, c)

    def test_closed_at_every_level(self): # the look itself, and what a sleeping machine showed before
        self.full(); (self.home / "link").symlink_to(self.home / "work/shop"); (self.home / "linkwork").symlink_to(self.home / "work"); before = json.dumps(probe(self.home))
        for w in ("Readmeword", "scripthost", "jobword", "Lampword", "remoteword", "shopfront", "openhost"): self.assertIn(w, before)
        for c in self.LEVELS:
            d = probe(self.home, closed=[self.typed(c)]); t = json.dumps(d); d["projects"] = [o for o in d["projects"] if o["path"] != "~/code/second"]; rest = json.dumps(d) # the second copy has files of its own, but its history is kept in the closed one
            for w in ("Readmeword", "Lampword", "branchword", "remoteword", "commitword", "secondbranch"): self.assertNotIn(w, t, c)
            for w in self.WORDS: self.assertNotIn(w, rest, c)
            if "link" in c: continue # a link on a sleeping machine cannot be followed
            t = json.dumps(atlas.shutold(json.loads(before), [c if c.startswith("~") and ".." not in c else os.path.normpath(self.typed(c).replace("~", str(self.home), 1))]))
            for w in self.WORDS: self.assertNotIn(w, t, "asleep " + c)

    def test_a_part_of_a_project_closed(self): # the rest of it still shows when the machine is awake
        self.full(); before = json.dumps(probe(self.home)); t = json.dumps(probe(self.home, closed=["~/work/shop/config"])); self.assertIn("Readmeword", t); self.assertNotIn("Lampword", t); self.assertNotIn("Lampword", json.dumps(atlas.shutold(json.loads(before), ["~/work/shop/config"])))

    def test_a_folder_added_by_hand_closed(self): # one outside the home folder, itself and the one above it
        with tempfile.TemporaryDirectory() as d:
            write(pathlib.Path(d) / "extra/thing/compose.yaml", COMPOSE.format("addedservice", 9311)); r = d + "/extra"; before = probe(self.home, roots=[r]); self.assertIn("addedservice", json.dumps(before))
            for c in (r, r + "/", d, r + "/thing", "/"): self.assertNotIn("addedservice", json.dumps(probe(self.home, roots=[r], closed=[c])), c); self.assertNotIn("addedservice", json.dumps(atlas.shutold(json.loads(json.dumps(before)), [c])), c)

    def test_closed_wins_from_opened(self): self.assertNotIn("secretledger", json.dumps(probe(self.home, closed=["~/work"], opened=["~/work/finance"])))

    def test_nothing_is_opened_or_asked_of_git_in_a_closed_home(self):
        spy = "import sys,json\nS=[]\nsys.addaudithook(lambda e,a: S.append(str(a[0]) if e=='open' else str(a[1])) if e in ('open','subprocess.Popen') else None)\nsys.argv=['probe.py',%r]\nexec(compile(open(%r).read(),'probe.py','exec'))\nsys.stderr.write('\\n'.join(S))\n" % (json.dumps({"closed": ["~"]}), str(HERE / "probe.py")); self.full()
        r = subprocess.run([sys.executable, "-I", "-c", spy], capture_output=True, text=True, timeout=60, env={**os.environ, "HOME": str(self.home)}); self.assertEqual(r.returncode, 0, r.stderr[-500:]); self.assertNotIn(str(self.home), r.stderr); self.assertNotIn("'git'", r.stderr)

    def test_the_last_container_without_a_door(self): # Docker ends its line with an empty column
        spy = "import sys,json,subprocess,types\nsys.argv=['probe.py']\nN={'__name__':'x'}\nexec(compile(open(%r).read(),'probe.py','exec'),N)\nN['os'].path.exists=lambda p: True\nN['subprocess'].run=lambda *a,**k: types.SimpleNamespace(returncode=0,stdout='one\\timg\\tUp\\t80/tcp\\ntwo\\timg\\tUp\\t\\n')\nprint(json.dumps(N['docker']()))" % str(HERE / "probe.py")
        r = subprocess.run([sys.executable, "-I", "-c", spy], capture_output=True, text=True, timeout=60); self.assertEqual([x[0] for x in json.loads(r.stdout)], ["one", "two"], r.stderr)

    def test_a_private_folder_added_by_hand(self): write(self.home / "deep/legal/firm/compose.yaml", COMPOSE.format("addedbyhand", 9307)); self.assertIn("addedbyhand", json.dumps(probe(self.home, roots=["~/deep/legal"])))

    def test_an_opened_one_is_read(self): self.assertIn("secretledger", json.dumps(probe(self.home, opened=["~/work/finance"])))

    def test_git_settings_in_a_folder_start_nothing(self):
        hit = self.home / "started"; prog = self.home / "bad.sh"; write(prog, f"#!/bin/sh\ntouch {hit}\n"); prog.chmod(0o755); g = ["git", "-C", str(self.home / "work/shop")]
        for k, v in (("core.fsmonitor", str(prog)), ("log.showSignature", "true"), ("gpg.program", str(prog))): subprocess.run([*g, "config", k, v], check=True)
        probe(self.home); self.assertFalse(hit.exists())


class Quiet(unittest.TestCase): # nothing beyond this machine before a yes
    def setUp(self): shutil.rmtree(atlas.DATA, ignore_errors=True)

    def test_first_look(self):
        with mock.patch.object(logos, "fetch", side_effect=AssertionError("went online")), mock.patch.object(atlas.around, "tail", side_effect=AssertionError("asked Tailscale")), mock.patch.object(atlas.around, "run", side_effect=AssertionError("browsed the network")), mock.patch.object(access, "walk", side_effect=AssertionError("knocked")), mock.patch.object(access, "sshnames", side_effect=AssertionError("read the SSH list")):
            d = atlas.chart(); self.assertEqual([x["id"] for x in d["access"] if x["on"] and x["ask"]], []); self.assertEqual(atlas.settle({"access:logos": "no"}), [])

    def test_an_agent_cannot_say_yes(self):
        atlas.chart()
        for i, v in (("access:logos", "yes"), ("access:later", "yes"), ("machine:nas", "yes"), ("lan:192.168.1.0/24", "yes"), ("closed:~/finance", "open"), ("folders", "/"), ("folders", "closed")): self.assertIn("the person has to do it", atlas.tool("answer", {"id": i, "value": v}))
        self.assertFalse(atlas.load(atlas.BOOK, {}))

    def test_closing_is_saved_one_way(self):
        d = pathlib.Path(TMP.name) / "code/thing"; write(d / "compose.yaml", COMPOSE.format("thingservice", 9310)); atlas.chart()
        for typed in ("~/code/thing/", str(d), "~/code/x/../thing"): self.assertEqual(atlas.settle({"closed:" + typed: "closed"}), []); self.assertEqual([k for k in atlas.load(atlas.BOOK, {}) if k.startswith("closed:")], ["closed:~/code/thing"]); self.assertNotIn("thingservice", (atlas.DATA / "scan.json").read_text()); atlas.settle({"closed:" + typed: None}); self.assertIn("thingservice", (atlas.DATA / "scan.json").read_text())
        self.assertIn("no such folder", atlas.settle({"closed:~/code/typo": "closed"})[0])

    def test_closed_while_a_machine_sleeps(self):
        s = lambda: {"projects": [{"path": "~/a/shop", "git": True, "files": [["sub/x.py", 1, "", []]], "what": "Words"}, {"path": "~/b", "what": "Kept"}]}
        for c in ("~/a/shop", "~/a", "~/a/shop/sub", "shop", "sub"): t = json.dumps(atlas.shutold(s(), [c])); self.assertNotIn("Words", t, c); self.assertIn("Kept", t, c)

    def test_closing_home_is_saved_and_survives_a_failed_look(self):
        d = pathlib.Path(TMP.name) / "code/thing"; write(d / "compose.yaml", COMPOSE.format("thingservice", 9310)); atlas.chart(); at = lambda: (atlas.DATA / "scan.json").read_text(); self.assertIn("thingservice", at())
        for typed in ("~", TMP.name, TMP.name + "/"): self.assertEqual(atlas.settle({"closed:" + typed: "closed"}), []); self.assertEqual([k for k in atlas.load(atlas.BOOK, {}) if k.startswith("closed:")], ["closed:~"]); self.assertNotIn("thingservice", at()); self.assertIn("Home folder", json.dumps(atlas.chart()["nodes"])); atlas.settle({"closed:" + typed: None}); self.assertIn("thingservice", at())
        with mock.patch.object(atlas, "scan", return_value=None): atlas.settle({"closed:~/code": "closed"}); self.assertNotIn("thingservice", at()) # the look that follows never came
        atlas.settle({"closed:~/code": None}); self.assertIn("thingservice", at())
        with mock.patch.object(atlas.subprocess, "run", side_effect=OSError): atlas.settle({"closed:~/code": "closed"}); self.assertNotIn("thingservice", at())

    def test_only_home_networks(self):
        for n in ("8.8.8.0/24", "10.0.0.0/8", "0.0.0.0/0", "::/0", "words"): self.assertFalse(access.allowed(n), n)
        self.assertTrue(access.allowed("192.168.1.0/24"))


class Logos(unittest.TestCase):
    def test_no_account_is_looked_up(self): self.assertIsNone(logos.want({"name": "thing", "kind": "service", "in": "home", "image": "ghcr.io/someone/thing:1"}, {}, {"cloud": {}}, {}))

    def test_stays_on_the_site(self):
        for u in ("https://example.com/a.png", "https://www.example.com/"): self.assertTrue(logos.at(u, "example.com"), u)
        for u in ("http://example.com/", "https://other.com/", "https://example.com.other.com/", "https://badexample.com/", "https://192.168.1.1/", "https://me@example.com/", "https://example.com:8443/", "file:///etc/passwd"): self.assertFalse(logos.at(u, "example.com"), u)

    def test_an_icon_elsewhere_is_not_fetched(self):
        asked = []
        def fetch(u, most, site):
            asked.append(u); return (b'<link rel="icon" href="https://192.168.1.1/x.png"><link rel="icon" href="https://other.com/y.png">', "https://example.com/") if len(asked) == 1 else (b"", u)
        with mock.patch.object(logos, "fetch", fetch): logos.get("site", "example.com", [])
        self.assertEqual(asked, ["https://example.com/", "https://example.com/favicon.ico"])

    def test_a_drawing_that_runs_something(self): self.assertIsNone(logos.picture(b"<svg xmlns='http://www.w3.org/2000/svg'><script>1</script>" + b" " * 80 + b"</svg>"))


class Peek(unittest.TestCase):
    def setUp(self): self.t = tempfile.TemporaryDirectory(); self.d = pathlib.Path(self.t.name) / "p"; self.d.mkdir()
    def tearDown(self): self.t.cleanup()

    def test_stays_in_the_folder(self):
        write(self.d.parent / "out.py", "outside"); (self.d / "link.py").symlink_to(self.d.parent / "out.py"); write(self.d / ".env", "A=1"); write(self.d / "id_ed25519", "x")
        for f in ("../out.py", "link.py", str(self.d.parent / "out.py"), ".env", "id_ed25519"): self.assertNotIn("text", peek.read(str(self.d), f), f)

    def test_a_link_inside_the_folder(self): write(self.d / "medical/a.py", "private"); (self.d / "b.py").symlink_to(self.d / "medical/a.py"); self.assertNotIn("text", peek.read(str(self.d), "b.py"))

    def test_covers_secrets(self):
        made = ["hunter2" + "hunter2", "gh" + "p_" + "a1" * 12, "sk" + "-" + "b2" * 12, "letmein" + "99"]
        write(self.d / "a.py", f'password = "{made[0]}"\nx = "{made[1]}"\ny = "{made[2]}"\nz = "postgres://me:{made[3]}@db:5432"\nname = "plain"\n'); r = peek.read(str(self.d), "a.py"); self.assertIn("plain", r["text"])
        for w in made: self.assertNotIn(w, r["text"])

    def test_what_a_machine_sends_is_checked(self):
        for sent, want in (('{"text": "a", "hid": "<img src=x>"}', None), ('{"text": "a", "hid": 2, "more": 1}', {"text": "a", "hid": 2}), ("[1]", None), ('"x"', None), ("{}", None)):
            with mock.patch.object(peek.subprocess, "run", return_value=mock.Mock(stdout=sent)): r = peek.read("~/p", "a.py", ["ssh", "nas"])
            self.assertEqual(r, want) if want else self.assertEqual(list(r), ["why"])

    def test_no_file_from_a_closed_thing(self): self.assertIsNone(peek.known({"x": {"kind": "closed", "path": "~/x", "machine": "m", "files": [["a.py", 1, "", []]]}}, "x:a.py"))


class Keys(unittest.TestCase): # a key stays in the home
    def test_addresses(self):
        for u in ("http://8.8.8.8:8123", "https://1.1.1.1", "ftp://192.168.1.5", "http://me:pw@192.168.1.5"): self.assertIsNone(signin.address(u)[0], u)
        self.assertEqual(signin.address("192.168.1.5")[0], "http://192.168.1.5:8123"); self.assertIsNone(signin.address("http://192.168.1.5:8006", "proxmox")[0])

    def test_checked_again_when_connected(self): # a name that moved outside the home after the first check
        class Sock:
            sent = []
            def getpeername(self): return ("8.8.8.8", 8123)
            def sendall(self, b): self.sent.append(b)
            def close(self): pass
        with mock.patch.object(http.client.HTTPConnection, "connect", lambda c: setattr(c, "sock", Sock())): d, _, _ = signin.look("http://192.168.1.5:8123", "made-up")
        self.assertIsNone(d); self.assertEqual(Sock.sent, [])

    def test_people_and_places_are_dropped(self):
        with mock.patch.object(signin, "ask", side_effect=[["light", "hue.light"], [{"entity_id": "person.anna", "state": "Townville", "attributes": {"friendly_name": "Anna"}}, {"entity_id": "light.annas_lamp", "state": "on"}]]): d, _, _ = signin.look("http://192.168.1.5:8123", "made-up")
        self.assertEqual(d["count"], {"light": 1}); self.assertNotRegex(json.dumps(d).lower(), "anna|townville")

    def test_forgetting_an_address_it_cannot_read(self): # must not forget every key
        signin.keep(atlas.DATA, "proxmox", {"url": "https://192.168.1.9:8006", "key": "made-up"})
        with mock.patch("builtins.print"): self.assertEqual(atlas.signhere("proxmox", ["key", "proxmox", "http://", "--forget"], ["proxmox", "http://"]), 2)
        self.assertEqual(len(signin.kept(atlas.DATA, "proxmox")), 1); signin.forget(atlas.DATA, "proxmox")

    @unittest.skipUnless(shutil.which("openssl"), "needs openssl")
    def test_proxmox_certificate(self): # a certificate nobody agreed to gets no key
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=test", "-keyout", d + "/k", "-out", d + "/c"], check=True, capture_output=True); got = []
            class H(http.server.BaseHTTPRequestHandler):
                def log_message(self, *_): pass
                def do_GET(self): got.append(self.headers.get("Authorization")); self.send_response(401); self.end_headers()
            s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); s.handle_error = lambda *_: None; c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(d + "/c", d + "/k"); s.socket = c.wrap_socket(s.socket, server_side=True); threading.Thread(target=s.serve_forever, daemon=True).start()
            u = f"https://127.0.0.1:{s.server_address[1]}"; new = signin.lookpve(u, "made-up")[3]; self.assertEqual(len(new), 64); signin.lookpve(u, "made-up", "0" * 64); self.assertEqual(got, [])
            signin.lookpve(u, "made-up", new); self.assertEqual(len(got), 1); s.shutdown(); s.server_close()


class Page(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        shutil.rmtree(atlas.DATA, ignore_errors=True)
        with socket.socket() as s: s.bind(("127.0.0.1", 0)); cls.port = s.getsockname()[1]
        threading.Thread(target=atlas.serve, args=(cls.port, False), daemon=True).start()
        for _ in range(300):
            if access.knock("127.0.0.1", cls.port): break
            time.sleep(.1)

    def ask(self, how, path, body=None, **h): c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=60); c.request(how, path, body, {k.replace("_", "-"): v for k, v in h.items()}); return c.getresponse().status

    def test_doors(self):
        self.assertEqual(self.ask("GET", "/"), 200); self.assertEqual(self.ask("GET", "/", Host="evil.example"), 403); self.assertEqual(self.ask("GET", "/code?id=x:y"), 404)
        for p in ("/answer", "/key", "/scan", "/label"): self.assertEqual(self.ask("POST", p, "{}"), 403); self.assertEqual(self.ask("POST", p, "{}", X_Atlas="wrong"), 403)

    def test_only_its_own_script_runs(self):
        c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=60); c.request("GET", "/", headers={"Accept": "text/html"}); r = c.getresponse(); csp = r.getheader("Content-Security-Policy"); n = csp.split("'nonce-")[1].split("'")[0]; self.assertIn("connect-src 'self'", csp); self.assertNotIn("script-src 'unsafe-inline'", csp); self.assertEqual(r.read().decode().count(f'<script nonce="{n}">'), 1)

    def test_this_machine_only(self):
        for ip in {i for s in atlas.load("scan.json", {})["machines"].values() for i in s["machine"]["ips"] if ":" not in i and not i.startswith("127.")}: self.assertFalse(access.knock(ip, self.port), ip)

    def test_what_a_machine_sends_is_checked(self):
        d = atlas.tidy({"logos": {"1": 'x" onerror="alert(1)', "2": "data:image/png;base64,AAAA"}, "projects": [{"icon": {"pic": "javascript:1"}, "files": [["a", 1, "", [["f", 2]]]]}]}); self.assertEqual(list(d["logos"]), ["2"]); self.assertIsNone(d["projects"][0]["icon"])
        with self.assertRaises(ValueError): atlas.tidy({"logos": {}, "projects": [{"files": [["a", 1, "", [["f", '1"><script>']]]]}]})


if __name__ == "__main__": unittest.main()
