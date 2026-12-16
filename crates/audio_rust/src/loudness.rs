use crate::decoder::OpenedDecoder;
use std::f64::consts::PI;
use tonedeaf_core::traits::CoreError;

#[derive(Clone, Copy)]
struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    fn new(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// ITU-R BS.1770-4 Stage 1 (+4 dB high-shelf) + Stage 2 (RLB high-pass) K-weighting filters.
fn build_k_weighting_filters(sample_rate: f64) -> (Biquad64, Biquad64) {
    // Stage 1: +3.999843853973347 dB high-shelf at 1681.974450955533 Hz, Q = 0.7071752369554196
    let db = 3.999843853973347;
    let f0 = 1681.974450955533_f64.min(sample_rate * 0.45);
    let q1 = 0.7071752369554196;
    let k1 = (PI * f0 / sample_rate).tan();
    let vh = 10.0_f64.powf(db / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0_1 = 1.0 + k1 / q1 + k1 * k1;
    let b0_1 = vh + vb * k1 / q1 + k1 * k1;
    let b1_1 = 2.0 * (k1 * k1 - vh);
    let b2_1 = vh - vb * k1 / q1 + k1 * k1;
    let a1_1 = 2.0 * (k1 * k1 - 1.0);
    let a2_1 = 1.0 - k1 / q1 + k1 * k1;
    let stage1 = Biquad64::new(b0_1, b1_1, b2_1, a0_1, a1_1, a2_1);

    // Stage 2: 2nd-order RLB high-pass at 38.13547087602444 Hz, Q = 0.5003270373238773
    let f2 = 38.13547087602444_f64.min(sample_rate * 0.45);
    let q2 = 0.5003270373238773;
    let k2 = (PI * f2 / sample_rate).tan();
    let a0_2 = 1.0 + k2 / q2 + k2 * k2;
    let stage2 = Biquad64::new(
        1.0,
        -2.0,
        1.0,
        a0_2,
        2.0 * (k2 * k2 - 1.0),
        1.0 - k2 / q2 + k2 * k2,
    );

    (stage1, stage2)
}

/// Computes ReplayGain 2.0 track gain (dB relative to -18 LUFS) and sample peak for a local track.
pub fn analyze_track_loudness(uri: &str) -> Result<(f64, f64), CoreError> {
    let mut dec = OpenedDecoder::open(uri)?;
    let sr = dec.sample_rate.max(8000) as usize;
    let step_frames = (sr / 10).max(1); // 100ms hop

    let (mut s1_l, mut s2_l) = build_k_weighting_filters(sr as f64);
    let (mut s1_r, mut s2_r) = build_k_weighting_filters(sr as f64);

    let mut raw_frames: Vec<[f32; 2]> = Vec::with_capacity(4096);
    let mut sample_peak = 0.0f64;

    let mut step_energy = 0.0f64;
    let mut step_count = 0usize;
    let mut step_energies: Vec<f64> = Vec::new();

    while dec.next_stereo_frames(&mut raw_frames)? {
        for &[l32, r32] in &raw_frames {
            let l = l32 as f64;
            let r = r32 as f64;
            sample_peak = sample_peak.max(l.abs()).max(r.abs());

            let kl = s2_l.process(s1_l.process(l));
            let kr = s2_r.process(s1_r.process(r));
            step_energy += kl * kl + kr * kr;
            step_count += 1;

            if step_count >= step_frames {
                step_energies.push(step_energy / step_count as f64);
                step_energy = 0.0;
                step_count = 0;
            }
        }
    }

    if step_count > 0 && step_energies.is_empty() {
        step_energies.push(step_energy / step_count as f64);
    }

    if step_energies.is_empty() {
        return Ok((0.0, sample_peak.max(0.001)));
    }

    // Build 400ms (4 x 100ms overlapping steps) blocks per ITU-R BS.1770-4
    let mut blocks: Vec<f64> = if step_energies.len() < 4 {
        vec![step_energies.iter().sum::<f64>() / step_energies.len() as f64]
    } else {
        (0..=step_energies.len() - 4)
            .map(|i| (step_energies[i] + step_energies[i + 1] + step_energies[i + 2] + step_energies[i + 3]) / 4.0)
            .collect()
    };

    // Absolute gate at -70.0 LKFS
    let abs_thresh = 10.0_f64.powf((-70.0 + 0.691) / 10.0);
    blocks.retain(|&z| z > abs_thresh);
    if blocks.is_empty() {
        return Ok((0.0, sample_peak.max(0.001)));
    }

    let mean_abs = blocks.iter().sum::<f64>() / blocks.len() as f64;
    let rel_thresh_lufs = -0.691 + 10.0 * mean_abs.log10() - 10.0;
    let rel_thresh = 10.0_f64.powf((rel_thresh_lufs + 0.691) / 10.0);

    let gated: Vec<f64> = blocks.into_iter().filter(|&z| z > rel_thresh).collect();
    if gated.is_empty() {
        return Ok((0.0, sample_peak.max(0.001)));
    }

    let final_mean = gated.iter().sum::<f64>() / gated.len() as f64;
    let integrated_lufs = -0.691 + 10.0 * final_mean.log10();

    // ReplayGain 2.0 target is -18.0 LUFS
    let gain_db = (-18.0 - integrated_lufs).clamp(-24.0, 18.0);
    Ok((gain_db, sample_peak.max(0.0001)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::UNIX_EPOCH;

    #[test]
    fn ebu_r128_loudness_measures_1khz_sine_accurately() {
        let dir = std::env::temp_dir().join(format!(
            "tonedeaf_loudness_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let wav_path = dir.join("ref_tone.wav");

        // 1 kHz stereo sine at 0.1 amplitude (-20 dBFS peak, ~ -20 dBFS RMS stereo sum)
        let sr = 48_000u32;
        let total_samples = sr * 2;
        let data_bytes = total_samples * 2 * 2;
        let mut f = std::fs::File::create(&wav_path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&sr.to_le_bytes()).unwrap();
        f.write_all(&(sr * 4).to_le_bytes()).unwrap();
        f.write_all(&4u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();

        let amp = 0.1f32 * i16::MAX as f32;
        let mut buf = Vec::with_capacity(data_bytes as usize);
        for i in 0..total_samples {
            let t = i as f32 / sr as f32;
            let val = ((t * 1000.0 * std::f32::consts::TAU).sin() * amp) as i16;
            buf.extend_from_slice(&val.to_le_bytes());
            buf.extend_from_slice(&val.to_le_bytes());
        }
        f.write_all(&buf).unwrap();
        drop(f);

        let (gain_db, peak) = analyze_track_loudness(wav_path.to_str().unwrap()).unwrap();
        assert!((peak - 0.1).abs() < 0.01, "expected peak ~0.1, got {peak}");
        // 1 kHz stereo sine at 0.1 peak has L^2+R^2 = 0.01 -> ~ -20 LKFS -> RG ~ +2 dB
        assert!(gain_db > 0.0 && gain_db < 4.5, "unexpected gain_db {gain_db}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
