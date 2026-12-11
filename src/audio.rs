// No `crate::` imports: examples/audio_check.rs includes this file via #[path].
use anyhow::{Result, bail};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use std::{
    f64::consts::TAU,
    fs::File,
    io::Write,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Audio {
    _sink: MixerDeviceSink,
    player: Player,
    pub loaded: Option<PathBuf>,
    ended: bool,
}

impl Audio {
    pub fn new() -> Result<Audio> {
        #[allow(unused_mut)]
        let mut sink = DeviceSinkBuilder::open_default_sink()?;
        sink.log_on_drop(false);
        #[allow(unused_mut)]
        let mut host = format!("{:?}", rodio::cpal::default_host().id());
        #[cfg(target_os = "linux")]
        {
            use rodio::cpal::{self, HostId, traits::HostTrait};
            if cpal::default_host().id() != HostId::PulseAudio {
                // Retry Pulse once; on any failure keep the default sink.
                let pulse = cpal::host_from_id(HostId::PulseAudio)
                    .ok()
                    .and_then(|h| h.default_output_device())
                    .and_then(|d| DeviceSinkBuilder::from_device(d).ok())
                    .and_then(|b| b.open_stream().ok());
                if let Some(mut s) = pulse {
                    s.log_on_drop(false);
                    sink = s;
                    host = "PulseAudio (retry)".into();
                }
            }
        }
        log::info!("audio host: {host}");
        let player = Player::connect_new(sink.mixer());
        Ok(Audio {
            _sink: sink,
            player,
            loaded: None,
            ended: false,
        })
    }

    pub fn load(&mut self, path: &Path, play: bool) -> Result<()> {
        self.player.clear();
        self.ended = false;
        self.loaded = None;
        if !std::fs::metadata(path)?.is_file() {
            bail!("not a regular file: {}", path.display());
        }
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        let dec = catch_unwind(AssertUnwindSafe(|| {
            let mut b = Decoder::builder().with_data(file).with_byte_len(len);
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                b = b.with_hint(ext);
            }
            b.build()
        }))
        .map_err(|_| anyhow::anyhow!("decoder panicked on {}", path.display()))??;
        self.player.append(dec);
        if play {
            self.player.play();
        } else {
            self.player.pause();
        }
        self.loaded = Some(path.to_path_buf());
        Ok(())
    }

    pub fn play(&self) {
        self.player.play();
    }
    pub fn pause(&self) {
        self.player.pause();
    }
    pub fn is_paused(&self) -> bool {
        self.player.is_paused()
    }
    pub fn set_volume(&self, v: f32) {
        self.player.set_volume(v.clamp(0.0, 1.0));
    }
    pub fn position(&self) -> Duration {
        self.player.get_pos()
    }
    pub fn is_ended(&self) -> bool {
        self.ended
    }

    /// True once, when the loaded track has finished playing.
    pub fn poll_ended(&mut self) -> bool {
        if self.loaded.is_some() && !self.ended && self.player.empty() {
            self.ended = true;
            self.player.pause();
            return true;
        }
        false
    }

    pub fn seek(&mut self, pos: Duration) -> Result<()> {
        if self.ended
            && let Some(p) = self.loaded.clone()
        {
            self.load(&p, false)?;
        }
        self.player
            .try_seek(pos)
            .map_err(|e| anyhow::anyhow!("seek failed: {e}"))
    }
}

/// Mono 16-bit WAV; pitch steps up every 5 s so seeks are audible.
#[allow(dead_code)] // test/example helper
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
