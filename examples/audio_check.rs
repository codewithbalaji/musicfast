// Headless audio check: `cargo run --example audio_check [files...]`.
#[path = "../src/audio.rs"]
#[allow(dead_code)]
mod audio;

use audio::Audio;
use std::{path::PathBuf, thread::sleep, time::Duration};

fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s)
}

fn near(a: &Audio, want: f64, tol: f64, what: &str) -> Result<(), String> {
    let got = a.position().as_secs_f64();
    println!("  {what}: position {got:.2}s (want {want:.1}±{tol})");
    if (got - want).abs() <= tol {
        Ok(())
    } else {
        Err(format!("{what}: {got:.2}s"))
    }
}

fn check(a: &mut Audio, f: &std::path::Path, dur: f64) -> Result<(), String> {
    let e = |x: anyhow::Error| x.to_string();
    a.load(f, true).map_err(e)?;
    sleep(secs(1.5));
    let p = a.position().as_secs_f64();
    println!("  play: position {p:.2}s");
    if p < 1.0 {
        return Err(format!("play: position {p:.2}s < 1s"));
    }
    a.seek(secs(20f64.min(dur - 5.0))).map_err(e)?;
    sleep(secs(0.3));
    near(a, 20f64.min(dur - 5.0), 1.0, "seek forward")?;
    a.seek(secs(5.0)).map_err(e)?;
    sleep(secs(0.3));
    near(a, 5.0, 1.0, "seek back")?;
    a.load(f, false).map_err(e)?;
    a.seek(secs(10.0)).map_err(e)?;
    sleep(secs(0.3));
    near(a, 10.0, 1.0, "paused seek")?;
    if !a.is_paused() {
        return Err("paused seek resumed playback".into());
    }
    a.play();
    sleep(secs(1.0));
    near(a, 11.0, 1.0, "play after paused seek")?;
    a.seek(secs(dur - 1.0)).map_err(e)?;
    sleep(secs(2.0));
    let (first, second) = (a.poll_ended(), a.poll_ended());
    println!("  end: poll_ended {first} then {second}");
    if !(first && !second && a.is_ended()) {
        return Err("end latch wrong".into());
    }
    Ok(())
}

fn main() {
    let mut files: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if files.is_empty() {
        let p = std::env::temp_dir().join("mp001-check.wav");
        audio::write_sine(&p, 30).expect("write wav");
        files.push(p);
    }
    let mut a = match Audio::new() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("FAIL: no audio output: {e}");
            std::process::exit(1);
        }
    };
    a.set_volume(0.05);
    let mut bad = false;
    for f in &files {
        println!("{}", f.display());
        use lofty::file::AudioFile;
        let dur = lofty::read_from_path(f)
            .map(|t| t.properties().duration().as_secs_f64())
            .unwrap_or(0.0);
        if dur < 12.0 {
            bad = true;
            println!(
                "FAIL {}: unknown/short duration ({dur:.1}s, need >= 12s)",
                f.display()
            );
            continue;
        }
        match check(&mut a, f, dur) {
            Ok(()) => println!("PASS {}", f.display()),
            Err(m) => {
                bad = true;
                println!("FAIL {}: {m}", f.display());
            }
        }
    }
    std::process::exit(bad as i32);
}
