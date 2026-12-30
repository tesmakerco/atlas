"""Opens one code file that is already on the map, to show it in a box. Only files the look itself listed, never a closed folder, a secret or a file with a private-looking name.
Values that look like a password or key are covered before the text leaves the machine it is on."""
import json, shlex, subprocess, sys

READ = r'''
import json, os, re, sys
root, f = (os.path.realpath(os.path.expanduser(sys.argv[1])), sys.argv[2]); p = os.path.realpath(os.path.join(root, f)); link = p != os.path.normpath(os.path.join(root, f)); out = {}
SECRET = re.compile(r"(^|/)(\.env.*|.*\.env|.*\.(pem|key|p12|pfx|jks|keystore|kdbx|ovpn)|id_(rsa|ed25519|ecdsa).*|.*token|auth\.json|\.?credentials.*|secrets?\..*|\.netrc|\.npmrc|\.pypirc|.*\.sqlite3?|.*\.db)$", re.I)
NAMED = re.compile(r"""((?:pass(?:word|wd|phrase)?|secret|token|api[_-]?key|access[_-]?key|private[_-]?key|auth(?:orization)?|bearer|credential|pin(?:code)?)[\w-]*["']?\s*(?::(?!:)|=(?!=)|\s)\s*(?:str\s*=\s*)?[brf]?["'])([^"'\s]{6,})(["'])""", re.I)
BARE = re.compile(r"\b(?:sk-[\w-]{16,}|gh[pousr]_\w{20,}|github_pat_\w{20,}|xox[a-z]-[\w-]{10,}|AKIA[0-9A-Z]{16}|AIza[\w-]{30,}|eyJ[\w-]{15,}\.[\w-]{10,}\.[\w-]+|tskey-[\w-]{10,}|hf_\w{20,})")
LOGIN = re.compile(r"(\w+://[^\s:/@\"']{1,80}:)([^\s@/\"']{3,})(@)")
UNQUOTED = re.compile(r"^(\s*(?:export\s+|-\s*)?[\w.-]*(?:password|passwd|secret|token|api_?key)[\w.-]*\s*[:=]\s*)([^\s\"'$({\[][^\s\"'(){}\[\],;]{7,})\s*$", re.I | re.M)
try:
    if link: out["why"] = "That is a link to another file, so I did not open it."
    elif not p.startswith(root + os.sep) or SECRET.search(p) or not os.path.isfile(p): out["why"] = "That file is not there any more, or I may not open it."
    elif os.path.getsize(p) > 600000: out["why"] = "That file is too big to show here."
    else:
        s = open(p, encoding="utf8").read(); n = 0; hide = lambda m: m[1] + "\u2022" * 8 + (m[3] if m.lastindex > 2 else "")
        if re.search(r"-----BEGIN [A-Z ]*PRIVATE KEY-----\s+[A-Za-z0-9+/=]{20}", s): out["why"] = "That file holds a private key, so I did not open it."
        else:
            for rx, by in ((NAMED, hide), (LOGIN, hide), (UNQUOTED, hide), (BARE, "\u2022" * 8)): s, k = rx.subn(by, s); n += k
            out.update(text=s, hid=n)
except (OSError, UnicodeError): out["why"] = "I could not read that file."
print(json.dumps(out))
'''


def known(nodes, i): # (machine, folder, file) for a file on the map, or nothing
    i, _, f = str(i).partition(":"); n = nodes.get(i) or {}
    m, p = n.get("code") or (n.get("machine"), n.get("path")); return (m, p, f) if n.get("kind") != "closed" and n.get("path") and any(x[0] == f for x in n.get("files", [])) else None


def why(nodes, i): # the reason a file is not one I can open, in plain words
    i, _, f = str(i).partition(":"); n = nodes.get(i)
    if not n: return f"There is no {i} on the map, so there is no file in it either."
    if n.get("kind") == "closed": return f"{n['name']} is closed on this map, so nothing in it is looked at."
    if not n.get("files"): return f"{n['name']} has no code files on the map. It is a {n['kind']}."
    if not f or f.endswith("/") or any(x[0].startswith(f + "/") for x in n["files"]): return f"That is a folder, or no file at all. Look at {i}:{f.rstrip('/') + '/' if f else ''} to see what is in it, then read one file."
    m, p = n.get("code") or (n["machine"], n["path"]); near = [x[0] for x in n["files"] if x[0].rsplit("/", 1)[-1] == f.rsplit("/", 1)[-1]][:5]
    return "That file is not on the map. The map holds program code and build files. Settings, data, documents, pictures, very large projects' extra files and anything with a private-looking name are left out, and so is a file that is not there. " + (f"Files with that name: {', '.join(near)}. " if near else "") + f"With access to {m}, look in {p}."


def read(folder, f, ssh=None): # ssh is the start of a command that reaches the other machine
    cmd = [*ssh, "python3 -I - " + shlex.join([folder, f])] if ssh else [sys.executable, "-I", "-", folder, f]
    try: r = subprocess.run(cmd, input=READ, capture_output=True, text=True, timeout=20); d = json.loads(r.stdout); return {"text": str(d["text"]), "hid": int(d.get("hid", 0))} if "text" in d else {"why": str(d["why"])[:300]} # only these, whatever a machine sends
    except (OSError, ValueError, TypeError, KeyError, AttributeError, subprocess.SubprocessError): return {"why": "The machine it is on did not answer. It may be asleep."}
