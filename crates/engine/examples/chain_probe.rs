//! Loads the real filter-chain graph for five seconds so it can be inspected
//! from another terminal:
//!
//! ```sh
//! cargo run -p sonora-engine --example chain_probe
//! pw-cli ls Node | grep -A2 sonora
//! ```

use std::time::Duration;

use pipewire as pw;
use sonora_core::Preset;

fn main() {
    pw::init();

    let main_loop = pw::main_loop::MainLoopBox::new(None).expect("main loop");
    let context = pw::context::ContextBox::new(main_loop.loop_(), None).expect("context");
    let _core = context.connect(None).expect("core");

    let mut preset = Preset::default();
    if let Ok(preamp) = std::env::var("PREAMP") {
        preset.preamp_db = preamp.parse().unwrap_or(0.0);
    }
    if let Ok(spec) = std::env::var("BAND") {
        // "index:gain_db"
        let (i, g) = spec.split_once(':').unwrap_or(("5", "0"));
        if let (Ok(i), Ok(g)) = (i.parse::<usize>(), g.parse::<f32>()) {
            if let Some(band) = preset.bands.get_mut(i) {
                band.gain_db = g;
            }
        }
    }
    println!(
        "--- filter-chain args ---\n{}\n",
        sonora_engine::filterchain::build_args(&preset)
    );

    let module = unsafe { sonora_engine::filterchain::load(context.as_raw_ptr(), &preset) }
        .expect("filter-chain load");
    println!("module loaded at {module:?}");

    let timer = main_loop.loop_().add_timer(|_| std::process::exit(0));
    timer.update_timer(
        Some(Duration::from_secs(
            std::env::var("SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(5),
        )),
        None,
    );
    main_loop.run();
}
