use std::sync::Arc;

use serde::Serialize;
use sonora_core::{
    AudioDevice, AudioStream, EngineStatus, EqBand, ExtraEffect, ExtraKind, Limiter, Meters,
    MonitorConfig, Preset, SoundPad,
};
use sonora_engine::Engine;
use tauri::{Manager, State};

struct AppState {
    engine: Arc<Engine>,
}

/// Everything the UI needs for a full repaint, in one round trip.
#[derive(Serialize)]
struct Snapshot {
    status: EngineStatus,
    preset: Preset,
    pads: Vec<SoundPad>,
    master: f32,
    curve: Vec<f32>,
    monitor: MonitorConfig,
    sinks: Vec<AudioDevice>,
    sources: Vec<AudioDevice>,
    streams: Vec<AudioStream>,
}

impl Snapshot {
    fn build(engine: &Engine, points: usize) -> Self {
        let (sinks, sources) = engine.devices();
        Self {
            status: engine.status(),
            preset: engine.preset(),
            pads: engine.pads(),
            master: engine.master(),
            curve: engine.curve(points),
            monitor: engine.monitor(),
            sinks,
            sources,
            streams: engine.streams(),
        }
    }
}

fn build_snapshot(state: &AppState, points: usize) -> Snapshot {
    Snapshot::build(&state.engine, points)
}

fn to_err(err: sonora_engine::EngineError) -> String {
    err.to_string()
}

const DEFAULT_CURVE_POINTS: usize = 240;

#[tauri::command]
fn snapshot(state: State<'_, AppState>, points: Option<usize>) -> Snapshot {
    build_snapshot(&state, points.unwrap_or(DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_band(state: State<'_, AppState>, index: usize, band: EqBand) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| {
            if let Some(slot) = preset.bands.get_mut(index) {
                *slot = band;
            }
        })
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_preamp(state: State<'_, AppState>, db: f32) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| preset.preamp_db = db.clamp(-24.0, 12.0))
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_output_gain(state: State<'_, AppState>, db: f32) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| preset.output_gain_db = db.clamp(-24.0, 12.0))
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_limiter(state: State<'_, AppState>, limiter: Limiter) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| preset.limiter = limiter)
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_preset_name(state: State<'_, AppState>, name: String) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| preset.name = name)
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_master(state: State<'_, AppState>, value: f32) -> Result<Snapshot, String> {
    state.engine.set_master(value).map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn apply_preset(state: State<'_, AppState>) -> Result<Snapshot, String> {
    state.engine.apply_preset().map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn eq_curve(state: State<'_, AppState>, points: Option<usize>) -> Vec<f32> {
    state.engine.curve(points.unwrap_or(DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn meters(state: State<'_, AppState>) -> Meters {
    state.engine.meters()
}

#[tauri::command]
fn import_sounds(state: State<'_, AppState>, paths: Vec<String>) -> Result<Snapshot, String> {
    for path in paths {
        state
            .engine
            .import(std::path::Path::new(&path))
            .map_err(|e| e.to_string())?;
    }
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn play_pad(state: State<'_, AppState>, id: u64) -> Result<(), String> {
    state.engine.play(id).map_err(to_err)
}

#[tauri::command]
fn stop_all(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.stop_all().map_err(to_err)
}

#[tauri::command]
fn remove_pad(state: State<'_, AppState>, id: u64) -> Result<Snapshot, String> {
    state.engine.remove_pad(id).map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_pad_volume(state: State<'_, AppState>, id: u64, volume: f32) -> Result<Snapshot, String> {
    state.engine.set_pad_volume(id, volume).map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_monitor(state: State<'_, AppState>, monitor: MonitorConfig) -> Result<Snapshot, String> {
    state.engine.set_monitor(monitor).map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn add_effect(state: State<'_, AppState>, kind: ExtraKind) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| {
            let id = preset
                .extras
                .iter()
                .map(|effect| effect.id)
                .max()
                .unwrap_or(0)
                + 1;
            preset.extras.push(ExtraEffect::new(id, kind));
        })
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn remove_effect(state: State<'_, AppState>, id: u64) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| preset.extras.retain(|effect| effect.id != id))
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_effect_enabled(
    state: State<'_, AppState>,
    id: u64,
    enabled: bool,
) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| {
            if let Some(effect) = preset.extras.iter_mut().find(|effect| effect.id == id) {
                effect.enabled = enabled;
            }
        })
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_effect_gain(state: State<'_, AppState>, id: u64, db: f32) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| {
            if let Some(effect) = preset.extras.iter_mut().find(|effect| effect.id == id) {
                effect.gain_db = db.clamp(-24.0, 12.0);
            }
        })
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_effect_param(
    state: State<'_, AppState>,
    id: u64,
    param: String,
    value: f32,
) -> Result<Snapshot, String> {
    state
        .engine
        .update_preset(|preset| {
            if let Some(effect) = preset.extras.iter_mut().find(|effect| effect.id == id) {
                effect.set_param(&param, value);
            }
        })
        .map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_effect_ir(
    state: State<'_, AppState>,
    id: u64,
    path: Option<String>,
) -> Result<Snapshot, String> {
    state.engine.set_effect_ir(id, path).map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn streams(state: State<'_, AppState>) -> Vec<AudioStream> {
    state.engine.streams()
}

#[tauri::command]
fn set_stream_volume(
    state: State<'_, AppState>,
    id: u32,
    volume: f32,
) -> Result<Vec<AudioStream>, String> {
    state.engine.set_stream_volume(id, volume).map_err(to_err)?;
    Ok(state.engine.streams())
}

#[tauri::command]
fn set_stream_mute(
    state: State<'_, AppState>,
    id: u32,
    muted: bool,
) -> Result<Vec<AudioStream>, String> {
    state.engine.set_stream_mute(id, muted).map_err(to_err)?;
    Ok(state.engine.streams())
}

#[tauri::command]
fn set_mic_source(state: State<'_, AppState>, source: Option<String>) -> Result<Snapshot, String> {
    state.engine.set_mic_source(source).map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[tauri::command]
fn set_pad_hotkey(
    state: State<'_, AppState>,
    id: u64,
    hotkey: Option<String>,
) -> Result<Snapshot, String> {
    state.engine.set_pad_hotkey(id, hotkey).map_err(to_err)?;
    Ok(build_snapshot(&state, DEFAULT_CURVE_POINTS))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let engine = Arc::new(Engine::new());
            if let Err(err) = engine.start() {
                log::error!("audio engine failed to start: {err}");
            }
            app.manage(AppState { engine });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            set_band,
            set_preamp,
            set_output_gain,
            set_limiter,
            set_preset_name,
            set_master,
            apply_preset,
            eq_curve,
            meters,
            import_sounds,
            play_pad,
            stop_all,
            remove_pad,
            set_pad_volume,
            set_monitor,
            set_mic_source,
            set_pad_hotkey,
            add_effect,
            remove_effect,
            set_effect_enabled,
            set_effect_gain,
            set_effect_param,
            set_effect_ir,
            streams,
            set_stream_volume,
            set_stream_mute
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sonora");
}
