mod support;

use support::fixtures::{dual_tone, rms, sine_wave, white_noise, zero_crossing_rate};

fn approx_eq(a: f32, b: f32, eps: f32) {
    assert!((a - b).abs() <= eps, "expected {a} ~= {b} (eps={eps})");
}

#[test]
fn synthetic_lengths_match_expected_sample_count() {
    let sr = 48_000;
    assert_eq!(sine_wave(440.0, 0.25, sr).len(), 12_000);
    assert_eq!(dual_tone(440.0, 880.0, 0.50, sr).len(), 24_000);
    assert_eq!(white_noise(42, 0.10, sr).len(), 4_800);
}

#[test]
fn white_noise_is_seed_deterministic() {
    let a = white_noise(123, 0.01, 48_000);
    let b = white_noise(123, 0.01, 48_000);
    let c = white_noise(124, 0.01, 48_000);

    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn helper_metrics_are_stable_for_reference_signals() {
    let sine = sine_wave(1_000.0, 0.02, 48_000);
    let tone = dual_tone(1_000.0, 3_000.0, 0.02, 48_000);

    approx_eq(rms(&sine), 0.565, 0.01);
    approx_eq(rms(&tone), 0.400, 0.02);

    let zcr_sine = zero_crossing_rate(&sine);
    let zcr_tone = zero_crossing_rate(&tone);

    assert!(zcr_sine > 0.03 && zcr_sine < 0.05);
    assert!(zcr_tone > zcr_sine);
}
