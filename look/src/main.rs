//! The helper Atlas sends to another machine. It looks, prints what it found as JSON, and leaves nothing behind.
use atlas_look::{peek, probe, util::*};
fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect(); if a.len() == 2 && a[0] == "call" { a = unb64(&a[1]).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); } // one word that no shell can misread
    match a.iter().map(|x| x.as_str()).collect::<Vec<_>>()[..] { ["ok"] => {} ["look"] => println!("{}", probe::look(&serde_json::json!({}))), ["look", arg] => println!("{}", probe::look(&serde_json::from_str(arg).unwrap_or_default())), ["read", folder, file] => println!("{}", peek::read(folder, file)), _ => { eprintln!("atlas-look look '<what to leave closed>', or atlas-look read <folder> <file>"); std::process::exit(2) } }
}
