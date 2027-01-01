//! Addresses, and the smallest browser that does the job.
use std::io::{self, BufRead, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Url { pub scheme: String, pub user: Option<String>, pub pass: Option<String>, pub host: String, pub port: Option<u16>, pub path: String, pub query: String }
impl Url {
    /// Nothing when the address cannot be right, such as a port that is not a number.
    pub fn read(t: &str) -> Option<Url> {
        let t: String = t.trim_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\t' | '\r' | '\n')).collect(); let t = t.split('#').next().unwrap(); let mut u = Url::default();
        let rest = match t.split_once(':') { Some((s, r)) if s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"+-.".contains(&c)) => { u.scheme = s.to_lowercase(); r } _ => t };
        let (net, rest) = match rest.strip_prefix("//") { Some(r) => r.split_at(r.find(['/', '?']).unwrap_or(r.len())), None => ("", rest) };
        let (path, query) = rest.split_once('?').unwrap_or((rest, "")); u.path = path.into(); u.query = query.into();
        let at = match net.rsplit_once('@') { Some((w, h)) => { let (a, b) = w.split_once(':').map_or((w, None), |(a, b)| (a, Some(b.to_string()))); u.user = Some(a.into()); u.pass = b; h } None => net };
        let (h, p) = if let Some(r) = at.strip_prefix('[') { let (h, r) = r.split_once(']')?; if !(r.is_empty() || r.starts_with(':')) { return None; } (h, r.strip_prefix(':')) } else if at.contains(['[', ']']) { return None; } else { at.split_once(':').map_or((at, None), |(h, p)| (h, Some(p))) };
        u.host = h.to_lowercase(); u.port = match p { None | Some("") => None, Some(p) if p.bytes().all(|c| c.is_ascii_digit()) => Some(p.parse().ok()?), _ => return None }; Some(u)
    }
    pub fn full(&self) -> String { let h = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() }; format!("{}://{h}{}{}", self.scheme, self.port.map_or(String::new(), |p| format!(":{p}")), self.ask()) }
    /// What a server is asked for: the path and the words after it.
    pub fn ask(&self) -> String { format!("{}{}", if self.path.is_empty() { "/" } else { &self.path }, if self.query.is_empty() { String::new() } else { format!("?{}", self.query) }) }
    pub fn door(&self) -> u16 { self.port.unwrap_or(if self.scheme == "https" { 443 } else { 80 }) }
    /// The address that `to` means when it is written on this page.
    pub fn join(&self, to: &str) -> Option<Url> {
        let to = to.trim(); let u = Url::read(to)?;
        if !u.scheme.is_empty() { return Some(u); }
        if to.starts_with("//") { return Some(Url { scheme: self.scheme.clone(), ..u }); }
        let (path, query) = if u.path.is_empty() { (self.path.clone(), if u.query.is_empty() { self.query.clone() } else { u.query }) } else if u.path.starts_with('/') { (u.path, u.query) } else { (format!("{}/{}", self.path.rsplit_once('/').map_or("", |x| x.0), u.path), u.query) };
        let end = path.ends_with('/'); let p = crate::util::norm(&format!("/{}", path.trim_start_matches('/'))); Some(Url { path: if end && p != "/" { p + "/" } else { p }, query, ..self.clone() })
    }
}
/// `%20` and its like, back as letters.
pub fn unquote(t: &str) -> String {
    let b = t.as_bytes(); let (mut o, mut i) = (vec![], 0);
    while i < b.len() { if b[i] == b'%' && let Some(x) = t.get(i + 1..i + 3).filter(|x| x.bytes().all(|c| c.is_ascii_hexdigit())) { o.push(u8::from_str_radix(x, 16).unwrap()); i += 3; } else { o.push(b[i]); i += 1; } }
    String::from_utf8_lossy(&o).into_owned()
}
pub fn quote(t: &str) -> String { t.bytes().map(|c| if c.is_ascii_alphanumeric() || b"_.-~/".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect() }
/// The words of a form or after a `?`, in order.
pub fn form(t: &str) -> Vec<(String, String)> { t.split('&').filter(|x| !x.is_empty()).map(|x| { let (k, v) = x.split_once('=').unwrap_or((x, "")); (unquote(&k.replace('+', " ")), unquote(&v.replace('+', " "))) }).collect() }

pub struct Answer { pub status: u16, pub heads: Vec<(String, String)>, pub body: Vec<u8> }
impl Answer { pub fn head(&self, k: &str) -> Option<&str> { self.heads.iter().find(|h| h.0.eq_ignore_ascii_case(k)).map(|h| h.1.as_str()) } }
fn odd(t: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, t.to_string()) }

pub fn dial(host: &str, port: u16, secs: f64) -> io::Result<TcpStream> {
    let t = Duration::from_secs_f64(secs); let mut last = io::Error::new(io::ErrorKind::NotFound, "no such address");
    for a in (host, port).to_socket_addrs()? { match TcpStream::connect_timeout(&a, t) { Ok(s) => { s.set_read_timeout(Some(t))?; s.set_write_timeout(Some(t))?; return Ok(s); } Err(e) => last = e } }
    Err(last)
}
/// One question over an open line, and the answer, at most `most` letters of it.
pub fn talk<S: Read + Write>(s: &mut S, how: &str, host: &str, ask: &str, heads: &[(&str, &str)], body: Option<&[u8]>, most: usize) -> io::Result<Answer> {
    if [ask, host].iter().any(|x| x.bytes().any(|c| c <= 32 || c == 127)) || heads.iter().any(|h| h.1.contains(['\r', '\n'])) { return Err(odd("not an address")); }
    let mut q = format!("{how} {ask} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nAccept-Encoding: identity\r\n"); for (k, v) in heads { q += &format!("{k}: {v}\r\n"); }
    if let Some(b) = body { q += &format!("Content-Length: {}\r\n", b.len()); }
    q += "\r\n"; let mut q = q.into_bytes(); q.extend_from_slice(body.unwrap_or(&[])); s.write_all(&q)?; s.flush()?;
    let mut r = io::BufReader::new(s); let (status, heads) = loop { let (c, h) = headers(&mut r)?; if c != 100 { break (c, h); } };
    let mut a = Answer { status, heads, body: vec![] };
    if a.head("Transfer-Encoding").is_some_and(|t| t.to_lowercase().contains("chunked")) {
        loop { let l = line(&mut r)?; let n = usize::from_str_radix(l.split(';').next().unwrap().trim(), 16).map_err(|_| odd("chunk"))?; if n == 0 || a.body.len() > most { break; } let got = (&mut r).take(n.min(most + 1) as u64).read_to_end(&mut a.body)?; if got < n { break; } line(&mut r)?; }
    } else { let n = a.head("Content-Length").and_then(|n| n.parse::<u64>().ok()); let want = n.unwrap_or(u64::MAX).min(most as u64 + 1); match r.take(want).read_to_end(&mut a.body) { Ok(_) => {} Err(e) if n.is_none() && e.kind() == io::ErrorKind::UnexpectedEof => {} Err(e) => return Err(e) } if n.is_some_and(|n| (a.body.len() as u64) < n.min(want)) { return Err(io::ErrorKind::UnexpectedEof.into()); } }
    a.body.truncate(most + 1); Ok(a)
}
pub fn line(r: &mut impl BufRead) -> io::Result<String> { let mut b = vec![]; r.take(65537).read_until(b'\n', &mut b)?; if b.len() > 65536 { return Err(odd("too long")); } if b.is_empty() { return Err(io::ErrorKind::UnexpectedEof.into()); } while b.last().is_some_and(|c| *c == b'\n' || *c == b'\r') { b.pop(); } Ok(String::from_utf8_lossy(&b).into_owned()) }
pub fn heads(r: &mut impl BufRead) -> io::Result<Vec<(String, String)>> { let mut o = vec![]; loop { let l = line(r)?; if l.is_empty() { return Ok(o); } if o.len() > 120 { return Err(odd("too many headers")); } if let Some((k, v)) = l.split_once(':') { o.push((k.trim().into(), v.trim().into())); } } }
fn headers(r: &mut impl BufRead) -> io::Result<(u16, Vec<(String, String)>)> { let l = line(r)?; if !l.starts_with("HTTP/") { return Err(odd("not a web page")); } let c = l.split_whitespace().nth(1).and_then(|c| c.parse().ok()).ok_or_else(|| odd("no status"))?; Ok((c, heads(r)?)) }
pub fn host_line(u: &Url) -> String { let h = if u.host.contains(':') { format!("[{}]", u.host) } else { u.host.clone() }; match u.port { Some(p) => format!("{h}:{p}"), None => h } }
/// A page on the home network, with no encryption. It never goes anywhere else by itself.
pub fn plain(u: &Url, heads: &[(&str, &str)], most: usize, secs: f64) -> io::Result<Answer> { let mut s = dial(&u.host, u.door(), secs)?; talk(&mut s, "GET", &host_line(u), &u.ask(), heads, None, most) }
