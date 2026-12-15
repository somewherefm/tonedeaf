use std::f32::consts::PI;

pub const EQ_FREQUENCIES: [f32; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadChannelState {
    z1: f32,
    z2: f32,
}

impl BiquadChannelState {
    #[inline]
    fn process(&mut self, x: f32, c: &BiquadCoeffs) -> f32 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

enum BandKind {
    LowShelf,
    Peaking,
    HighShelf,
}

fn compute_biquad(kind: BandKind, freq_hz: f32, sample_rate: f32, gain_db: f32, q: f32) -> BiquadCoeffs {
    if gain_db.abs() < 0.01 || sample_rate <= 0.0 {
        return BiquadCoeffs::default();
    }

    let safe_freq = freq_hz.min(sample_rate * 0.45).max(10.0);
    let a = 10.0f32.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * safe_freq / sample_rate;
    let (sin_w0, cos_w0) = w0.sin_cos();
    let alpha = sin_w0 / (2.0 * q);

    let (b0, b1, b2, a0, a1, a2) = match kind {
        BandKind::Peaking => (
            1.0 + alpha * a,
            -2.0 * cos_w0,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos_w0,
            1.0 - alpha / a,
        ),
        BandKind::LowShelf => {
            let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
            )
        }
        BandKind::HighShelf => {
            let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
            )
        }
    };

    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

/// Real-time 10-band stereo biquad equalizer (zero allocations in audio callback).
pub struct StereoEqualizer {
    sample_rate: f32,
    coeffs: [BiquadCoeffs; 10],
    left: [BiquadChannelState; 10],
    right: [BiquadChannelState; 10],
    pub enabled: bool,
}

impl StereoEqualizer {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000) as f32,
            coeffs: [BiquadCoeffs::default(); 10],
            left: [BiquadChannelState::default(); 10],
            right: [BiquadChannelState::default(); 10],
            enabled: false,
        }
    }

    pub fn update_gains(&mut self, enabled: bool, gains_db: &[f32; 10]) {
        self.enabled = enabled;
        for (i, &freq) in EQ_FREQUENCIES.iter().enumerate() {
            let gain = gains_db[i].clamp(-12.0, 12.0);
            let (kind, q) = match i {
                0 => (BandKind::LowShelf, 0.707),
                9 => (BandKind::HighShelf, 0.707),
                _ => (BandKind::Peaking, 1.414),
            };
            self.coeffs[i] = compute_biquad(kind, freq, self.sample_rate, gain, q);
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, mut l: f32, mut r: f32) -> [f32; 2] {
        if !self.enabled {
            return [l, r];
        }
        for i in 0..10 {
            let c = &self.coeffs[i];
            l = self.left[i].process(l, c);
            r = self.right[i].process(r, c);
        }
        [l, r]
    }
}

/// Computes peak-aware linear ReplayGain multiplier.
/// Clamps boost so `linear_gain * peak <= 0.99` when a peak tag is available.
pub fn compute_replaygain_linear(gain_db: f32, peak: Option<f32>) -> f32 {
    let mut linear = 10.0f32.powf(gain_db.clamp(-24.0, 24.0) / 20.0);
    if let Some(p) = peak {
        if p > 0.0 && linear * p > 0.99 {
            linear = 0.99 / p;
        }
    }
    linear.clamp(0.05, 4.0)
}

/// Transparent soft knee limiter preventing digital clipping when ReplayGain + EQ boost exceed 0 dBFS.
#[inline]
pub fn soft_limit(x: f32) -> f32 {
    const THRESHOLD: f32 = 0.92;
    const HEADROOM: f32 = 0.079;
    let abs = x.abs();
    if abs <= THRESHOLD {
        x
    } else {
        let excess = (abs - THRESHOLD) / HEADROOM;
        x.signum() * (THRESHOLD + HEADROOM * excess.tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_eq_preserves_signal_and_boost_changes_bass() {
        let mut eq = StereoEqualizer::new(48_000);
        eq.update_gains(true, &[0.0; 10]);
        let out = eq.process_stereo(0.42, -0.35);
        assert!((out[0] - 0.42).abs() < 1e-6);
        assert!((out[1] + 0.35).abs() < 1e-6);

        let mut boost_eq = StereoEqualizer::new(48_000);
        let mut gains = [0.0f32; 10];
        gains[0] = 6.0;
        boost_eq.update_gains(true, &gains);

        let mut peak_in = 0.0f32;
        let mut peak_out = 0.0f32;
        for n in 0..9600 {
            let s = 0.2 * (2.0 * PI * 20.0 * n as f32 / 48_000.0).sin();
            peak_in = peak_in.max(s.abs());
            let [l, _] = boost_eq.process_stereo(s, s);
            if n > 4800 {
                peak_out = peak_out.max(l.abs());
            }
        }
        assert!(peak_out > peak_in * 1.7);
    }

    #[test]
    fn replaygain_peak_clamp_and_soft_limiter() {
        // +6 dB (~2.0x) on a file with 0.8 peak must clamp to <= 0.99 / 0.8
        let rg = compute_replaygain_linear(6.0, Some(0.8));
        assert!(rg * 0.8 <= 0.991);

        assert!((soft_limit(0.5) - 0.5).abs() < 1e-6);
        assert!(soft_limit(4.0) < 1.0);
        assert!(soft_limit(-4.0) > -1.0);
    }
}
