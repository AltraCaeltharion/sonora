//! Headless check for the Players/Recorders view: starts the engine, then
//! prints the client streams linked to Sonora and optionally changes one.
//!
//! ```sh
//! XDG_CONFIG_HOME=/tmp/sonora-probe cargo run -p sonora-engine --example streams_probe
//! # in another shell: pw-cat --playback --target sonora.effects.input file.wav
//! ```

use std::thread::sleep;
use std::time::{Duration, Instant};

use sonora_engine::Engine;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::new();
    engine.start()?;

    let warmup = Instant::now();
    while !engine.status().running && warmup.elapsed() < Duration::from_secs(5) {
        sleep(Duration::from_millis(50));
    }

    let set_volume: Option<f32> = std::env::var("SET_VOLUME")
        .ok()
        .and_then(|v| v.parse().ok());
    let seconds: u64 = std::env::var("HOLD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12);
    let mut applied = false;

    for step in 0..seconds {
        sleep(Duration::from_secs(1));
        let streams = engine.streams();
        let meters = engine.meters();
        println!(
            "{step:>2}s {} stream(s) meter L={:.4} R={:.4}",
            streams.len(),
            meters.peak_l,
            meters.peak_r
        );
        for stream in &streams {
            println!(
                "    {:>8} id={} app={:?} title={:?} volume={:.2} muted={}",
                if stream.playback {
                    "player"
                } else {
                    "recorder"
                },
                stream.id,
                stream.app,
                stream.title,
                stream.volume,
                stream.muted
            );
        }
        if !applied {
            if let Some(stream) = streams.first() {
                let mut changed = false;
                if let Some(volume) = set_volume {
                    engine.set_stream_volume(stream.id, volume)?;
                    println!("    set id={} volume={volume}", stream.id);
                    changed = true;
                }
                if std::env::var("SET_MUTE").is_ok() {
                    engine.set_stream_mute(stream.id, true)?;
                    println!("    set id={} muted", stream.id);
                    changed = true;
                }
                applied = changed;
            }
        }
    }

    Ok(())
}
