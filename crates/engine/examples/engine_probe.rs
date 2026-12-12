//! Headless smoke test for the engine: starts the real PipeWire graph, imports a
//! sound, plays it, and reports metering. No GUI.
//!
//! ```sh
//! XDG_CONFIG_HOME=/tmp/sonora-probe cargo run -p sonora-engine --example engine_probe -- /path/to/file.wav
//! ```

use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

use sonora_engine::Engine;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path: PathBuf = std::env::args()
        .nth(1)
        .ok_or("usage: engine_probe <audio file>")?
        .into();

    let engine = Engine::new();
    if std::env::var("HOLD").is_ok() {
        let preamp: f32 = std::env::var("PREAMP")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        let band: f32 = std::env::var("BANDGAIN")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        engine
            .update_preset(|p| {
                p.preamp_db = preamp;
                p.bands[5].gain_db = band;
            })
            .ok();
        engine.start()?;
        let monitor_mode = std::env::var("MONITOR_MODE").unwrap_or_default();
        if !monitor_mode.is_empty() {
            use sonora_core::{MonitorConfig, MonitorMode, ToneShape};
            let mode = match monitor_mode.as_str() {
                "loopback" => MonitorMode::Loopback,
                "tone" => MonitorMode::Tone,
                _ => MonitorMode::Off,
            };
            let shape = match std::env::var("TONE_SHAPE").unwrap_or_default().as_str() {
                "pink" => ToneShape::Pink,
                "white" => ToneShape::White,
                _ => ToneShape::Sine,
            };
            let mut monitor = MonitorConfig {
                mode,
                device: std::env::var("MONITOR_DEVICE")
                    .ok()
                    .filter(|s| !s.is_empty()),
                gain: 0.5,
                shape,
                frequency: std::env::var("TONE_HZ")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(440.0),
            };
            monitor.gain = std::env::var("MONITOR_GAIN")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(monitor.gain);
            engine.set_monitor(monitor.clone())?;
            println!(
                "monitor mode={:?} device={:?} gain={} shape={:?} freq={}",
                monitor.mode, monitor.device, monitor.gain, monitor.shape, monitor.frequency
            );
        }
        println!("holding preset preamp={preamp} band5={band}");
        let delay: u64 = std::env::var("RELOAD_AFTER")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if delay > 0 {
            sleep(Duration::from_secs(delay));
            let hot: f32 = std::env::var("RELOAD_PREAMP")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(preamp);
            engine.update_preset(|p| p.preamp_db = hot)?;
            println!("reloaded at runtime: preamp={hot}");
        }
        if std::env::var("PRINT_METERS").is_ok() {
            for i in 0..24 {
                sleep(Duration::from_millis(250));
                let m = engine.meters();
                println!(
                    "meter {:>4}ms L={:.4} R={:.4}",
                    (i + 1) * 250,
                    m.peak_l,
                    m.peak_r
                );
            }
        } else {
            sleep(Duration::from_secs(6));
        }
        println!("done holding");
        return Ok(());
    }

    let started = Instant::now();
    engine.start()?;
    println!("engine started in {:?}", started.elapsed());

    let warmup = Instant::now();
    while !engine.status().running && warmup.elapsed() < Duration::from_secs(5) {
        sleep(Duration::from_millis(50));
    }
    sleep(Duration::from_millis(400));

    let status = engine.status();
    println!(
        "status: running={} chain_loaded={} rate={} sink={} source={} error={:?}",
        status.running,
        status.chain_loaded,
        status.sample_rate,
        status.sink,
        status.source,
        status.error
    );

    let pad = engine.import(&path)?;
    println!("pad {} \"{}\" {:.2}s", pad.id, pad.name, pad.duration_s);

    fn measure(engine: &Engine, secs: f32) -> (f32, f32) {
        let _ = engine.play(1);
        let mut peak = 0.0f32;
        let mut samples = Vec::new();
        let deadline = Instant::now() + Duration::from_secs_f32(secs);
        while Instant::now() < deadline {
            sleep(Duration::from_millis(25));
            let m = engine.meters();
            let p = m.peak_l.max(m.peak_r);
            peak = peak.max(p);
            samples.push(p);
        }
        let tail = samples[samples.len().saturating_sub(12)..]
            .iter()
            .copied()
            .fold(0.0f32, f32::max);
        (peak, tail)
    }

    fn report(label: &str, engine: &Engine) {
        sleep(Duration::from_millis(600));
        let (peak, tail) = measure(engine, 1.2);
        println!("{label:<26} peak={peak:.4}  steady={tail:.4}");
    }

    report("flat", &engine);
    engine.update_preset(|p| p.preamp_db = -6.0).unwrap();
    report("preamp -6 dB", &engine);
    engine.update_preset(|p| p.preamp_db = 0.0).unwrap();
    report("preamp 0 again", &engine);
    engine.update_preset(|p| p.bands[5].gain_db = 12.0).unwrap();
    report("+12 dB @ 1 kHz", &engine);
    engine.update_preset(|p| p.bands[5].gain_db = 0.0).unwrap();
    report("back to flat", &engine);
    println!(
        "chain_loaded after pushes: {}",
        engine.status().chain_loaded
    );

    engine.remove_pad(pad.id)?;
    println!("done");
    Ok(())
}
