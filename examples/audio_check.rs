// Headless audio check; filled in by step 3.
#[path = "../src/audio.rs"]
#[allow(dead_code)]
mod audio;

fn main() {
    let p = std::env::temp_dir().join("mp001-check.wav");
    audio::write_sine(&p, 1).expect("write wav");
    println!("wrote {}", p.display());
}
