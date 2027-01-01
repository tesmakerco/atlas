//! A small web server: one thread for each visitor, one answer for each visit.
use atlas_look::{util::cutoff, web};
use std::io::{self, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
use std::time::Duration;

pub struct Ask { pub how: String, pub to: String, pub path: String, pub q: Vec<(String, String)>, heads: Vec<(String, String)>, pub left: u64, r: BufReader<TcpStream>, wait: bool }
impl Ask {
    pub fn head(&self, k: &str) -> &str { self.heads.iter().find(|h| h.0.eq_ignore_ascii_case(k)).map_or("", |h| &h.1) }
    pub fn size(&self) -> Option<u64> { let n = self.head("Content-Length"); if n.is_empty() || !n.bytes().all(|c| c.is_ascii_digit()) { None } else { n.parse().ok() } }
    /// One word from after the `?`.
    pub fn one(&self, k: &str) -> &str { self.q.iter().find(|x| x.0 == k && !x.1.is_empty()).map_or("", |x| &x.1) }
    /// All that was sent, when it is not more than `most`.
    pub fn body(&mut self, most: u64) -> Option<Vec<u8>> { if self.size().unwrap_or(0) > most { return None; } let mut b = vec![]; self.read_to_end(&mut b).ok()?; (self.left == 0).then_some(b) }
    pub fn json(&mut self, most: u64) -> Option<serde_json::Value> { serde_json::from_slice(&self.body(most)?).ok() }
}
impl Read for Ask { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { if self.left == 0 { return Ok(0); } if self.wait { self.wait = false; self.r.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?; } let n = b.len().min(self.left.min(1 << 20) as usize); let n = self.r.read(&mut b[..n])?; if n == 0 { return Err(io::ErrorKind::UnexpectedEof.into()); } self.left -= n as u64; Ok(n) } }
pub struct Reply { pub code: u16, pub heads: Vec<(String, String)>, pub body: Vec<u8> }
impl Reply {
    pub fn new(code: u16, kind: &str, body: impl Into<Vec<u8>>) -> Reply { Reply { code, heads: vec![("Content-Type".into(), kind.into())], body: body.into() } }
    pub fn text(code: u16, t: impl Into<String>) -> Reply { Reply::new(code, "text/plain; charset=utf-8", t.into()) }
    pub fn html(t: String) -> Reply { Reply::new(200, "text/html; charset=utf-8", t) }
    pub fn json(v: &serde_json::Value) -> Reply { Reply::new(200, "application/json; charset=utf-8", v.to_string()) }
    pub fn with(mut self, k: &str, v: &str) -> Reply { self.heads.retain(|h| !h.0.eq_ignore_ascii_case(k)); self.heads.push((k.into(), v.chars().filter(|c| !c.is_control()).collect())); self }
}
fn word(c: u16) -> &'static str { match c { 200 => "OK", 202 => "Accepted", 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", _ => "Error" } }
fn read(s: &TcpStream) -> io::Result<Ask> {
    let mut r = BufReader::with_capacity(1 << 16, s.try_clone()?); let l = web::line(&mut r)?; let w: Vec<&str> = l.split(' ').collect(); let bad = || io::Error::from(io::ErrorKind::InvalidData); if w.len() != 3 || !w[2].starts_with("HTTP/1.") || !w[1].starts_with('/') { return Err(bad()); }
    let heads = web::heads(&mut r)?; let (p, q) = w[1].split_once('?').unwrap_or((w[1], "")); let mut a = Ask { how: w[0].into(), to: w[1].into(), path: web::unquote(p), q: web::form(q), heads, left: 0, r, wait: false }; a.left = a.size().unwrap_or(0); a.wait = a.left > 0 && a.head("Expect").eq_ignore_ascii_case("100-continue"); Ok(a)
}
fn send(s: &mut TcpStream, r: Reply, only: bool) -> io::Result<()> {
    let mut h = format!("HTTP/1.1 {} {}\r\nConnection: close\r\nDate: {}\r\nContent-Length: {}\r\n", r.code, word(r.code), chrono::Utc::now().format("%a, %d %b %Y %H:%M:%S GMT"), r.body.len()); for (k, v) in &r.heads { h += &format!("{k}: {v}\r\n"); } h += "\r\n"; s.write_all(h.as_bytes())?; if only { Ok(()) } else { s.write_all(&r.body) }
}
/// Answers until the program ends, up to 200 visitors at once.
pub fn serve(l: TcpListener, f: impl Fn(&mut Ask) -> Reply + Send + Sync + 'static) {
    let f = Arc::new(f);
    let busy = Arc::new(AtomicUsize::new(0));
    for s in l.incoming() {
        let Ok(mut s) = s else { std::thread::sleep(Duration::from_millis(50)); continue }; if busy.load(Ordering::Relaxed) > 200 { continue; } busy.fetch_add(1, Ordering::Relaxed); let (f, b2) = (f.clone(), busy.clone());
        let t = std::thread::Builder::new().stack_size(8 << 20).spawn(move || {
            let _ = s.set_read_timeout(Some(Duration::from_secs(60))); let _ = s.set_write_timeout(Some(Duration::from_secs(60))); let _ = s.set_nodelay(true);
            match read(&s) { Err(e) => if e.kind() == io::ErrorKind::InvalidData { let _ = send(&mut s, Reply::text(400, "Not understood"), false); }, Ok(mut a) => {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut a))).unwrap_or_else(|_| { eprintln!("went wrong: {} {}", a.how, cutoff(&a.to, 200)); Reply::text(500, "Something went wrong here") }); let ok = send(&mut s, r, a.how == "HEAD"); let _ = s.shutdown(Shutdown::Write);
                if ok.is_ok() && a.left > 0 { let _ = s.set_read_timeout(Some(Duration::from_secs(2))); a.wait = false; let _ = io::copy(&mut (&mut a).take(64 << 20), &mut io::sink()); } // so that a visitor who is still sending gets to read the answer
            } } b2.fetch_sub(1, Ordering::Relaxed);
        }); if t.is_err() { busy.fetch_sub(1, Ordering::Relaxed); }
    }
}
/// Letters nobody can guess.
pub fn secret() -> String { use base64::Engine; let mut b = [0u8; 18]; getrandom::fill(&mut b).expect("no random numbers"); base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b) }
/// Are these the same? It takes as long when they are not.
pub fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (a, b)| x | (a ^ b)) == 0 }
