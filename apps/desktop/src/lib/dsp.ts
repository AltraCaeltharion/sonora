import type { BandKind, Preset } from './types';

/**
 * Biquad magnitude response — the same RBJ cookbook formulas the Rust engine
 * uses, so the curve drawn locally while dragging matches the graph.
 */
interface Coeffs {
  b0: number;
  b1: number;
  b2: number;
  a1: number;
  a2: number;
}

const TAU = Math.PI * 2;

function coeffs(
  kind: BandKind,
  rate: number,
  freq: number,
  q: number,
  gainDb: number,
): Coeffs {
  const fs = Math.max(rate, 8000);
  const f0 = Math.min(Math.max(freq, 10), fs * 0.49);
  const qq = Math.min(Math.max(q, 0.05), 20);
  const amp = Math.pow(10, gainDb / 40);
  const w0 = (TAU * f0) / fs;
  const cos = Math.cos(w0);
  const sin = Math.sin(w0);
  const alpha = sin / (2 * qq);
  const sqrtAmp = Math.sqrt(amp);

  let b0: number;
  let b1: number;
  let b2: number;
  let a0: number;
  let a1: number;
  let a2: number;

  switch (kind) {
    case 'low_shelf': {
      const shared = 2 * sqrtAmp * alpha;
      b0 = amp * (amp + 1 - (amp - 1) * cos + shared);
      b1 = 2 * amp * (amp - 1 - (amp + 1) * cos);
      b2 = amp * (amp + 1 - (amp - 1) * cos - shared);
      a0 = amp + 1 + (amp - 1) * cos + shared;
      a1 = -2 * (amp - 1 + (amp + 1) * cos);
      a2 = amp + 1 + (amp - 1) * cos - shared;
      break;
    }
    case 'high_shelf': {
      const shared = 2 * sqrtAmp * alpha;
      b0 = amp * (amp + 1 + (amp - 1) * cos + shared);
      b1 = -2 * amp * (amp - 1 + (amp + 1) * cos);
      b2 = amp * (amp + 1 + (amp - 1) * cos - shared);
      a0 = amp + 1 - (amp - 1) * cos + shared;
      a1 = 2 * (amp - 1 - (amp + 1) * cos);
      a2 = amp + 1 - (amp - 1) * cos - shared;
      break;
    }
    case 'high_pass':
      b0 = (1 + cos) / 2;
      b1 = -(1 + cos);
      b2 = (1 + cos) / 2;
      a0 = 1 + alpha;
      a1 = -2 * cos;
      a2 = 1 - alpha;
      break;
    case 'low_pass':
      b0 = (1 - cos) / 2;
      b1 = 1 - cos;
      b2 = (1 - cos) / 2;
      a0 = 1 + alpha;
      a1 = -2 * cos;
      a2 = 1 - alpha;
      break;
    default:
      b0 = 1 + alpha * amp;
      b1 = -2 * cos;
      b2 = 1 - alpha * amp;
      a0 = 1 + alpha / amp;
      a1 = -2 * cos;
      a2 = 1 - alpha / amp;
  }

  return { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 };
}

function magnitudeDb(c: Coeffs, rate: number, freq: number): number {
  const fs = Math.max(rate, 8000);
  const w = (TAU * freq) / fs;
  const sin1 = Math.sin(w);
  const cos1 = Math.cos(w);
  const sin2 = Math.sin(2 * w);
  const cos2 = Math.cos(2 * w);

  const numRe = c.b0 + c.b1 * cos1 + c.b2 * cos2;
  const numIm = -(c.b1 * sin1 + c.b2 * sin2);
  const denRe = 1 + c.a1 * cos1 + c.a2 * cos2;
  const denIm = -(c.a1 * sin1 + c.a2 * sin2);

  const num = Math.hypot(numRe, numIm);
  const den = Math.hypot(denRe, denIm);
  if (den < 1e-12 || num < 1e-12) return 0;
  return 20 * Math.log10(num / den);
}

export const CURVE_MIN_HZ = 20;
export const CURVE_MAX_HZ = 20000;

export function curveFreq(index: number, points: number): number {
  const ratio = Math.log(CURVE_MAX_HZ / CURVE_MIN_HZ);
  return CURVE_MIN_HZ * Math.exp((ratio * index) / (points - 1));
}

export function computeCurve(preset: Preset, rate = 48000, points = 240): number[] {
  const out: number[] = [];
  const ratio = Math.log(CURVE_MAX_HZ / CURVE_MIN_HZ);
  const filters = preset.bands
    .filter((b) => b.enabled)
    .map((b) => coeffs(b.kind, rate, b.freq, b.q, b.gain_db));

  for (let i = 0; i < points; i++) {
    const freq = CURVE_MIN_HZ * Math.exp((ratio * i) / (points - 1));
    let db = preset.preamp_db + preset.output_gain_db;
    for (const c of filters) db += magnitudeDb(c, rate, freq);
    out.push(db);
  }
  return out;
}

export const FREQ_GUIDES = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];

export function freqToX(freq: number, width: number): number {
  const ratio = Math.log(CURVE_MAX_HZ / CURVE_MIN_HZ);
  return (Math.log(freq / CURVE_MIN_HZ) / ratio) * width;
}

export function xToFreq(x: number, width: number): number {
  const ratio = Math.log(CURVE_MAX_HZ / CURVE_MIN_HZ);
  return CURVE_MIN_HZ * Math.exp((x / width) * ratio);
}
