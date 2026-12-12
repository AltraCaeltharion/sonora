//! Plays one soundboard pad for a while so the rendered output can be
//! recorded from `sonora.effects.output` and inspected for dropouts.
//!
//! ```sh
//! XDG_CONFIG_HOME=/tmp/sonora-probe cargo run -p sonora-engine --example pad_probe -- file.wav
//! ```

use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

use sonora_engine::Engine;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path: PathBuf = std::env::args()
        .nth(1)
        .ok_or("usage: pad_probe <audio file>")?
        .into();
    let seconds: u64 = std::env::var("HOLD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);

    let engine = Engine::new();
    engine.start()?;
    let warmup = Instant::now();
    while !engine.status().running && warmup.elapsed() < Duration::from_secs(5) {
        sleep(Duration::from_millis(50));
    }

    let extra = std::env::var("EXTRA").unwrap_or_default();
    if !extra.is_empty() {
        let kind = match extra.as_str() {
            "gain" => sonora_core::ExtraKind::Gain,
            "convolver" => sonora_core::ExtraKind::Convolver,
            "compressor" => sonora_core::ExtraKind::Compressor,
            "limiter" => sonora_core::ExtraKind::Limiter,
            "reverb" => sonora_core::ExtraKind::Reverb,
            "gate" => sonora_core::ExtraKind::NoiseGate,
            "dc" => sonora_core::ExtraKind::DcBlock,
            other => return Err(format!("unknown EXTRA {other}").into()),
        };
        let ir = std::env::var("IR").ok();
        let gain: f32 = std::env::var("GAIN_DB")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        let params: Vec<(&str, f32)> = [
            ("THRESH", "threshold_db"),
            ("RATIO", "ratio"),
            ("ATTACK", "attack_ms"),
            ("RELEASE", "release_ms"),
            ("DECAY", "decay_s"),
            ("ROOM", "room_size"),
            ("MIX", "mix"),
        ]
        .into_iter()
        .filter_map(|(env, key)| {
            std::env::var(env)
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .map(|value| (key, value))
        })
        .collect();
        engine.update_preset(|preset| {
            let mut effect = sonora_core::ExtraEffect {
                gain_db: gain,
                ..sonora_core::ExtraEffect::new(1, kind)
            };
            for (key, value) in &params {
                effect.set_param(key, *value);
            }
            preset.extras.push(effect);
        })?;
        if let Some(ir) = ir {
            engine.set_effect_ir(1, Some(ir.clone()))?;
        }
        println!(
            "extra {:?} gain={gain} ir={:?}",
            kind,
            engine.preset().extras.first().and_then(|e| e.ir.clone())
        );
        sleep(Duration::from_millis(600));
    }
    println!("chain_loaded={}", engine.status().chain_loaded);

    let pad = engine.import(&path)?;
    println!("pad {} \"{}\" {:.2}s", pad.id, pad.name, pad.duration_s);
    sleep(Duration::from_millis(500));
    engine.play(pad.id)?;

    for step in 0..seconds {
        sleep(Duration::from_secs(1));
        let m = engine.meters();
        println!("{step:>2}s peak L={:.4} R={:.4}", m.peak_l, m.peak_r);
    }

    Ok(())
}
