"""Your own labels, icons and words for things on the map, kept beside the real names and never in place of them. One small file: {id: {label, icon, what, topic}}.
An id is a thing (plex), a folder in it (my-app:src/) or a file (my-app:src/main.py)."""
import json, os, pathlib, re

MOST = {"label": 60, "icon": 80, "what": 300, "topic": 20}


def read(f):
    try: d = json.loads(pathlib.Path(f).read_text()); return {k: v for k, v in d.items() if isinstance(v, dict)}
    except (OSError, ValueError, AttributeError): return {}


def there(nodes, i): # is it on the map
    i, _, f = str(i).partition(":"); n = nodes.get(i)
    return bool(n) and i != "home" and (not f or any(x[0] == f or f.endswith("/") and x[0].startswith(f) for x in n.get("files", [])))


def put(f, i, new): # only the fields that are given change. An empty one goes back to how it was. Returns what was wrong, or nothing
    new = {k: "".join(c for c in " ".join(str(v or "").split()) if c.isprintable()) for k, v in new.items() if k in MOST and v is not None}
    if not new: return "Give a label, an icon, a color or a few words."
    if any(len(v) > MOST[k] for k, v in new.items()): return "That is too long. A label can have 60 letters, and the words 300."
    if new.get("icon") and not re.fullmatch(r"(logo:)?[\w.:-]+", new["icon"]): return "That is not an icon I have."
    d = read(f); x = {k: v for k, v in {**d.get(i, {}), **new}.items() if v}; d.pop(i, None)
    if x: d[i] = x
    if len(d) > 5000: return "There are too many labels already."
    t = pathlib.Path(str(f) + ".new"); t.write_text(json.dumps(d, ensure_ascii=False, indent=1)); os.chmod(t, 0o600); t.replace(f); return ""
