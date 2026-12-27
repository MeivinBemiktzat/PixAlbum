#![allow(clippy::too_many_arguments)]
mod json; mod img; mod face; mod model; mod themes; mod layout; mod texture; mod album; mod plan; mod svg; mod pdf;
#[cfg(windows)] mod gfx; #[cfg(windows)] mod load; #[cfg(windows)] mod engine;
#[cfg(windows)] fn main(){ let a:Vec<String>=std::env::args().skip(1).collect(); println!("{:?}",engine::auto(&a[1..])); }
#[cfg(not(windows))] fn main(){}
