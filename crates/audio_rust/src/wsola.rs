const OLA_WINDOW: usize = 2048;
const OLA_SYNTH_HOP: usize = OLA_WINDOW / 2; // 1024 frames
const WSOLA_SEARCH_DELTA: usize = 256;

/// Pitch-preserving stereo WSOLA (Waveform Similarity Overlap-Add) time-stretcher.
pub struct StereoWsola {
    speed_rate: f32,
    input_left: Vec<f32>,
    input_right: Vec<f32>,
    synth_left: Vec<f32>,
    synth_right: Vec<f32>,
    analysis_read_pos: usize,
    hann: Vec<f32>,
    has_template: bool,
    template: Vec<f32>,
}

impl Default for StereoWsola {
    fn default() -> Self {
        Self::new()
    }
}

impl StereoWsola {
    pub fn new() -> Self {
        let hann: Vec<f32> = (0..OLA_WINDOW)
            .map(|i| {
                0.5 * (1.0
                    - (2.0 * std::f32::consts::PI * i as f32 / (OLA_WINDOW - 1) as f32).cos())
            })
            .collect();

        Self {
            speed_rate: 1.0,
            input_left: Vec::new(),
            input_right: Vec::new(),
            synth_left: vec![0.0; OLA_WINDOW],
            synth_right: vec![0.0; OLA_WINDOW],
            analysis_read_pos: 0,
            hann,
            has_template: false,
            template: vec![0.0; OLA_WINDOW],
        }
    }

    pub fn set_speed(&mut self, speed: f32) {
        let clamped = speed.clamp(0.5, 2.0);
        if (self.speed_rate - clamped).abs() > 0.001 {
            self.speed_rate = clamped;
            self.reset();
        }
    }

    pub fn speed(&self) -> f32 {
        self.speed_rate
    }

    pub fn is_passthrough(&self) -> bool {
        (self.speed_rate - 1.0).abs() < 0.001
    }

    pub fn reset(&mut self) {
        self.input_left.clear();
        self.input_right.clear();
        self.synth_left.fill(0.0);
        self.synth_right.fill(0.0);
        self.analysis_read_pos = 0;
        self.has_template = false;
        self.template.fill(0.0);
    }

    pub fn process(&mut self, input: &[[f32; 2]], out: &mut Vec<[f32; 2]>) {
        if input.is_empty() {
            return;
        }
        if self.is_passthrough() {
            out.extend_from_slice(input);
            return;
        }

        for &[l, r] in input {
            self.input_left.push(l);
            self.input_right.push(r);
        }

        let analysis_hop = ((OLA_SYNTH_HOP as f32 * self.speed_rate) as usize).max(1);

        loop {
            let min_required = self.analysis_read_pos + WSOLA_SEARCH_DELTA + OLA_WINDOW;
            if self.input_left.len() < min_required {
                break;
            }

            let best_offset = if !self.has_template {
                0
            } else {
                let mut best_off = 0usize;
                let mut best_corr = f32::NEG_INFINITY;
                for offset in 0..=WSOLA_SEARCH_DELTA {
                    let start = self.analysis_read_pos + offset;
                    let mut num = 0.0f32;
                    let mut norm_a = 0.0f32;
                    let mut norm_b = 0.0f32;
                    // Step by 4 for fast similarity search while preserving phase accuracy
                    for i in (0..OLA_WINDOW).step_by(4) {
                        let a = self.template[i];
                        let b = 0.5 * (self.input_left[start + i] + self.input_right[start + i]);
                        num += a * b;
                        norm_a += a * a;
                        norm_b += b * b;
                    }
                    let denom = (norm_a * norm_b).sqrt();
                    let corr = if denom > 1e-9 { num / denom } else { 0.0 };
                    if corr > best_corr {
                        best_corr = corr;
                        best_off = offset;
                    }
                }
                best_off
            };

            let src_start = self.analysis_read_pos + best_offset;

            // Hann overlap-add across stereo channels
            for i in 0..OLA_WINDOW {
                let w = self.hann[i];
                self.synth_left[i] += self.input_left[src_start + i] * w;
                self.synth_right[i] += self.input_right[src_start + i] * w;
            }

            // Emit OLA_SYNTH_HOP completed frames
            for i in 0..OLA_SYNTH_HOP {
                out.push([self.synth_left[i], self.synth_right[i]]);
            }

            // Shift synthesis accumulator left by OLA_SYNTH_HOP
            self.synth_left.copy_within(OLA_SYNTH_HOP..OLA_WINDOW, 0);
            self.synth_right.copy_within(OLA_SYNTH_HOP..OLA_WINDOW, 0);
            self.synth_left[OLA_SYNTH_HOP..OLA_WINDOW].fill(0.0);
            self.synth_right[OLA_SYNTH_HOP..OLA_WINDOW].fill(0.0);

            // Save mono similarity template from natural continuation (src_start + OLA_SYNTH_HOP)
            let tpl_start = src_start + OLA_SYNTH_HOP;
            if tpl_start + OLA_WINDOW <= self.input_left.len() {
                for i in 0..OLA_WINDOW {
                    self.template[i] =
                        0.5 * (self.input_left[tpl_start + i] + self.input_right[tpl_start + i]);
                }
                self.has_template = true;
            }

            self.analysis_read_pos += analysis_hop;

            // Compact consumed input samples periodically
            if self.analysis_read_pos >= OLA_WINDOW * 4 {
                let drop_n = self.analysis_read_pos;
                self.input_left.drain(..drop_n);
                self.input_right.drain(..drop_n);
                self.analysis_read_pos = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsola_passthrough_and_time_stretch_ratios() {
        let mut input = Vec::new();
        for i in 0..48_000 {
            let t = i as f32 / 48_000.0;
            let s = (t * 440.0 * std::f32::consts::TAU).sin() * 0.4;
            input.push([s, -s]);
        }

        let mut pass = StereoWsola::new();
        let mut out_pass = Vec::new();
        pass.process(&input, &mut out_pass);
        assert_eq!(out_pass.len(), input.len());

        let mut fast = StereoWsola::new();
        fast.set_speed(1.5);
        let mut out_fast = Vec::new();
        fast.process(&input, &mut out_fast);
        assert!(out_fast.len() > 26_000 && out_fast.len() < 36_000);
        assert!(out_fast.iter().all(|f| f[0].is_finite() && f[0].abs() <= 1.2));

        let mut slow = StereoWsola::new();
        slow.set_speed(0.5);
        let mut out_slow = Vec::new();
        slow.process(&input, &mut out_slow);
        assert!(out_slow.len() > 80_000 && out_slow.len() < 100_000);
    }
}
