use crate::traits::{CoreError, EqChannel, EqFilterType, ParametricBand, MAX_PARAMETRIC_BANDS};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedAutoEqProfile {
    pub name: String,
    pub preamp_db: f32,
    pub bands: Vec<ParametricBand>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoEqPresetDescriptor {
    pub id: String,
    pub name: String,
    pub category: String,
    pub target: String,
    pub preamp_db: f32,
    pub bands: Vec<ParametricBand>,
}

fn band(filter_type: EqFilterType, freq_hz: f32, gain_db: f32, q: f32) -> ParametricBand {
    ParametricBand {
        enabled: true,
        filter_type,
        freq_hz,
        gain_db,
        q,
        channel: EqChannel::Stereo,
    }
}

pub fn default_parametric_bands() -> Vec<ParametricBand> {
    vec![
        band(EqFilterType::Peaking, 60.0, 0.0, 1.0),
        band(EqFilterType::Peaking, 250.0, 0.0, 1.0),
        band(EqFilterType::Peaking, 1000.0, 0.0, 1.0),
        band(EqFilterType::Peaking, 4000.0, 0.0, 1.0),
        band(EqFilterType::Peaking, 12000.0, 0.0, 1.0),
    ]
}

fn parse_filter_type(token: &str) -> Option<EqFilterType> {
    match token.to_ascii_uppercase().as_str() {
        "PK" | "PEQ" => Some(EqFilterType::Peaking),
        "LSC" | "LS" | "LSQ" => Some(EqFilterType::LowShelf),
        "HSC" | "HS" | "HSQ" => Some(EqFilterType::HighShelf),
        "LP" | "LPQ" => Some(EqFilterType::LowPass),
        "HP" | "HPQ" => Some(EqFilterType::HighPass),
        "BP" => Some(EqFilterType::BandPass),
        _ => None,
    }
}

fn filter_type_token(ft: EqFilterType) -> &'static str {
    match ft {
        EqFilterType::Peaking => "PK",
        EqFilterType::LowShelf => "LSC",
        EqFilterType::HighShelf => "HSC",
        EqFilterType::LowPass => "LP",
        EqFilterType::HighPass => "HP",
        EqFilterType::BandPass => "BP",
    }
}

/// Parses Equalizer APO / AutoEq / squig.link `.txt` parametric EQ files.
pub fn parse_autoeq_text(raw: &str, fallback_name: &str) -> Result<ParsedAutoEqProfile, CoreError> {
    let mut preamp_db = 0.0f32;
    let mut bands = Vec::new();
    let mut warnings = Vec::new();
    let mut name = fallback_name.trim().to_string();

    for (line_idx, raw_line) in raw.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            let trimmed_comment = comment.trim();
            if name.is_empty() && !trimmed_comment.is_empty() {
                name = trimmed_comment.chars().take(64).collect();
            }
            continue;
        }

        let lower = line.to_ascii_lowercase();
        if lower.starts_with("preamp:") {
            if let Some(rest) = line.split_once(':').map(|(_, r)| r) {
                let num_tok = rest.split_whitespace().next().unwrap_or("");
                if let Ok(val) = num_tok.parse::<f32>() {
                    if val.is_finite() {
                        preamp_db = val.clamp(-24.0, 12.0);
                    }
                } else {
                    warnings.push(format!("Line {}: could not parse Preamp value.", line_idx + 1));
                }
            }
            continue;
        }

        if !lower.starts_with("filter") {
            continue;
        }
        let Some((_, after_colon)) = line.split_once(':') else {
            warnings.push(format!("Line {}: missing ':' in filter definition.", line_idx + 1));
            continue;
        };
        let tokens: Vec<&str> = after_colon.split_whitespace().collect();
        if tokens.len() < 4 {
            warnings.push(format!("Line {}: incomplete filter definition.", line_idx + 1));
            continue;
        }

        let enabled = match tokens[0].to_ascii_uppercase().as_str() {
            "ON" => true,
            "OFF" => false,
            _ => {
                warnings.push(format!(
                    "Line {}: expected ON or OFF, got '{}'.",
                    line_idx + 1,
                    tokens[0]
                ));
                continue;
            }
        };

        let Some(filter_type) = parse_filter_type(tokens[1]) else {
            warnings.push(format!(
                "Line {}: unsupported filter type '{}'.",
                line_idx + 1,
                tokens[1]
            ));
            continue;
        };

        let mut freq_hz: Option<f32> = None;
        let mut gain_db = 0.0f32;
        let mut q = 0.707f32;

        let mut i = 2usize;
        while i + 1 < tokens.len() {
            match tokens[i].to_ascii_lowercase().as_str() {
                "fc" => {
                    if let Ok(v) = tokens[i + 1].parse::<f32>() {
                        if v.is_finite() {
                            freq_hz = Some(v.clamp(10.0, 22_000.0));
                        }
                    }
                    i += 2;
                }
                "gain" => {
                    if let Ok(v) = tokens[i + 1].parse::<f32>() {
                        if v.is_finite() {
                            gain_db = v.clamp(-24.0, 24.0);
                        }
                    }
                    i += 2;
                }
                "q" => {
                    if let Ok(v) = tokens[i + 1].parse::<f32>() {
                        if v.is_finite() {
                            q = v.clamp(0.1, 18.0);
                        }
                    }
                    i += 2;
                }
                _ => {
                    i += 1;
                }
            }
        }

        let Some(fc) = freq_hz else {
            warnings.push(format!("Line {}: missing Fc frequency.", line_idx + 1));
            continue;
        };

        if bands.len() >= MAX_PARAMETRIC_BANDS {
            warnings.push(format!(
                "Profile has more than {MAX_PARAMETRIC_BANDS} filters; extra bands were truncated."
            ));
            break;
        }

        bands.push(ParametricBand {
            enabled,
            filter_type,
            freq_hz: fc,
            gain_db,
            q,
            channel: EqChannel::Stereo,
        });
    }

    if bands.is_empty() {
        return Err(CoreError::Storage(
            "No valid AutoEq filters found. Expected lines like 'Filter 1: ON PK Fc 100 Hz Gain 2.0 dB Q 1.4'."
                .into(),
        ));
    }

    if name.is_empty() {
        name = "Imported AutoEq".to_string();
    }

    Ok(ParsedAutoEqProfile {
        name,
        preamp_db,
        bands,
        warnings,
    })
}

/// Formats a parametric EQ profile in standard Equalizer APO / AutoEq `.txt` format.
pub fn format_autoeq_text(name: &str, preamp_db: f32, bands: &[ParametricBand]) -> String {
    let mut out = String::new();
    let trimmed = name.trim();
    if !trimmed.is_empty() {
        out.push_str(&format!("# {trimmed}\n"));
    }
    out.push_str(&format!("Preamp: {preamp_db:.1} dB\n"));
    for (idx, b) in bands.iter().enumerate() {
        let state = if b.enabled { "ON" } else { "OFF" };
        let ft = filter_type_token(b.filter_type);
        match b.filter_type {
            EqFilterType::LowPass | EqFilterType::HighPass | EqFilterType::BandPass => {
                out.push_str(&format!(
                    "Filter {}: {state} {ft} Fc {:.1} Hz Q {:.2}\n",
                    idx + 1,
                    b.freq_hz,
                    b.q
                ));
            }
            _ => {
                out.push_str(&format!(
                    "Filter {}: {state} {ft} Fc {:.1} Hz Gain {:.1} dB Q {:.2}\n",
                    idx + 1,
                    b.freq_hz,
                    b.gain_db,
                    b.q
                ));
            }
        }
    }
    out
}

/// Curated starter IEM & headphone AutoEq-style target profiles.
pub fn builtin_autoeq_presets() -> Vec<AutoEqPresetDescriptor> {
    vec![
        AutoEqPresetDescriptor {
            id: "harman-ie-2019-shelf".into(),
            name: "Harman IE 2019 Bass Shelf".into(),
            category: "Target Curve".into(),
            target: "Harman IE 2019".into(),
            preamp_db: -4.5,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 4.5, 0.70),
                band(EqFilterType::Peaking, 220.0, -1.5, 1.20),
                band(EqFilterType::Peaking, 1400.0, 1.0, 1.40),
                band(EqFilterType::Peaking, 3100.0, 2.2, 2.00),
                band(EqFilterType::HighShelf, 9000.0, -1.0, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "ief-neutral-sub".into(),
            name: "IEF Neutral + Sub-Bass".into(),
            category: "Target Curve".into(),
            target: "IEF Neutral 2023".into(),
            preamp_db: -4.0,
            bands: vec![
                band(EqFilterType::LowShelf, 80.0, 4.0, 0.71),
                band(EqFilterType::Peaking, 300.0, -0.8, 1.00),
                band(EqFilterType::Peaking, 2800.0, 1.2, 1.80),
                band(EqFilterType::Peaking, 6000.0, -1.0, 3.00),
                band(EqFilterType::HighShelf, 12000.0, 1.0, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "moondrop-chu-ii".into(),
            name: "Moondrop Chu II (Harman IE)".into(),
            category: "IEM".into(),
            target: "Harman IE 2019".into(),
            preamp_db: -3.8,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 3.5, 0.70),
                band(EqFilterType::Peaking, 180.0, -2.0, 1.10),
                band(EqFilterType::Peaking, 1100.0, 0.8, 1.50),
                band(EqFilterType::Peaking, 3000.0, 1.5, 2.00),
                band(EqFilterType::Peaking, 5800.0, -2.2, 3.50),
                band(EqFilterType::HighShelf, 10000.0, 1.8, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "truthear-zero-red".into(),
            name: "Truthear x Crinacle ZERO:RED (IEF)".into(),
            category: "IEM".into(),
            target: "IEF Neutral 2023".into(),
            preamp_db: -3.2,
            bands: vec![
                band(EqFilterType::LowShelf, 90.0, 2.8, 0.71),
                band(EqFilterType::Peaking, 200.0, -1.2, 1.00),
                band(EqFilterType::Peaking, 2600.0, 1.4, 1.80),
                band(EqFilterType::Peaking, 4800.0, -1.2, 2.80),
                band(EqFilterType::Peaking, 8000.0, -1.8, 4.00),
                band(EqFilterType::HighShelf, 11500.0, 2.0, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "7hz-salnotes-zero".into(),
            name: "7Hz Salnotes Zero (Harman IE)".into(),
            category: "IEM".into(),
            target: "Harman IE 2019".into(),
            preamp_db: -5.0,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 5.0, 0.70),
                band(EqFilterType::Peaking, 240.0, -1.2, 1.20),
                band(EqFilterType::Peaking, 2900.0, 1.0, 2.20),
                band(EqFilterType::Peaking, 5500.0, -2.5, 4.00),
                band(EqFilterType::Peaking, 7800.0, -1.6, 3.80),
                band(EqFilterType::HighShelf, 12000.0, 1.5, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "moondrop-blessing-3".into(),
            name: "Moondrop Blessing 3 (Harman IE)".into(),
            category: "IEM".into(),
            target: "Harman IE 2019".into(),
            preamp_db: -4.2,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 4.2, 0.70),
                band(EqFilterType::Peaking, 260.0, -0.8, 1.40),
                band(EqFilterType::Peaking, 1900.0, -0.9, 1.80),
                band(EqFilterType::Peaking, 3600.0, 1.2, 2.10),
                band(EqFilterType::Peaking, 6200.0, -1.4, 3.60),
                band(EqFilterType::HighShelf, 10500.0, -0.8, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "sennheiser-hd600".into(),
            name: "Sennheiser HD 600 (Harman OE)".into(),
            category: "Over-Ear".into(),
            target: "Harman OE 2018".into(),
            preamp_db: -6.0,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 5.8, 0.70),
                band(EqFilterType::Peaking, 175.0, -1.4, 1.00),
                band(EqFilterType::Peaking, 1500.0, 0.8, 1.60),
                band(EqFilterType::Peaking, 3200.0, -2.0, 2.40),
                band(EqFilterType::HighShelf, 10000.0, 1.8, 0.71),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_autoeq_text_with_all_filter_types_and_comments() {
        let txt = "\
# Moondrop Aria test
Preamp: -4.2 dB
Filter 1: ON LSC Fc 105.0 Hz Gain 4.0 dB Q 0.70
Filter 2: ON PK Fc 250 Hz Gain -1.5 dB Q 1.41
Filter 3: OFF HSC Fc 8000 Hz Gain 2.0 dB Q 0.71
Filter 4: ON LP Fc 18000 Hz Q 0.71
Filter 5: ON HP Fc 25 Hz Q 0.71
Filter 6: ON BP Fc 1000 Hz Q 2.00
";
        let parsed = parse_autoeq_text(txt, "").expect("valid autoeq");
        assert_eq!(parsed.name, "Moondrop Aria test");
        assert!((parsed.preamp_db + 4.2).abs() < 1e-4);
        assert_eq!(parsed.bands.len(), 6);
        assert_eq!(parsed.bands[0].filter_type, EqFilterType::LowShelf);
        assert!(parsed.bands[0].enabled);
        assert_eq!(parsed.bands[1].filter_type, EqFilterType::Peaking);
        assert_eq!(parsed.bands[2].filter_type, EqFilterType::HighShelf);
        assert!(!parsed.bands[2].enabled);
        assert_eq!(parsed.bands[3].filter_type, EqFilterType::LowPass);
        assert_eq!(parsed.bands[4].filter_type, EqFilterType::HighPass);
        assert_eq!(parsed.bands[5].filter_type, EqFilterType::BandPass);
        assert!(parsed.warnings.is_empty());
    }

    #[test]
    fn format_and_parse_roundtrip() {
        let presets = builtin_autoeq_presets();
        let src = &presets[0];
        let text = format_autoeq_text(&src.name, src.preamp_db, &src.bands);
        let parsed = parse_autoeq_text(&text, "").expect("roundtrip parses");
        assert_eq!(parsed.name, src.name);
        assert!((parsed.preamp_db - src.preamp_db).abs() < 0.05);
        assert_eq!(parsed.bands.len(), src.bands.len());
    }

    #[test]
    fn rejects_empty_and_caps_at_max_bands() {
        assert!(parse_autoeq_text("Preamp: -2.0 dB\n# nothing", "empty").is_err());

        let mut many = String::from("Preamp: -3.0 dB\n");
        for i in 1..=40 {
            many.push_str(&format!(
                "Filter {i}: ON PK Fc {} Hz Gain 1.0 dB Q 1.0\n",
                100 + i * 50
            ));
        }
        let parsed = parse_autoeq_text(&many, "many").expect("truncates cleanly");
        assert_eq!(parsed.bands.len(), MAX_PARAMETRIC_BANDS);
        assert!(!parsed.warnings.is_empty());
    }
}
