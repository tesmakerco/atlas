fn main() { let w: Vec<String> = std::env::args().skip(1).collect(); std::process::exit(atlas::serve::command(atlas::core::Atlas::usual(), &w)) }
