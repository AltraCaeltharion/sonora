//! Biquad maths and the frequency response used to draw the EQ curve.
//!
//! The engine hosts the real filters through PipeWire's `filter-chain` module,
//! but the UI still needs to draw what the graph will do *before* the graph is
//! rebuilt. Both sides use the same RBJ cookbook coefficients so the drawn curve
//! and the audible result match.

use sonora_core::{BandKind, Preset};

pub const CURVE_MIN_HZ: f32 = 20.0;
pub const CURVE_MAX_HZ: f32 = 20_000.0;

#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Biquad {
    /// Build a normalized RBJ biquad.
    pub fn new(kind: BandKind, rate: f32, freq: f32, q: f32, gain_db: f32) -> Self {
        let fs = (rate as f64).max(8_000.0);
        let f0 = (freq as f64).clamp(10.0, fs * 0.49);
        let q = (q as f64).clamp(0.05, 20.0);
        let amp = 10f64.powf(gain_db as f64 / 40.0);
        let w0 = std::f64::consts::TAU * f0 / fs;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        let sqrt_amp = amp.sqrt();

        let (b0, b1, b2, a0, a1, a2) = match kind {
            BandKind::Peaking => (
                1.0 + alpha * amp,
                -2.0 * cos,
                1.0 - alpha * amp,
                1.0 + alpha / amp,
                -2.0 * cos,
                1.0 - alpha / amp,
            ),
            BandKind::LowShelf => {
                let shared = 2.0 * sqrt_amp * alpha;
                (
                    amp * ((amp + 1.0) - (amp - 1.0) * cos + shared),
                    2.0 * amp * ((amp - 1.0) - (amp + 1.0) * cos),
                    amp * ((amp + 1.0) - (amp - 1.0) * cos - shared),
                    (amp + 1.0) + (amp - 1.0) * cos + shared,
                    -2.0 * ((amp - 1.0) + (amp + 1.0) * cos),
                    (amp + 1.0) + (amp - 1.0) * cos - shared,
                )
            }
            BandKind::HighShelf => {
                let shared = 2.0 * sqrt_amp * alpha;
                (
                    amp * ((amp + 1.0) + (amp - 1.0) * cos + shared),
                    -2.0 * amp * ((amp - 1.0) + (amp + 1.0) * cos),
                    amp * ((amp + 1.0) + (amp - 1.0) * cos - shared),
                    (amp + 1.0) - (amp - 1.0) * cos + shared,
                    2.0 * ((amp - 1.0) - (amp + 1.0) * cos),
                    (amp + 1.0) - (amp - 1.0) * cos - shared,
                )
            }
            BandKind::HighPass => (
                (1.0 + cos) / 2.0,
                -(1.0 + cos),
                (1.0 + cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            BandKind::LowPass => (
                (1.0 - cos) / 2.0,
                1.0 - cos,
                (1.0 - cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
        };

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// Magnitude of the transfer function at `freq`, in decibels.
    pub fn magnitude_db(&self, rate: f32, freq: f32) -> f64 {
        let fs = (rate as f64).max(8_000.0);
        let w = std::f64::consts::TAU * freq as f64 / fs;
        let (sin1, cos1) = w.sin_cos();
        let (sin2, cos2) = (2.0 * w).sin_cos();

        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);

        let num = (num_re * num_re + num_im * num_im).sqrt();
        let den = (den_re * den_re + den_im * den_im).sqrt();
        if den <= f64::EPSILON || num <= f64::EPSILON {
            return 0.0;
        }
        20.0 * (num / den).log10()
    }
}

/// Combined response of the whole preset, in dB, at `freq`.
pub fn response_db(preset: &Preset, rate: f32, freq: f32) -> f32 {
    let mut db = (preset.preamp_db + preset.output_gain_db) as f64;
    for band in preset.active_bands() {
        db +=
            Biquad::new(band.kind, rate, band.freq, band.q, band.gain_db).magnitude_db(rate, freq);
    }
    db as f32
}

/// Log-spaced curve with `points` samples between [`CURVE_MIN_HZ`] and
/// [`CURVE_MAX_HZ`], ready to be drawn by the UI.
pub fn curve(preset: &Preset, rate: f32, points: usize) -> Vec<f32> {
    let points = points.clamp(2, 2048);
    let ratio = (CURVE_MAX_HZ / CURVE_MIN_HZ).ln();
    (0..points)
        .map(|i| {
            let t = i as f32 / (points - 1) as f32;
            let freq = CURVE_MIN_HZ * (ratio * t).exp();
            response_db(preset, rate, freq)
        })
        .collect()
}

/// Frequency of the n-th point of [`curve`], used to place band handles.
pub fn curve_freq(index: usize, points: usize) -> f32 {
    let points = points.clamp(2, 2048);
    let t = index as f32 / (points - 1) as f32;
    CURVE_MIN_HZ * ((CURVE_MAX_HZ / CURVE_MIN_HZ).ln() * t).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_preset_is_flat() {
        let preset = Preset::default();
        for db in curve(&preset, 48_000.0, 64) {
            assert!(db.abs() < 0.01, "expected flat curve, got {db}");
        }
    }

    #[test]
    fn peaking_band_boosts_its_center() {
        let mut preset = Preset::default();
        preset.bands[5].gain_db = 6.0;
        let at_center = response_db(&preset, 48_000.0, 1_000.0);
        assert!((at_center - 6.0).abs() < 0.2, "got {at_center}");
    }

    #[test]
    fn preamp_is_folded_into_the_curve() {
        let preset = Preset {
            preamp_db: -6.0,
            ..Preset::default()
        };
        assert!((response_db(&preset, 48_000.0, 1_000.0) + 6.0).abs() < 0.01);
    }
}
