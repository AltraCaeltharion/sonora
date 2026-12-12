import { invoke } from '@tauri-apps/api/core';
import * as mock from './mock';
import type {
  AudioStream,
  EqBand,
  ExtraKind,
  Limiter,
  Meters,
  MonitorConfig,
  Snapshot,
} from './types';

/** True when running inside the Tauri webview rather than a plain browser tab. */
export const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const call = <T>(command: string, args?: Record<string, unknown>): Promise<T> =>
  invoke<T>(command, args);

export const snapshot = (points = 240): Promise<Snapshot> =>
  isTauri ? call<Snapshot>('snapshot', { points }) : Promise.resolve(mock.snapshot(points));

export const meters = (): Promise<Meters> =>
  isTauri ? call<Meters>('meters') : Promise.resolve(mock.meters());

export const setBand = (index: number, band: EqBand): Promise<Snapshot> =>
  isTauri ? call<Snapshot>('set_band', { index, band }) : Promise.resolve(mock.setBand(index, band));

export const setPreamp = (db: number): Promise<Snapshot> =>
  isTauri ? call<Snapshot>('set_preamp', { db }) : Promise.resolve(mock.setPreamp(db));

export const setOutputGain = (db: number): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_output_gain', { db })
    : Promise.resolve(mock.setOutputGain(db));

export const setLimiter = (limiter: Limiter): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_limiter', { limiter })
    : Promise.resolve(mock.setLimiter(limiter));

export const setPresetName = (name: string): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_preset_name', { name })
    : Promise.resolve(mock.setPresetName(name));

export const setMaster = (value: number): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_master', { value })
    : Promise.resolve(mock.setMaster(value));

export const applyPreset = (): Promise<Snapshot> =>
  isTauri ? call<Snapshot>('apply_preset') : Promise.resolve(mock.applyPreset());

export const importSounds = (paths: string[]): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('import_sounds', { paths })
    : Promise.resolve(mock.importSounds(paths));

export const removePad = (id: number): Promise<Snapshot> =>
  isTauri ? call<Snapshot>('remove_pad', { id }) : Promise.resolve(mock.removePad(id));

export const setPadVolume = (id: number, volume: number): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_pad_volume', { id, volume })
    : Promise.resolve(mock.setPadVolume(id, volume));

export const setPadHotkey = (id: number, hotkey: string | null): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_pad_hotkey', { id, hotkey })
    : Promise.resolve(mock.setPadHotkey(id, hotkey));

export const setMonitor = (monitor: MonitorConfig): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_monitor', { monitor })
    : Promise.resolve(mock.setMonitor(monitor));

export const setMicSource = (source: string | null): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_mic_source', { source })
    : Promise.resolve(mock.setMicSource(source));

export const addEffect = (kind: ExtraKind): Promise<Snapshot> =>
  isTauri ? call<Snapshot>('add_effect', { kind }) : Promise.resolve(mock.addEffect(kind));

export const removeEffect = (id: number): Promise<Snapshot> =>
  isTauri ? call<Snapshot>('remove_effect', { id }) : Promise.resolve(mock.removeEffect(id));

export const setEffectEnabled = (id: number, enabled: boolean): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_effect_enabled', { id, enabled })
    : Promise.resolve(mock.setEffectEnabled(id, enabled));

export const setEffectGain = (id: number, db: number): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_effect_gain', { id, db })
    : Promise.resolve(mock.setEffectGain(id, db));

export const setEffectIr = (id: number, path: string | null): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_effect_ir', { id, path })
    : Promise.resolve(mock.setEffectIr(id, path));

export const setEffectParam = (
  id: number,
  param: string,
  value: number,
): Promise<Snapshot> =>
  isTauri
    ? call<Snapshot>('set_effect_param', { id, param, value })
    : Promise.resolve(mock.setEffectParam(id, param, value));

/** Native picker for a convolution impulse response. */
export async function pickImpulse(): Promise<string | null> {
  if (!isTauri) return '/sounds/hall.wav';
  const { open } = await import('@tauri-apps/plugin-dialog');
  const selected = await open({
    multiple: false,
    title: 'Choose an impulse response',
    filters: [{ name: 'Impulse response', extensions: ['wav', 'flac', 'aiff', 'aif'] }],
  });
  if (!selected) return null;
  return Array.isArray(selected) ? (selected[0] ?? null) : selected;
}

export const streams = (): Promise<AudioStream[]> =>
  isTauri ? call<AudioStream[]>('streams') : Promise.resolve(mock.streams());

export const setStreamVolume = (id: number, volume: number): Promise<AudioStream[]> =>
  isTauri
    ? call<AudioStream[]>('set_stream_volume', { id, volume })
    : Promise.resolve(mock.setStreamVolume(id, volume));

export const setStreamMute = (id: number, muted: boolean): Promise<AudioStream[]> =>
  isTauri
    ? call<AudioStream[]>('set_stream_mute', { id, muted })
    : Promise.resolve(mock.setStreamMute(id, muted));

export const playPad = (id: number): Promise<void> =>
  isTauri ? call<void>('play_pad', { id }) : Promise.resolve();

export const stopAll = (): Promise<void> =>
  isTauri ? call<void>('stop_all') : Promise.resolve();

const AUDIO_EXTENSIONS = ['wav', 'mp3', 'flac', 'ogg', 'oga', 'm4a', 'aac', 'opus'];

/** Native file picker; falls back to a couple of fake paths in browser preview. */
export async function pickSoundFiles(): Promise<string[]> {
  if (!isTauri) {
    return ['/sounds/new-hit.wav'];
  }
  const { open } = await import('@tauri-apps/plugin-dialog');
  const selected = await open({
    multiple: true,
    title: 'Add sounds',
    filters: [{ name: 'Audio', extensions: AUDIO_EXTENSIONS }],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}
