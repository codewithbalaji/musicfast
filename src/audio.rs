// No `crate::` imports: examples/audio_check.rs includes this file via #[path].
use std::{f64::consts::TAU, fs::File, io::Write, path::Path};

/// Mono 16-bit WAV; pitch steps up every 5 s so seeks are audible.
pub fn write_sine(path: &Path, secs: u32) -> std::io::Result<()> {
    let rate = 44_100u32;
    let n = rate * secs;
    let data_len = n * 2;
    let mut f = std::io::BufWriter::new(File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&1u16.to_le_bytes())?; // mono
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for i in 0..n {
        let freq = 220.0 * (1 + i / (rate * 5)) as f64;
        let s = (TAU * freq * i as f64 / rate as f64).sin() * 0.3;
        f.write_all(&((s * i16::MAX as f64) as i16).to_le_bytes())?;
    }
    f.flush()
}
