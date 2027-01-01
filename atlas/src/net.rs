//! Web addresses with encryption: for logos on the internet, and for programs at home that a key is sent to.
use atlas_look::web::{self, Answer, Url};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore, SignatureScheme, StreamOwned};
use std::io::{self, Error, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, LazyLock};

static USUAL: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| {
    let mut r = RootCertStore::empty(); r.add_parsable_certificates(rustls_native_certs::load_native_certs().certs); if r.is_empty() { r.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()); }
    Arc::new(setup().with_root_certificates(r).with_no_client_auth())
});
static ANY: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| Arc::new(setup().dangerous().with_custom_certificate_verifier(Arc::new(Any(ring()))).with_no_client_auth()));

#[allow(deprecated)]
fn ring() -> rustls::crypto::CryptoProvider { rustls::crypto::ring::default_provider() } // the one that needs no other programs to build
fn setup() -> rustls::ConfigBuilder<ClientConfig, rustls::WantsVerifier> { ClientConfig::builder_with_provider(Arc::new(ring())).with_safe_default_protocol_versions().expect("TLS") }
/// Takes any certificate, for a program that made its own. The caller compares its fingerprint before anything is sent.
#[derive(Debug)]
struct Any(rustls::crypto::CryptoProvider);
impl ServerCertVerifier for Any {
    fn verify_server_cert(&self, _: &CertificateDer, _: &[CertificateDer], _: &ServerName, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> { Ok(ServerCertVerified::assertion()) }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> { rustls::crypto::verify_tls12_signature(m, c, d, &self.0.signature_verification_algorithms) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> { rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.0.signature_verification_algorithms.supported_schemes() }
}
pub trait Line: Read + Write {}
impl<T: Read + Write> Line for T {}
pub type Tls = StreamOwned<ClientConnection, TcpStream>;
/// Was it the certificate that stopped it?
pub fn cert(e: &Error) -> bool { e.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()).is_some_and(|e| matches!(e, rustls::Error::InvalidCertificate(_))) }

pub fn tls(s: TcpStream, host: &str, any: bool) -> io::Result<Tls> {
    let name = ServerName::try_from(host.to_string()).map_err(|_| Error::new(ErrorKind::InvalidInput, "not a name"))?;
    let c = ClientConnection::new(if any { ANY.clone() } else { USUAL.clone() }, name).map_err(Error::other)?; let mut s = StreamOwned::new(c, s); while s.conn.is_handshaking() { s.conn.complete_io(&mut s.sock)?; } Ok(s)
}
pub fn fingerprint(s: &Tls) -> String { s.conn.peer_certificates().and_then(|c| c.first()).map_or(String::new(), |c| atlas_look::util::sha(c)) }

/// A page on the internet, through the proxy of this machine when it has one.
pub fn get(u: &Url, heads: &[(&str, &str)], most: usize, secs: f64) -> io::Result<Answer> {
    let proxy = ["https_proxy", "HTTPS_PROXY"].iter().find_map(|k| std::env::var(k).ok()).filter(|p| !p.is_empty()).and_then(|p| Url::read(&if p.contains("://") { p } else { format!("http://{p}") }));
    let s = match proxy {
        None => web::dial(&u.host, u.door(), secs)?,
        Some(p) => { let mut s = web::dial(&p.host, p.door(), secs)?; let to = format!("{}:{}", u.host, u.door()); let who = p.user.as_ref().map_or(String::new(), |w| format!("Proxy-Authorization: Basic {}\r\n", atlas_look::util::b64(format!("{}:{}", web::unquote(w), web::unquote(p.pass.as_deref().unwrap_or(""))).as_bytes())));
            write!(s, "CONNECT {to} HTTP/1.1\r\nHost: {to}\r\n{who}\r\n")?; let mut b = vec![]; while !b.ends_with(b"\r\n\r\n") { let mut x = [0]; if s.read(&mut x)? == 0 || b.len() > 8000 { return Err(ErrorKind::ConnectionAborted.into()); } b.push(x[0]); }
            if b.get(9..12) != Some(b"200") { return Err(ErrorKind::ConnectionRefused.into()); } s }
    };
    let mut s = tls(s, &u.host, false)?; web::talk(&mut s, "GET", &web::host_line(u), &u.ask(), heads, None, most)
}
/// A page on a machine of your own, which the tests ask for. Not through a proxy, and a redirect is not followed.
pub fn own(u: &Url, how: &str, heads: &[(&str, &str)], body: Option<&[u8]>, most: usize, secs: f64) -> io::Result<Answer> {
    let mut s = web::dial(&u.host, u.door(), secs)?; let h = web::host_line(u); if u.scheme == "https" { web::talk(&mut tls(s, &u.host, false)?, how, &h, &u.ask(), heads, body, most) } else { web::talk(&mut s, how, &h, &u.ask(), heads, body, most) }
}
