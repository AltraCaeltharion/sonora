export type BandKind = 'peaking' | 'low_shelf' | 'high_shelf' | 'high_pass' | 'low_pass';

export interface EqBand {
  freq: number;
  gain_db: number;
  q: number;
  kind: BandKind;
  enabled: boolean;
}

export type ExtraKind =
  | 'gain'
  | 'convolver'
  | 'compressor'
  | 'limiter'
  | 'reverb'
  | 'noise_gate'
  | 'dc_block';

export interface ExtraEffect {
  id: number;
  kind: ExtraKind;
  enabled: boolean;
  gain_db: number;
  ir: string | null;
  threshold_db: number;
  ratio: number;
  attack_ms: number;
  release_ms: number;
  decay_s: number;
  room_size: number;
  mix: number;
}

export interface Limiter {
  enabled: boolean;
  threshold_db: number;
  release_ms: number;
}

export interface Preset {
  name: string;
  preamp_db: number;
  output_gain_db: number;
  bands: EqBand[];
  limiter: Limiter;
  extras: ExtraEffect[];
}

export interface EngineStatus {
  running: boolean;
  chain_loaded: boolean;
  sample_rate: number;
  sink: string;
  source: string;
  mic: string | null;
  error: string | null;
}

export interface SoundPad {
  id: number;
  name: string;
  path: string;
  volume: number;
  duration_s: number;
  slot: number;
  hotkey: string | null;
}

export interface Meters {
  peak_l: number;
  peak_r: number;
  mic_l: number;
  mic_r: number;
}

export interface AudioDevice {
  name: string;
  description: string;
  sink: boolean;
  monitor: boolean;
  default: boolean;
}

export interface AudioStream {
  id: number;
  name: string;
  app: string;
  title: string;
  playback: boolean;
  volume: number;
  muted: boolean;
}

export type MonitorMode = 'off' | 'loopback' | 'tone';
export type ToneShape = 'sine' | 'pink' | 'white';

export interface MonitorConfig {
  mode: MonitorMode;
  device: string | null;
  gain: number;
  shape: ToneShape;
  frequency: number;
}

export interface Snapshot {
  status: EngineStatus;
  preset: Preset;
  pads: SoundPad[];
  master: number;
  curve: number[];
  monitor: MonitorConfig;
  sinks: AudioDevice[];
  sources: AudioDevice[];
  streams: AudioStream[];
}

export const BAND_KINDS: { value: BandKind; label: string; gain: boolean }[] = [
  { value: 'peaking', label: 'Peak', gain: true },
  { value: 'low_shelf', label: 'Low shelf', gain: true },
  { value: 'high_shelf', label: 'High shelf', gain: true },
  { value: 'high_pass', label: 'Low cut', gain: false },
  { value: 'low_pass', label: 'High cut', gain: false },
];
