//! Turns a [`Preset`] into a PipeWire `filter-chain` graph and hosts it
//! in-process.
//!
//! This is the same mechanism EasyEffects uses: instead of spawning a helper
//! process, we ask our own PipeWire context to load
//! `libpipewire-module-filter-chain`, which then exports two virtual nodes —
//! an `Audio/Sink` applications can play into and an `Audio/Source` that other
//! applications can record from.

use std::ffi::CString;

use pipewire_sys as sys;
use sonora_core::{
    ExtraEffect, ExtraKind, Preset, SINK_LABEL, SINK_NODE, SOURCE_LABEL, SOURCE_NODE,
};

/// Build the module argument string.
///
/// The graph is written out as explicit left/right chains. Duplicating the mono
/// nodes ourselves (instead of letting `filter-chain` duplicate an implicit
/// graph) is what makes stereo LV2 modules — compressor, limiter, reverb — fit
/// in the middle of the chain.
pub fn build_args(preset: &Preset) -> String {
    build_args_with(preset, calf_available(), lsp_available())
}

fn build_args_with(preset: &Preset, calf: bool, lsp: bool) -> String {
    let mut graph = Graph::default();

    // Pre-amp: always present so the link chain is non-empty even when the user
    // disables every band.
    graph.mono(
        "preamp",
        "In",
        "Out",
        |name, _| {
            format!(
                r#"{{ type = builtin name = "{name}" label = "linear" control = {{ "Mult" = {:.6} "Add" = 0.0 }} }}"#,
                Preset::db_to_linear(preset.preamp_db)
            )
        },
    );

    for (index, band) in preset.bands.iter().enumerate() {
        if !band.enabled {
            continue;
        }
        let control = if band.kind.supports_gain() {
            format!(
                r#"{{ "Freq" = {:.2} "Q" = {:.4} "Gain" = {:.2} }}"#,
                band.freq, band.q, band.gain_db
            )
        } else {
            format!(r#"{{ "Freq" = {:.2} "Q" = {:.4} }}"#, band.freq, band.q)
        };
        graph.mono(&format!("eq{index}"), "In", "Out", |name, _| {
            format!(
                r#"{{ type = builtin name = "{name}" label = "{}" control = {control} }}"#,
                band.kind.pipewire_label()
            )
        });
    }

    // Preset brick-wall limiter between the equalizer and user-added modules.
    // Calf's Limiter is a stereo LV2 plugin; without the bundle the node is
    // skipped and the rest of the chain still loads.
    if limiter_is_active_with(preset, calf) {
        // The preset exposes only threshold and release; keep Calf's default
        // 5 ms look-ahead for the stereo limiter.
        const LOOKAHEAD_MS: f32 = 5.0;
        graph.stereo("limiter", |name| {
            format!(
                r#"{{ type = lv2 name = "{name}" plugin = "http://calf.sourceforge.net/plugins/Limiter" control = {{ "limit" = {:.6} "attack" = {:.2} "release" = {:.2} }} }}"#,
                db_to_unit(preset.limiter.threshold_db, 0.0625, 1.0),
                LOOKAHEAD_MS,
                preset.limiter.release_ms.clamp(1.0, 1000.0)
            )
        });
    }

    // User-added modules, in the order they were added.
    for extra in &preset.extras {
        if !extra_is_active_with(extra, calf, lsp) {
            continue;
        }
        let base = format!("extra{}", extra.id);
        match extra.kind {
            ExtraKind::Gain => graph.mono(&base, "In", "Out", |name, _| {
                format!(
                    r#"{{ type = builtin name = "{name}" label = "linear" control = {{ "Mult" = {:.6} "Add" = 0.0 }} }}"#,
                    Preset::db_to_linear(extra.gain_db)
                )
            }),
            ExtraKind::Convolver => {
                let Some(ir) = usable_ir(extra) else {
                    continue;
                };
                let gain = Preset::db_to_linear(extra.gain_db) * extra.ir_norm;
                graph.mono(&base, "In", "Out", |name, side| {
                    format!(
                        r#"{{ type = builtin name = "{name}" label = "convolver" config = {{ filename = "{}" gain = {gain:.4} channel = {side} }} }}"#,
                        escape_prop(ir)
                    )
                });
            }
            ExtraKind::NoiseGate => {
                let open = db_to_unit(extra.threshold_db, 0.000016, 1.0);
                graph.mono_lv2(&base, "http://lsp-plug.in/plugins/lv2/gate_mono", |name| {
                    format!(
                        r#"{{ type = lv2 name = "{name}" plugin = "http://lsp-plug.in/plugins/lv2/gate_mono" control = {{ "gt" = {open:.6} "ht" = {:.6} "at" = {:.2} "rt" = {:.2} "hold" = 100.0 }} }}"#,
                        open * 0.7,
                        extra.attack_ms.clamp(0.1, 2000.0),
                        extra.release_ms.clamp(0.1, 5000.0)
                    )
                });
            }
            ExtraKind::DcBlock => graph.mono(&base, "In 1", "Out 1", |name, _| {
                format!(r#"{{ type = builtin name = "{name}" label = "dcblock" }}"#)
            }),
            ExtraKind::Compressor => {
                graph.stereo(&base, |name| {
                    format!(
                        r#"{{ type = lv2 name = "{name}" plugin = "http://calf.sourceforge.net/plugins/Compressor" control = {{ "threshold" = {:.6} "ratio" = {:.3} "attack" = {:.2} "release" = {:.2} "mix" = 1.0 }} }}"#,
                        db_to_unit(extra.threshold_db, 0.000976563, 1.0),
                        extra.ratio.clamp(1.0, 20.0),
                        extra.attack_ms.clamp(0.01, 2000.0),
                        extra.release_ms.clamp(0.01, 2000.0)
                    )
                });
            }
            ExtraKind::Limiter => {
                graph.stereo(&base, |name| {
                    format!(
                        r#"{{ type = lv2 name = "{name}" plugin = "http://calf.sourceforge.net/plugins/Limiter" control = {{ "limit" = {:.6} "attack" = {:.2} "release" = {:.2} }} }}"#,
                        db_to_unit(extra.threshold_db, 0.0625, 1.0),
                        extra.attack_ms.clamp(0.1, 10.0),
                        extra.release_ms.clamp(1.0, 1000.0)
                    )
                });
            }
            ExtraKind::Reverb => {
                graph.stereo(&base, |name| {
                    format!(
                        r#"{{ type = lv2 name = "{name}" plugin = "http://calf.sourceforge.net/plugins/Reverb" control = {{ "decay_time" = {:.3} "room_size" = {:.3} "amount" = {:.3} "dry" = {:.3} }} }}"#,
                        extra.decay_s.clamp(0.4, 15.0),
                        extra.room_size.clamp(0.0, 5.0),
                        extra.mix.clamp(0.0, 1.0),
                        (1.0 - extra.mix).clamp(0.0, 1.0)
                    )
                });
            }
        }
    }

    // Output gain.
    graph.mono("gain", "In", "Out", |name, _| {
        format!(
            r#"{{ type = builtin name = "{name}" label = "linear" control = {{ "Mult" = {:.6} "Add" = 0.0 }} }}"#,
            Preset::db_to_linear(preset.output_gain_db)
        )
    });

    format!(
        r#"{{ node.description = "Sonora Effects"
            filter.graph = {{
                nodes = [ {} ]
                links = [ {} ]
                inputs = [ {} ]
                outputs = [ {} ]
            }}
            audio.channels = 2
            audio.position = [ FL FR ]
            capture.props = {{
                node.name = "{SINK_NODE}"
                node.description = "{SINK_LABEL}"
                media.class = "Audio/Sink"
            }}
            playback.props = {{
                node.name = "{SOURCE_NODE}"
                node.description = "{SOURCE_LABEL}"
                media.class = "Audio/Source"
                node.virtual = true
            }}
        }}"#,
        graph.nodes.join(" "),
        graph.links.join(" "),
        graph.inputs(),
        graph.outputs()
    )
}

/// The left/right chains being assembled.
#[derive(Default)]
struct Graph {
    nodes: Vec<String>,
    links: Vec<String>,
    left: Option<String>,
    right: Option<String>,
    left_in: Option<String>,
    right_in: Option<String>,
}

impl Graph {
    /// Add a module once per channel. `ports` are the module's input and output
    /// port names; `make` gets the node name and channel index.
    fn mono(
        &mut self,
        base: &str,
        in_port: &str,
        out_port: &str,
        make: impl Fn(&str, usize) -> String,
    ) {
        for (side, suffix) in ["l", "r"].into_iter().enumerate() {
            let name = format!("{base}_{suffix}");
            self.nodes.push(make(&name, side));
            self.advance(
                side,
                format!("{name}:{in_port}"),
                format!("{name}:{out_port}"),
            );
        }
    }

    /// Add one mono LV2 module per channel (LSP plugins use `in`/`out`).
    fn mono_lv2(&mut self, base: &str, _plugin: &str, make: impl Fn(&str) -> String) {
        for (side, suffix) in ["l", "r"].into_iter().enumerate() {
            let name = format!("{base}_{suffix}");
            self.nodes.push(make(&name));
            self.advance(side, format!("{name}:in"), format!("{name}:out"));
        }
    }

    /// Add one stereo module (an LV2 plugin with `in_l`/`in_r` ports).
    fn stereo(&mut self, base: &str, make: impl Fn(&str) -> String) {
        self.nodes.push(make(base));
        self.advance(0, format!("{base}:in_l"), format!("{base}:out_l"));
        self.advance(1, format!("{base}:in_r"), format!("{base}:out_r"));
    }

    fn advance(&mut self, side: usize, input: String, output: String) {
        let tail = if side == 0 {
            &mut self.left
        } else {
            &mut self.right
        };
        match tail.take() {
            Some(previous) => self
                .links
                .push(format!(r#"{{ output = "{previous}" input = "{input}" }}"#)),
            None => {
                if side == 0 {
                    self.left_in = Some(input);
                } else {
                    self.right_in = Some(input);
                }
            }
        }
        *tail = Some(output);
    }

    fn inputs(&self) -> String {
        format!(
            r#""{}" "{}""#,
            self.left_in.as_deref().unwrap_or_default(),
            self.right_in.as_deref().unwrap_or_default()
        )
    }

    fn outputs(&self) -> String {
        format!(
            r#""{}" "{}""#,
            self.left.as_deref().unwrap_or_default(),
            self.right.as_deref().unwrap_or_default()
        )
    }
}

fn usable_ir(extra: &ExtraEffect) -> Option<&str> {
    let ir = extra
        .ir
        .as_deref()
        .map(str::trim)
        .filter(|ir| !ir.is_empty())?;
    // A deleted or stale impulse must not take down every other module in the
    // chain, so treat it like an empty slot.
    std::path::Path::new(ir).is_file().then_some(ir)
}

/// Map a dB value into a plugin's linear gain range.
fn db_to_unit(db: f32, min: f32, max: f32) -> f32 {
    Preset::db_to_linear(db).clamp(min, max)
}

/// Whether the Calf LV2 Limiter plugin bundle is installed.
pub fn limiter_available() -> bool {
    calf_available()
}

/// Whether the preset limiter is inserted into the hosted graph: enabled in
/// the preset and backed by the Calf LV2 Limiter plugin.
pub fn limiter_is_active(preset: &Preset) -> bool {
    limiter_is_active_with(preset, calf_available())
}

fn limiter_is_active_with(preset: &Preset, calf: bool) -> bool {
    preset.limiter.enabled && calf
}

/// Whether an extra module actually runs in the hosted graph. Disabled
/// modules, missing plugin bundles and unreadable impulse responses do not.
pub fn extra_is_active(extra: &ExtraEffect) -> bool {
    extra_is_active_with(extra, calf_available(), lsp_available())
}

fn extra_is_active_with(extra: &ExtraEffect, calf: bool, lsp: bool) -> bool {
    if !extra.enabled {
        return false;
    }
    match extra.kind {
        ExtraKind::Gain | ExtraKind::DcBlock => true,
        ExtraKind::Convolver => usable_ir(extra).is_some(),
        ExtraKind::NoiseGate => lsp,
        ExtraKind::Compressor | ExtraKind::Limiter | ExtraKind::Reverb => calf,
    }
}

/// Whether the Calf LV2 bundle is installed. Without it the LV2 modules are
/// skipped instead of making the whole graph fail to load.
fn calf_available() -> bool {
    bundle_available("calf.lv2")
}

fn lsp_available() -> bool {
    bundle_available("lsp-plugins.lv2")
}

fn bundle_available(bundle: &str) -> bool {
    lv2_dirs()
        .iter()
        .any(|dir| dir.join(bundle).join("manifest.ttl").is_file())
}

fn lv2_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = std::env::var("LV2_PATH")
        .unwrap_or_default()
        .split(':')
        .filter(|entry| !entry.is_empty())
        .map(std::path::PathBuf::from)
        .collect();
    dirs.push("/usr/lib/lv2".into());
    dirs.push("/usr/local/lib/lv2".into());
    dirs.push("/usr/lib64/lv2".into());
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(std::path::PathBuf::from(home).join(".lv2"));
    }
    dirs
}

/// Escape a path so it survives the SPA-props text format used in the module
/// arguments (quoted strings, backslash escapes).
fn escape_prop(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Load the graph into `context`.
///
/// # Safety
/// `context` must be a valid `pw_context` that outlives the returned module.
pub unsafe fn load(
    context: *mut sys::pw_context,
    preset: &Preset,
) -> Result<*mut sys::pw_impl_module, String> {
    let module_name = CString::new("libpipewire-module-filter-chain").unwrap();
    let args = CString::new(build_args(preset)).map_err(|e| e.to_string())?;

    let module = unsafe {
        sys::pw_context_load_module(
            context,
            module_name.as_ptr(),
            args.as_ptr(),
            std::ptr::null_mut(),
        )
    };

    if module.is_null() {
        Err("filter-chain module refused to load".into())
    } else {
        Ok(module)
    }
}

/// Destroy a module previously returned by [`load`].
///
/// # Safety
/// `module` must come from [`load`] and be destroyed on the same thread that
/// owns the PipeWire context.
pub unsafe fn unload(module: *mut sys::pw_impl_module) {
    if !module.is_null() {
        unsafe { sys::pw_impl_module_destroy(module) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_contain_the_virtual_devices() {
        let args = build_args(&Preset::default());
        assert!(args.contains(SINK_NODE));
        assert!(args.contains(SOURCE_NODE));
        assert!(args.contains("bq_peaking"));
        assert!(args.contains("label = \"linear\""));
        assert!(args.contains(r#"inputs = [ "preamp_l:In" "preamp_r:In" ]"#));
        assert!(args.contains(r#"outputs = [ "gain_l:Out" "gain_r:Out" ]"#));
    }

    #[test]
    fn added_modules_are_rendered_in_order() {
        let kernel = std::env::temp_dir().join("sonora my ir.wav");
        std::fs::write(&kernel, b"RIFF").unwrap();
        let kernel = kernel.to_string_lossy().into_owned();
        let mut preset = Preset::default();
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(1, ExtraKind::Gain));
        preset.extras.push(sonora_core::ExtraEffect {
            ir: Some(kernel.clone()),
            ..sonora_core::ExtraEffect::new(2, ExtraKind::Convolver)
        });
        let args = build_args(&preset);
        assert!(args.contains(r#"name = "extra1_l" label = "linear""#));
        assert!(args.contains(r#"name = "extra1_r" label = "linear""#));
        assert!(args.contains(r#"name = "extra2_l" label = "convolver""#));
        assert!(args.contains(r#"name = "extra2_r" label = "convolver""#));
        assert!(args.contains(&format!(r#"filename = "{kernel}""#)));
        assert!(args.contains("channel = 0"));
        assert!(args.contains("channel = 1"));
        assert!(args.contains(r#"{ output = "extra1_l:Out" input = "extra2_l:In" }"#));
        assert!(args.contains(r#"{ output = "extra2_r:Out" input = "gain_r:In" }"#));
        let _ = std::fs::remove_file(kernel);
    }

    #[test]
    fn convolver_with_a_missing_impulse_is_skipped() {
        let mut preset = Preset::default();
        let mut extra = sonora_core::ExtraEffect::new(4, ExtraKind::Convolver);
        extra.ir = Some("/nonexistent/kernel.wav".into());
        preset.extras.push(extra);
        let args = build_args(&preset);
        assert!(!args.contains("convolver"));
        assert!(!args.contains("extra4"));
    }

    #[test]
    fn convolver_without_an_impulse_is_skipped() {
        let mut preset = Preset::default();
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(3, ExtraKind::Convolver));
        let args = build_args(&preset);
        assert!(!args.contains("convolver"));
        assert!(!args.contains("extra3"));
    }

    #[test]
    fn gate_and_dc_block_use_their_own_port_names() {
        let mut preset = Preset::default();
        preset.limiter.enabled = false;
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(5, ExtraKind::NoiseGate));
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(6, ExtraKind::DcBlock));
        let args = build_args_with(&preset, true, true);
        assert!(args.contains("gate_mono"));
        assert!(args.contains(r#"label = "dcblock""#));
        assert!(args.contains(r#"{ output = "extra5_r:out" input = "extra6_r:In 1" }"#));
        assert!(args.contains(r#"{ output = "extra6_l:Out 1" input = "gain_l:In" }"#));
    }

    #[test]
    fn lv2_modules_are_rendered_when_the_bundle_exists() {
        let mut preset = Preset::default();
        preset.limiter.enabled = false;
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(7, ExtraKind::Compressor));
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(8, ExtraKind::Reverb));
        let args = build_args(&preset);
        if calf_available() {
            assert!(args.contains("http://calf.sourceforge.net/plugins/Compressor"));
            assert!(args.contains("http://calf.sourceforge.net/plugins/Reverb"));
            assert!(args.contains(r#"{ output = "extra7:out_l" input = "extra8:in_l" }"#));
            assert!(args.contains(r#"{ output = "extra7:out_r" input = "extra8:in_r" }"#));
            assert!(args.contains(r#"{ output = "extra8:out_r" input = "gain_r:In" }"#));
        } else {
            assert!(!args.contains("http://calf.sourceforge.net/plugins/"));
        }
    }

    #[test]
    fn disabled_bands_are_dropped() {
        let mut preset = Preset::default();
        preset.limiter.enabled = false;
        for band in &mut preset.bands {
            band.enabled = false;
        }
        let args = build_args_with(&preset, true, true);
        assert!(!args.contains("bq_peaking"));
        assert!(args.contains(r#"{ output = "preamp_l:Out" input = "gain_l:In" }"#));
    }

    #[test]
    fn preset_limiter_runs_between_equalizer_and_extras() {
        let mut preset = Preset::default();
        preset.limiter.threshold_db = -6.0;
        preset.limiter.release_ms = 250.0;
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(1, ExtraKind::Gain));
        let args = build_args_with(&preset, true, true);
        let limit = db_to_unit(-6.0, 0.0625, 1.0);
        assert!(args.contains(&format!(
            r#"{{ type = lv2 name = "limiter" plugin = "http://calf.sourceforge.net/plugins/Limiter" control = {{ "limit" = {limit:.6} "attack" = 5.00 "release" = 250.00 }} }}"#
        )));
        assert!(args.contains(r#"{ output = "eq9_l:Out" input = "limiter:in_l" }"#));
        assert!(args.contains(r#"{ output = "eq9_r:Out" input = "limiter:in_r" }"#));
        assert!(args.contains(r#"{ output = "limiter:out_l" input = "extra1_l:In" }"#));
        assert!(args.contains(r#"{ output = "extra1_r:Out" input = "gain_r:In" }"#));
    }

    #[test]
    fn preset_limiter_controls_are_clamped() {
        let mut preset = Preset::default();
        preset.limiter.threshold_db = -120.0;
        preset.limiter.release_ms = 0.1;
        let low = build_args_with(&preset, true, false);
        assert!(low.contains(r#""limit" = 0.062500 "attack" = 5.00 "release" = 1.00"#));

        preset.limiter.threshold_db = 0.0;
        preset.limiter.release_ms = 5000.0;
        let high = build_args_with(&preset, true, false);
        assert!(high.contains(r#""limit" = 1.000000 "attack" = 5.00 "release" = 1000.00"#));
    }

    #[test]
    fn disabled_limiter_is_dropped() {
        let mut preset = Preset::default();
        preset.limiter.enabled = false;
        let args = build_args_with(&preset, true, true);
        assert!(!args.contains("plugins/Limiter"));
        assert!(args.contains(r#"{ output = "eq9_l:Out" input = "gain_l:In" }"#));
        assert!(!limiter_is_active(&preset));
    }

    #[test]
    fn missing_calf_bundle_skips_limiter_and_calf_extras() {
        let mut preset = Preset::default();
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(1, ExtraKind::Gain));
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(2, ExtraKind::Compressor));
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(3, ExtraKind::Limiter));
        preset
            .extras
            .push(sonora_core::ExtraEffect::new(4, ExtraKind::Reverb));
        let args = build_args_with(&preset, false, false);
        assert!(!args.contains("plugins/Limiter"));
        assert!(!args.contains("plugins/Compressor"));
        assert!(!args.contains("plugins/Reverb"));
        assert!(args.contains(r#"name = "extra1_l" label = "linear""#));
        assert!(args.contains(r#"{ output = "eq9_l:Out" input = "extra1_l:In" }"#));
        assert!(args.contains(r#"{ output = "extra1_l:Out" input = "gain_l:In" }"#));
        assert!(!extra_is_active_with(
            &sonora_core::ExtraEffect::new(1, ExtraKind::Compressor),
            false,
            false
        ));
    }

    #[test]
    fn disabled_and_incomplete_extras_are_not_active() {
        let mut disabled = sonora_core::ExtraEffect::new(1, ExtraKind::Gain);
        disabled.enabled = false;
        assert!(!extra_is_active_with(&disabled, true, true));

        let convolver = sonora_core::ExtraEffect::new(2, ExtraKind::Convolver);
        assert!(!extra_is_active_with(&convolver, true, true));

        let gate = sonora_core::ExtraEffect::new(3, ExtraKind::NoiseGate);
        assert!(extra_is_active_with(&gate, false, true));
        assert!(!extra_is_active_with(&gate, true, false));

        assert!(limiter_is_active_with(&Preset::default(), true));
        assert!(!limiter_is_active_with(&Preset::default(), false));

        let mut with_ir = convolver.clone();
        let kernel = std::env::temp_dir().join("sonora-extra-active-ir.wav");
        std::fs::write(&kernel, b"RIFF").unwrap();
        with_ir.ir = Some(kernel.to_string_lossy().into_owned());
        assert!(extra_is_active_with(&with_ir, false, false));
        let _ = std::fs::remove_file(kernel);
    }
}
