//! Pictures: what a file really is, the icon a project has in its own files, and the one a web page gives the browser.
use crate::probe::{Home, OLD, TESTY};
use crate::util::*;
use crate::web::{self, Url};
use crate::rx;
use roxmltree::Node;
use serde_json::{Value, json};
use std::collections::HashMap;

/// A picture as text, or nothing. It goes by its first letters. A drawing that could load or run something is refused.
pub fn picture(b: &[u8], most: usize) -> Option<String> {
    let k = if b.starts_with(b"\x89PNG\r\n\x1a\n") { "png" } else if b.starts_with(b"\xff\xd8\xff") { "jpeg" } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") { "webp" } else if b.starts_with(b"\0\0\x01\0") { "x-icon" }
        else { let t = String::from_utf8_lossy(b); if cutoff(&t, 1500).contains("<svg") && !rx!(r#"(?i)<script|<foreignObject|\son\w+\s*=|<!ENTITY|href\s*=\s*["']\s*(?!#|data:image)"#).is(&t) { "svg+xml" } else { return None; } };
    (b.len() > 60 && b.len() <= most).then(|| format!("data:image/{k};base64,{}", b64(b)))
}
/// The icons a page names, best first: a drawing, else the one nearest to 128 dots.
pub fn links(page: &str, came: &Url) -> Vec<(i64, i64, Url)> {
    let mut best = vec![];
    for t in rx!(r"(?i)<link\b[^>]*>").all(page) {
        let a: HashMap<String, &str> = rx!(r#"([\w-]+)\s*=\s*(["']?)([^"'>\s]+(?:\s[^"'>]*)?)\2"#).all(t.g(0)).iter().map(|c| (c.g(1).to_lowercase(), c.g(3))).collect(); let g = |k: &str| a.get(k).copied().unwrap_or(""); let (rel, h) = (g("rel").to_lowercase(), g("href").replace("&amp;", "&"));
        if !rel.contains("icon") || rel.contains("mask") || h.is_empty() { continue; }
        let n: i64 = rx!(r"\d+").first(g("sizes")).and_then(|n| n.parse().ok()).unwrap_or(if rel.contains("apple") { 180 } else { 32 });
        if let Some(u) = came.join(&h) { best.push((!u.path.contains(".svg") as i64, (n - 128).abs(), u)); }
    }
    best.sort_by_key(|x| (x.0, x.1, x.2.full())); best
}
fn fetch(u: Url, most: usize, hops: u8) -> Option<(Vec<u8>, Url)> {
    let a = web::plain(&u, &[("User-Agent", "atlas"), ("Accept", "*/*")], most, 2.5).ok()?;
    if matches!(a.status, 301 | 302 | 303 | 307 | 308) && hops > 0 && let Some(w) = a.head("Location") { let n = u.join(w)?; return if n.scheme == "http" && (n.host == u.host || n.host == "localhost") && n.door() == u.door() { fetch(Url { host: u.host.clone(), port: u.port, ..n }, most, hops - 1) } else { None }; }
    (a.status == 200).then_some((a.body, u))
}
/// The logo of a web page that runs here.
pub fn logo(ip: &str, port: u16) -> Option<String> {
    let top = Url { scheme: "http".into(), host: ip.trim_matches(['[', ']']).into(), port: Some(port), path: "/".into(), ..Default::default() }; let (page, came) = fetch(top.clone(), 300_000, 3).unwrap_or((vec![], top.clone()));
    let mut want: Vec<Url> = links(&String::from_utf8_lossy(&page), &came).into_iter().filter(|x| x.2.host == top.host && x.2.door() == port).map(|x| x.2).take(4).collect(); want.push(Url { path: "/favicon.ico".into(), ..top });
    want.into_iter().find_map(|u| picture(&fetch(u, 60_000, 3)?.0, 60_000))
}

// ---- Android
const A: &str = "http://schemas.android.com/apk/res/android";
type Paint = (String, Option<f64>); // a color and how solid. Nothing: fully
type Colors = HashMap<String, String>;
fn solid(p: &Paint) -> String { p.1.map_or("1".into(), |x| format!("{x:?}")) }
fn color(v: &str, p: &Colors) -> Option<Paint> {
    let v = match rx!(r"^@color/(\w+)$").get(v) { Some(m) => p.get(m.g(1)).map_or("", |x| x), None => v }; let h = rx!(r"^#([0-9a-fA-F]{3,8})$").get(v)?.g(1).to_string();
    if !matches!(h.len(), 3 | 4 | 6 | 8) { return None; }
    let h: String = if h.len() > 4 { h } else { h.chars().flat_map(|c| [c, c]).collect() };
    Some((format!("#{}", &h[h.len() - 6..]), (h.len() == 8).then(|| (u8::from_str_radix(&h[..2], 16).unwrap() as f64 / 255.0 * 1000.0).round() / 1000.0)))
}
fn a<'x>(x: &Node<'x, '_>, k: &str) -> Option<&'x str> { x.attribute((A, k)) }
fn num(x: &Node, k: &str, d: &str) -> String { format!("{:?}", a(x, k).unwrap_or(d).parse::<f64>().unwrap_or(0.0)) }
fn nf(x: &Node, k: &str, d: &str) -> f64 { a(x, k).unwrap_or(d).parse().unwrap_or(0.0) }
fn q(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#x27;") }
fn paint(x: &Node, k: &str, p: &Colors, tag: &str, defs: &mut Vec<String>) -> Option<Paint> {
    let g = x.children().find(|c| c.has_tag_name(("http://schemas.android.com/aapt", "attr")) && c.attribute("name") == Some(&format!("android:{k}"))).and_then(|c| c.children().find(|g| g.has_tag_name("gradient")));
    let Some(g) = g else { return color(a(x, k).unwrap_or(""), p) };
    let i = format!("g{tag}{}", defs.len()); let r = a(&g, "type") == Some("radial"); let mut at: Vec<(&str, &str)> = g.children().filter(|t| t.has_tag_name("item")).map(|t| (a(&t, "offset").unwrap_or("0"), a(&t, "color").unwrap_or(""))).collect();
    if at.is_empty() { at = [("0", "startColor"), (".5", "centerColor"), ("1", "endColor")].into_iter().filter_map(|(o, c)| Some((o, a(&g, c)?))).collect(); }
    let stops: String = at.iter().filter_map(|(o, v)| { let c = color(v, p)?; Some(format!(r#"<stop offset="{:?}" stop-color="{}" stop-opacity="{}"/>"#, o.parse::<f64>().unwrap_or(0.0), c.0, solid(&c))) }).collect();
    let n = |k| num(&g, k, "0"); let place = if r { format!(r#"cx="{}" cy="{}" r="{}""#, n("centerX"), n("centerY"), n("gradientRadius")) } else { format!(r#"x1="{}" y1="{}" x2="{}" y2="{}""#, n("startX"), n("startY"), n("endX"), n("endY")) };
    let w = if r { "radial" } else { "linear" }; defs.push(format!(r#"<{w}Gradient id="{i}" gradientUnits="userSpaceOnUse" {place}>{stops}</{w}Gradient>"#)); Some((format!("url(#{i})"), None))
}
fn walk(e: &Node, p: &Colors, tag: &str, defs: &mut Vec<String>) -> String {
    let mut o = String::new();
    for x in e.children().filter(|x| x.is_element()) {
        if x.has_tag_name("group") {
            let (px, py) = (nf(&x, "pivotX", "0"), nf(&x, "pivotY", "0")); let inner = walk(&x, p, tag, defs);
            o += &format!(r#"<g transform="translate({:?} {:?}) rotate({}) scale({} {}) translate({:?} {:?})">{inner}</g>"#, nf(&x, "translateX", "0") + px, nf(&x, "translateY", "0") + py, num(&x, "rotation", "0"), num(&x, "scaleX", "1"), num(&x, "scaleY", "1"), -px, -py);
        } else if x.has_tag_name("path") {
            let (f, s) = (paint(&x, "fillColor", p, tag, defs), paint(&x, "strokeColor", p, tag, defs)); let f = f.unwrap_or(("none".into(), None));
            o += &format!(r#"<path d="{}" fill="{}" fill-opacity="{:?}""#, q(a(&x, "pathData").unwrap_or("")), f.0, f.1.unwrap_or(1.0) * nf(&x, "fillAlpha", "1")); if a(&x, "fillType") == Some("evenOdd") { o += r#" fill-rule="evenodd""#; }
            if let Some(s) = s { o += &format!(r#" stroke="{}" stroke-opacity="{:?}" stroke-width="{}" stroke-linecap="{}" stroke-linejoin="{}""#, s.0, s.1.unwrap_or(1.0) * nf(&x, "strokeAlpha", "1"), num(&x, "strokeWidth", "0"), q(a(&x, "strokeLineCap").unwrap_or("butt")), q(a(&x, "strokeLineJoin").unwrap_or("miter"))); }
            o += "/>";
        }
    }
    o
}
enum Drawn { Svg(String), Adaptive(String), File(String) }
fn drawn(h: &Home, res: &str, r: &str, p: &Colors, deep: u8) -> Option<Drawn> {
    if let Some(c) = color(r, p) { return Some(Drawn::Svg(format!(r#"<rect width="108" height="108" fill="{}" fill-opacity="{}"/>"#, c.0, solid(&c)))); }
    let m = rx!(r"^@(drawable|mipmap)/(\w+)$").get(r)?; if deep > 3 { return None; }
    let mut fs = vec![]; for d in names(res) { if d.split('-').next() == Some(m.g(1)) && !d.contains("night") { for x in [".xml", ".webp", ".png", ".jpg", ".jpeg"] { let f = format!("{res}/{d}/{}{x}", m.g(2)); if is_file(&f) && !is_link(&f) { fs.push(f); } } } }
    let len = |f: &String| std::fs::metadata(f).map_or(u64::MAX, |m| m.len());
    if let Some(f) = top(fs.iter().filter(|f| !f.ends_with(".xml") && len(f) <= 60_000), |f| len(f)) { return Some(Drawn::File(f.clone())); }
    for f in fs.iter().filter(|f| f.ends_with(".xml")) {
        let t = h.slurp(f); if t.contains("<!DOCTYPE") || t.contains("<!ENTITY") { continue; }
        let x = roxmltree::Document::parse(&t).ok()?; let e = x.root_element();
        if e.has_tag_name("vector") { let (w, hi) = (a(&e, "viewportWidth")?.parse::<f64>().ok()?, a(&e, "viewportHeight")?.parse::<f64>().ok()?); let tag = format!("{deep}{}", &sha(f.as_bytes())[..4]); let mut defs = vec![]; let body = walk(&e, p, &tag, &mut defs); return Some(Drawn::Svg(format!(r#"<svg x="0" y="0" width="108" height="108" viewBox="0 0 {w:?} {hi:?}"><defs>{}</defs>{body}</svg>"#, defs.concat()))); }
        if e.has_tag_name("adaptive-icon") {
            let mut o = String::new();
            for k in ["background", "foreground"] { let r = e.children().find(|c| c.has_tag_name(k)); match drawn(h, res, r.and_then(|r| a(&r, "drawable")).unwrap_or(""), p, deep + 1) { Some(Drawn::Svg(s)) => o += &s, Some(Drawn::File(f)) if let Some(u) = picture(&h.raw(&f), 60_000) => o += &format!(r#"<image width="108" height="108" href="{u}"/>"#), _ if k == "foreground" => return None, _ => {} } }
            return Some(Drawn::Adaptive(o));
        }
        if e.has_tag_name("bitmap") { return drawn(h, res, a(&e, "src").unwrap_or(""), p, deep + 1); }
    }
    None
}
/// Of several icons in a project, the one that belongs to the biggest part of it.
pub fn own(h: &Home, o: &Value) -> Value {
    let icons = rx!(r"(?i)(^|/)(ic_launcher|favicon|apple-touch-icon|app[-_]?icon|icon|logo)([-_@]?\d+(x\d+)?)?\.(svg|png|webp|jpe?g|ico)$"); let p = h.long(o.s("path")); let mut best = vec![];
    let size = |d: &str| -> i64 { o.l("files").iter().filter(|f| !st(at(f, 2)).is_empty() && st(at(f, 0)).starts_with(d)).map(|f| at(f, 1).as_i64().unwrap_or(0)).sum() };
    for f in o.l("files").iter().map(|f| st(at(f, 0)).to_string()).chain(h.listing(&p, o.b("git")).into_iter().filter(|x| icons.is(x))) {
        if TESTY.is(&f) || OLD.is(&f) || rx!(r"(?i)(^|/)(backups?|docs?|examples?|samples?|vendor|third[-_]party)/").is(&f) || crate::probe::SECRET.is(&f) { continue; }
        if f.ends_with("AndroidManifest.xml") && format!("/{f}").contains("/main/") { best.push((size(&rx!(r"(app/)?src/main/AndroidManifest\.xml$").sub(&f, |_| String::new())), 2, 0, f)); }
        else if icons.is(&f) && !format!("/{f}").contains("/res/") {
            let m = rx!(r"(^|/)(app/src/main|src/main|src-tauri|web|www|public|static|assets?|pics|images|img|icons?|resources|res|frontend|client|ui|app)(/|$)").get(&f); if m.is_none() && f.contains('/') { continue; }
            let n = m.and_then(|m| m.span(0)).map_or(0, |s| s.0); let dots: i64 = rx!(r"\d+").first(base(&f)).and_then(|n| n.parse().ok()).unwrap_or(128); best.push((size(&if n > 0 { format!("{}/", &f[..n]) } else { String::new() }), rx!(r"(?i)icon|logo").is(base(&f)) as i64, -(dots - 128).abs(), f));
        }
    }
    best.sort(); best.dedup(); best.reverse();
    for (.., f) in best.into_iter().take(6) {
        let full = join(&p, &f); if is_link(&full) || !real(&full).starts_with(&format!("{}/", real(&p))) { continue; }
        let u = if f.ends_with(".xml") {
            let t = h.slurp(&full); let Some(m) = rx!(r#"(?s)<application\b[^>]*?android:icon="([^"]+)""#).get(&t) else { continue }; let res = format!("{}/res", dir(&full)); let vals: String = names(&format!("{res}/values")).iter().filter(|x| x.ends_with(".xml")).map(|x| h.slurp(&format!("{res}/values/{x}"))).collect();
            let p: Colors = rx!(r#"<color name="(\w+)">\s*(#\w+)"#).all(&vals).iter().map(|c| (c.g(1).into(), c.g(2).into())).collect();
            match drawn(h, &res, m.g(1), &p, 0) { None => None, Some(Drawn::File(f)) => picture(&h.raw(&f), 60_000), Some(d) => { let (s, round) = match &d { Drawn::Adaptive(s) => (s, true), Drawn::Svg(s) | Drawn::File(s) => (s, false) }; let (vb, xy, wh, r) = if round { ("18 18 72 72", 18, 72, 16) } else { ("0 0 108 108", 0, 108, 24) }; picture(format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="{vb}"><clipPath id="round"><rect x="{xy}" y="{xy}" width="{wh}" height="{wh}" rx="{r}"/></clipPath><g clip-path="url(#round)">{s}</g></svg>"##).as_bytes(), 60_000) } }
        } else if std::fs::metadata(&full).is_ok_and(|m| m.len() <= 60_000) { picture(&h.raw(&full), 60_000) } else { None };
        if let Some(u) = u { return json!({"file": f, "pic": u}); }
    }
    Value::Null
}
