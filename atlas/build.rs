//! Puts the two small helpers, one for each kind of Linux computer, inside the program. `build.sh` makes them first.
fn main() {
    let out = std::env::var("OUT_DIR").unwrap(); println!("cargo:rerun-if-changed=helpers"); println!("cargo:rerun-if-changed=page"); println!("cargo:rerun-if-changed=known.json");
    for a in ["x86_64", "aarch64"] { let b = std::fs::read(format!("helpers/{a}.gz")).unwrap_or_default(); if b.is_empty() { println!("cargo:warning=No helper for {a}, so other machines of that kind cannot be looked at. Run ./build.sh instead."); } std::fs::write(format!("{out}/{a}.gz"), b).unwrap(); }
}
