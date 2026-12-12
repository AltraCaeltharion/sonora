import { computeCurve } from './dsp';
import type {
  AudioDevice,
  AudioStream,
  EqBand,
  ExtraEffect,
  ExtraKind,
  Limiter,
  Meters,
  MonitorConfig,
  Preset,
  Snapshot,
  SoundPad,
} from './types';

/**
 * In-memory stand-in for the Rust engine, used when the UI is opened in a plain
 * browser (`pnpm dev` without Tauri). It mirrors the commands one-to-one so the
 * interface can be designed without touching audio.
 */

const DEFAULT_FREQS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

function defaultPreset(): Preset {
  return {
    name: 'Default',
    preamp_db: -3,
    output_gain_db: 0,
    limiter: { enabled: true, threshold_db: -1, release_ms: 120 },
    extras: [],
    bands: DEFAULT_FREQS.map((freq, index) => ({
      freq,
      gain_db: [4, 2, -1, -2.5, 0, 1.5, 3, 1, -2, -4][index] ?? 0,
      q: 1.1,
      kind: 'peaking' as const,
      enabled: true,
    })),
  };
}

const mockDevice = (name: string, description: string, sink: boolean, monitor = false): AudioDevice => ({
  name,
  description,
  sink,
  monitor,
  default: false,
});

let preset = defaultPreset();
let master = 0.9;
let pads: SoundPad[] = [
  { id: 1, name: 'Airhorn', path: '/sounds/airhorn.wav', volume: 1, duration_s: 1.2, slot: 1, hotkey: 'F1' },
  { id: 2, name: 'Rimshot', path: '/sounds/rimshot.wav', volume: 0.9, duration_s: 0.8, slot: 2, hotkey: 'F2' },
  { id: 3, name: 'Vine boom', path: '/sounds/vine-boom.wav', volume: 1, duration_s: 1.6, slot: 3, hotkey: null },
  { id: 4, name: 'Sad violin', path: '/sounds/sad-violin.ogg', volume: 0.7, duration_s: 4.2, slot: 4, hotkey: null },
  { id: 5, name: 'Yay', path: '/sounds/yay.wav', volume: 0.85, duration_s: 0.6, slot: 0, hotkey: null },
];
let nextId = 6;
let tick = 0;

const SINKS: AudioDevice[] = [
  mockDevice('alsa_output.pci-0000_04_00.6.analog-stereo', 'Built-in Audio Analog Stereo', true),
  mockDevice('alsa_output.usb-headset.analog-stereo', 'USB Headset Analog Stereo', true),
];

const SOURCES: AudioDevice[] = [
  mockDevice('alsa_input.pci-0000_04_00.6.analog-stereo', 'Built-in Audio Analog Stereo', false),
  mockDevice('alsa_input.usb-headset.mono-fallback', 'USB Headset Mono', false),
];

let monitorConfig: MonitorConfig = {
  mode: 'off',
  device: null,
  gain: 0.5,
  shape: 'sine',
  frequency: 440,
};

let micSource: string | null = null;

let mockStreams: AudioStream[] = [
  {
    id: 41,
    name: 'output.capture.0',
    app: 'Firefox',
    title: 'Playback Stream',
    playback: true,
    volume: 0.85,
    muted: false,
  },
  {
    id: 44,
    name: 'output.capture.1',
    app: 'Spotify',
    title: 'Music',
    playback: true,
    volume: 1,
    muted: false,
  },
  {
    id: 52,
    name: 'input.capture.0',
    app: 'Discord',
    title: 'Sonora Output',
    playback: false,
    volume: 1,
    muted: false,
  },
];

export function snapshot(points = 240): Snapshot {
  return {
    status: {
      running: true,
      chain_loaded: true,
      sample_rate: 48000,
      sink: 'sonora.effects.input',
      source: 'sonora.effects.output',
      mic: micSource,
      error: null,
    },
    preset: structuredClone(preset),
    pads: structuredClone(pads),
    master,
    curve: computeCurve(preset, 48000, points),
    monitor: { ...monitorConfig },
    sinks: SINKS.map((d) => ({ ...d })),
    sources: SOURCES.map((d) => ({ ...d })),
    streams: mockStreams.map((s) => ({ ...s })),
  };
}

export function reset(): Snapshot {
  preset = defaultPreset();
  master = 0.9;
  pads = [];
  nextId = 6;
  return snapshot();
}

export function meters(): Meters {
  tick += 0.16;
  const base = 0.22 + Math.abs(Math.sin(tick)) * 0.45;
  const jitter = () => Math.random() * 0.08;
  const voice = 0.05 + Math.abs(Math.sin(tick * 0.7)) * 0.3;
  return {
    peak_l: Math.min(1, base + jitter()),
    peak_r: Math.min(1, base * 0.92 + jitter()),
    mic_l: Math.min(1, voice + jitter() * 0.4),
    mic_r: Math.min(1, voice * 0.96 + jitter() * 0.4),
  };
}

export function setBand(index: number, band: EqBand): Snapshot {
  if (preset.bands[index]) preset.bands[index] = band;
  return snapshot();
}

export function setPreamp(db: number): Snapshot {
  preset.preamp_db = db;
  return snapshot();
}

export function setOutputGain(db: number): Snapshot {
  preset.output_gain_db = db;
  return snapshot();
}

export function setLimiter(limiter: Limiter): Snapshot {
  preset.limiter = limiter;
  return snapshot();
}

export function setPresetName(name: string): Snapshot {
  preset.name = name;
  return snapshot();
}

export function setMaster(value: number): Snapshot {
  master = value;
  return snapshot();
}

export function applyPreset(): Snapshot {
  return snapshot();
}

export function importSounds(paths: string[]): Snapshot {
  for (const path of paths) {
    const name = (path.split('/').pop() ?? 'Sound').replace(/\.[^.]+$/, '').replace(/[_-]/g, ' ');
    pads.push({
      id: nextId,
      name,
      path,
      volume: 1,
      duration_s: 1 + Math.random() * 3,
      slot: nextId % 6,
      hotkey: null,
    });
    nextId += 1;
  }
  return snapshot();
}

export function removePad(id: number): Snapshot {
  pads = pads.filter((p) => p.id !== id);
  return snapshot();
}

export function setPadVolume(id: number, volume: number): Snapshot {
  const pad = pads.find((p) => p.id === id);
  if (pad) pad.volume = volume;
  return snapshot();
}

export function setPadHotkey(id: number, hotkey: string | null): Snapshot {
  const pad = pads.find((p) => p.id === id);
  if (pad) pad.hotkey = hotkey;
  return snapshot();
}

export function setMonitor(next: MonitorConfig): Snapshot {
  monitorConfig = { ...next };
  return snapshot();
}

export function setMicSource(source: string | null): Snapshot {
  micSource = source;
  return snapshot();
}

export function streams(): AudioStream[] {
  return mockStreams.map((s) => ({ ...s }));
}

export function setStreamVolume(id: number, volume: number): AudioStream[] {
  const stream = mockStreams.find((s) => s.id === id);
  if (stream) stream.volume = volume;
  return streams();
}

export function setStreamMute(id: number, muted: boolean): AudioStream[] {
  const stream = mockStreams.find((s) => s.id === id);
  if (stream) stream.muted = muted;
  return streams();
}

export function addEffect(kind: ExtraKind): Snapshot {
  const id = preset.extras.reduce((max, effect) => Math.max(max, effect.id), 0) + 1;
  const defaults: Record<string, Partial<ExtraEffect>> = {
    compressor: { threshold_db: -18, ratio: 3, attack_ms: 10, release_ms: 120 },
    limiter: { threshold_db: -1, ratio: 1, attack_ms: 2, release_ms: 50 },
    reverb: { decay_s: 1.8, room_size: 1.5, mix: 0.25 },
    noise_gate: { threshold_db: -45, attack_ms: 10, release_ms: 180 },
  };
  preset.extras.push({
    id,
    kind,
    enabled: true,
    gain_db: 0,
    ir: kind === 'convolver' ? '/sounds/hall.wav' : null,
    threshold_db: 0,
    ratio: 1,
    attack_ms: 0,
    release_ms: 0,
    decay_s: 0,
    room_size: 0,
    mix: 0,
    ...defaults[kind],
  });
  return snapshot();
}

export function removeEffect(id: number): Snapshot {
  preset.extras = preset.extras.filter((effect) => effect.id !== id);
  return snapshot();
}

export function setEffectEnabled(id: number, enabled: boolean): Snapshot {
  const effect = preset.extras.find((item) => item.id === id);
  if (effect) effect.enabled = enabled;
  return snapshot();
}

export function setEffectGain(id: number, db: number): Snapshot {
  const effect = preset.extras.find((item) => item.id === id);
  if (effect) effect.gain_db = db;
  return snapshot();
}

export function setEffectIr(id: number, path: string | null): Snapshot {
  const effect = preset.extras.find((item) => item.id === id);
  if (effect) effect.ir = path;
  return snapshot();
}

export function setEffectParam(id: number, param: string, value: number): Snapshot {
  const effect = preset.extras.find((item) => item.id === id);
  if (effect && param in effect) {
    (effect as unknown as Record<string, number>)[param] = value;
  }
  return snapshot();
}
