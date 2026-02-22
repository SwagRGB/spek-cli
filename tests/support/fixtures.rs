use std::f32::consts::PI;

pub fn sine_wave(freq_hz: f32, duration_secs: f32, sample_rate: u32) -> Vec<f32> {
    let total = (duration_secs * sample_rate as f32).round() as usize;
    (0..total)
        .map(|n| {
            let t = n as f32 / sample_rate as f32;
            (2.0 * PI * freq_hz * t).sin() * 0.8
        })
        .collect()
}

pub fn dual_tone(
    freq_a_hz: f32,
    freq_b_hz: f32,
    duration_secs: f32,
    sample_rate: u32,
) -> Vec<f32> {
    let total = (duration_secs * sample_rate as f32).round() as usize;
    (0..total)
        .map(|n| {
            let t = n as f32 / sample_rate as f32;
            let a = (2.0 * PI * freq_a_hz * t).sin();
            let b = (2.0 * PI * freq_b_hz * t).sin();
            ((a + b) * 0.4).clamp(-1.0, 1.0)
        })
        .collect()
}

pub fn white_noise(seed: u64, duration_secs: f32, sample_rate: u32) -> Vec<f32> {
    let total = (duration_secs * sample_rate as f32).round() as usize;
    let mut state = seed;

    (0..total)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;

            let u = (state as f64 / u64::MAX as f64) as f32;
            (u * 2.0 - 1.0) * 0.3
        })
        .collect()
}

pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let energy: f32 = samples.iter().map(|s| s * s).sum();
    (energy / samples.len() as f32).sqrt()
}

pub fn zero_crossing_rate(samples: &[f32]) -> f32 {
    if samples.len() < 2 {
        return 0.0;
    }

    let crossings = samples
        .windows(2)
        .filter(|w| (w[0] >= 0.0 && w[1] < 0.0) || (w[0] < 0.0 && w[1] >= 0.0))
        .count();

    crossings as f32 / (samples.len() - 1) as f32
}
