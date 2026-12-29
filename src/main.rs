mod classify;
mod detection;
mod languages;
mod scan;

fn main() {
    println!("loc {}", env!("CARGO_PKG_VERSION"));
}
