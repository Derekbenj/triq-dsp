//! The transform, against what it is by definition and against sounds whose frequencies are known.
use std::f32::consts::TAU;
use triq_algorithm_spectrum::fourier::{Complex, amplitudes, decibels, frequency, peak, transform};

/// So many samples of a sine: of that frequency and loudness, at that many frames a second.
fn sine(hz: f32, loud: f32, rate: u32, count: usize) -> Vec<f32> {
    (0..count).map(|at| loud * (TAU * hz * at as f32 / rate as f32).sin()).collect()
}

#[test]
fn the_transform_is_what_it_is_by_definition() {
    // Sixteen numbers that are nothing in particular.
    let values: Vec<Complex> = (0..16)
        .map(|at| Complex { re: ((at * 7 + 3) % 11) as f32 - 5.0, im: ((at * 5 + 1) % 7) as f32 - 3.0 })
        .collect();
    // By definition, each number of the transform is the sum of all of them, each turned by
    // as much as its place and the number's own say.
    let by_definition = |k: usize| {
        let turned = values.iter().enumerate().map(|(n, value)| {
            let (sin, cos) = (-TAU * (k * n) as f32 / 16.0).sin_cos();
            (value.re * cos - value.im * sin, value.re * sin + value.im * cos)
        });
        turned.fold((0.0, 0.0), |sum, part| (sum.0 + part.0, sum.1 + part.1))
    };
    let mut transformed = values.clone();
    transform(&mut transformed);
    for (k, found) in transformed.iter().enumerate() {
        let (re, im) = by_definition(k);
        assert!((found.re - re).abs() < 1e-3 && (found.im - im).abs() < 1e-3, "{k}: {found:?} is not {re}, {im}");
    }

    // One number alone, at the start, is every frequency alike; and numbers that are all the
    // same are no frequency but none.
    let mut alone = vec![Complex::default(); 8];
    alone[0].re = 1.0;
    transform(&mut alone);
    assert!(alone.iter().all(|each| (each.re - 1.0).abs() < 1e-6 && each.im.abs() < 1e-6), "{alone:?}");
    let mut same = vec![Complex { re: 2.0, im: 0.0 }; 8];
    transform(&mut same);
    assert!((same[0].re - 16.0).abs() < 1e-5 && same[1..].iter().all(|each| each.re.abs() < 1e-5), "{same:?}");
}

#[test]
fn a_sine_is_one_peak_at_its_frequency_and_as_loud_as_it_is() {
    // 1024 samples at 48 kHz hold 64 whole waves of 3 kHz.
    let (rate, size) = (48_000, 1024);
    assert_eq!(frequency(64, size, rate), 3000.0);
    let heard = amplitudes(&sine(3000.0, 0.5, rate, size));
    assert_eq!(heard.len(), size / 2 + 1, "from no frequency to half the rate");
    assert!((heard[64] - 0.5).abs() < 1e-3, "{}", heard[64]);
    // The stretch is weighed so that its ends fade, which spreads a frequency over its two
    // neighbours, half as loud each, and over nothing else.
    assert!((heard[63] - 0.25).abs() < 1e-3 && (heard[65] - 0.25).abs() < 1e-3, "{} {}", heard[63], heard[65]);
    let elsewhere = heard.iter().enumerate().filter(|(bin, _)| bin.abs_diff(64) > 1).map(|(_, loud)| *loud);
    assert!(elsewhere.fold(0.0, f32::max) < 1e-4);

    // Loudness in decibels: 0 for as loud as can be, 6 less for each halving, and no less than -200.
    assert!((decibels(1.0) - 0.0).abs() < 1e-4 && (decibels(0.5) + 6.0206).abs() < 1e-3);
    assert_eq!(decibels(0.0), -200.0);

    // Two sines and a steady push are three peaks, each as loud as it is.
    let both: Vec<f32> = sine(3000.0, 0.5, rate, size)
        .iter()
        .zip(sine(9000.0, 0.125, rate, size))
        .map(|(low, high)| low + high + 0.25)
        .collect();
    let heard = amplitudes(&both);
    assert!((heard[64] - 0.5).abs() < 1e-3 && (heard[192] - 0.125).abs() < 1e-3 && (heard[0] - 0.25).abs() < 1e-3);
}

#[test]
fn the_loudest_frequency_is_found_between_the_ones_the_transform_tells_apart() {
    // 4096 samples at 48 kHz tell frequencies apart that are 11.7 Hz from each other. A sine
    // of 1000 Hz is between two of them, and is found to within a hertz, and nearly as loud as it is.
    let (rate, size) = (48_000, 4096);
    let heard = amplitudes(&sine(1000.0, 0.5, rate, size));
    let (bin, loud) = peak(&heard, 1, size / 2).expect("a peak");
    let hz = bin * rate as f32 / size as f32;
    assert!((hz - 1000.0).abs() < 1.0, "{hz}");
    assert!((decibels(loud) - decibels(0.5)).abs() < 0.5, "{}", decibels(loud));
    // It is looked for among the frequencies that are asked for: above 2 kHz there is none here.
    let (bin, loud) = peak(&heard, 180, size / 2).expect("the loudest of what there is");
    assert!(bin >= 180.0 && loud < 1e-3, "{bin} {loud}");
    assert_eq!(peak(&heard, 10, 10), None);
    assert_eq!(peak(&[], 0, 4), None);
}

#[test]
fn a_stretch_that_is_no_power_of_two_long_is_heard_by_its_end() {
    // The transform takes 2, 4, 8 and so on numbers. Of a stretch of another length, the
    // newest that many are taken: here 1024 of 1500, which hold the 3 kHz that the first 476 do not.
    let mut stretch = vec![0.0; 476];
    stretch.extend(sine(3000.0, 0.5, 48_000, 1024));
    let heard = amplitudes(&stretch);
    assert_eq!(heard.len(), 513);
    assert!((heard[64] - 0.5).abs() < 1e-3, "{}", heard[64]);
    assert_eq!(amplitudes(&[]), Vec::<f32>::new());
}

// ------------------------------- Tests added after ChatGPT conversation

#[test]
fn transform_matches_dft_across_many_sizes() {
    for size in [2usize, 4, 8, 16, 32, 64, 128, 256] {
        let input: Vec<Complex> =
            (0..size).map(|n| Complex { re: (n as f32 * 0.31).sin(), im: (n as f32 * 0.73).cos() }).collect();

        let mut actual = input.clone();
        transform(&mut actual);

        for (k, found) in actual.iter().enumerate() {
            let mut re = 0.0f64;
            let mut im = 0.0f64;

            for (n, x) in input.iter().enumerate() {
                let angle = -std::f64::consts::TAU * k as f64 * n as f64 / size as f64;

                let (sin, cos) = angle.sin_cos();

                re += x.re as f64 * cos - x.im as f64 * sin;

                im += x.re as f64 * sin + x.im as f64 * cos;
            }

            assert!((found.re as f64 - re).abs() < 1e-3, "size={size}, bin={k}, real");

            assert!((found.im as f64 - im).abs() < 1e-3, "size={size}, bin={k}, imaginary");
        }
    }
}

#[test]
fn nyquist_frequency_is_not_doubled() {
    let size = 1024;

    let samples: Vec<f32> = (0..size).map(|n| if n % 2 == 0 { 0.75 } else { -0.75 }).collect();

    let heard = amplitudes(&samples);

    assert!((heard[size / 2] - 0.75).abs() < 1e-4);
}

#[test]
fn peak_is_accurate_across_a_frequency_bin() {
    let rate = 48_000;
    let size = 4096;
    let spacing = rate as f32 / size as f32;

    for step in -49..=49 {
        let expected_bin = 85.0 + step as f32 / 100.0;
        let expected_hz = expected_bin * spacing;

        let samples = sine(expected_hz, 0.5, rate, size);

        let heard = amplitudes(&samples);

        let (bin, loud) = peak(&heard, 1, size / 2).unwrap();

        assert!((bin - expected_bin).abs() < 0.02, "expected bin {expected_bin}, found {bin}");

        assert!((loud - 0.5).abs() < 0.01, "expected amplitude 0.5, found {loud}");
    }
}

#[test]
#[should_panic(expected = "power of two")]
fn transform_rejects_invalid_lengths() {
    let mut values = vec![Complex::default(); 3];

    transform(&mut values);
}

#[test]
fn one_complex_value_transforms_to_itself() {
    let original = Complex { re: 2.0, im: 3.0 };

    let mut values = [original];

    transform(&mut values);

    assert_eq!(values[0], original);
}

#[test]
fn one_audio_sample_retains_its_dc_amplitude() {
    assert_eq!(amplitudes(&[0.75]), vec![0.75]);
}

// Tests for numerical robustness

#[test]
fn the_transform_preserves_energy() {
    for size in [2usize, 8, 64, 256, 1024, 4096] {
        let mut values: Vec<Complex> =
            (0..size).map(|n| Complex { re: (n as f32 * 0.31).sin(), im: (n as f32 * 0.73).cos() }).collect();

        let energy_before: f64 = values.iter().map(|x| (x.re as f64).powi(2) + (x.im as f64).powi(2)).sum();

        transform(&mut values);

        let energy_after: f64 =
            values.iter().map(|x| (x.re as f64).powi(2) + (x.im as f64).powi(2)).sum::<f64>() / size as f64;

        let relative_error = (energy_before - energy_after).abs() / energy_before;

        assert!(relative_error < 1e-5, "size={size}, relative error={relative_error}");
    }
}

#[test]
fn real_signals_have_conjugate_symmetric_transforms() {
    let size = 2048;

    let mut values: Vec<Complex> =
        (0..size).map(|n| Complex { re: (n as f32 * 0.17).sin() + 0.3 * (n as f32 * 0.71).cos(), im: 0.0 }).collect();

    transform(&mut values);

    assert!(values[0].im.abs() < 1e-3);
    assert!(values[size / 2].im.abs() < 1e-3);

    for k in 1..size / 2 {
        let positive = values[k];
        let negative = values[size - k];

        assert!((positive.re - negative.re).abs() < 1e-3, "real component at bin {k}");

        assert!((positive.im + negative.im).abs() < 1e-3, "imaginary component at bin {k}");
    }
}

#[test]
fn the_transform_is_linear() {
    let size = 256;
    let a = 0.7;
    let b = -1.3;

    let mut x: Vec<Complex> = (0..size).map(|n| Complex { re: (n as f32 * 0.2).sin(), im: 0.0 }).collect();

    let mut y: Vec<Complex> = (0..size).map(|n| Complex { re: (n as f32 * 0.9).cos(), im: 0.0 }).collect();

    let mut combined: Vec<Complex> =
        x.iter().zip(&y).map(|(x, y)| Complex { re: a * x.re + b * y.re, im: a * x.im + b * y.im }).collect();

    transform(&mut x);
    transform(&mut y);
    transform(&mut combined);

    for k in 0..size {
        let expected_re = a * x[k].re + b * y[k].re;
        let expected_im = a * x[k].im + b * y[k].im;

        assert!((combined[k].re - expected_re).abs() < 1e-3);
        assert!((combined[k].im - expected_im).abs() < 1e-3);
    }
}

#[test]
fn the_transform_preserves_phase() {
    let size = 1024;
    let bin = 32;

    let mut cosine: Vec<Complex> = (0..size)
        .map(|n| {
            let angle = std::f32::consts::TAU * bin as f32 * n as f32 / size as f32;

            Complex { re: angle.cos(), im: 0.0 }
        })
        .collect();

    let mut sine: Vec<Complex> = (0..size)
        .map(|n| {
            let angle = std::f32::consts::TAU * bin as f32 * n as f32 / size as f32;

            Complex { re: angle.sin(), im: 0.0 }
        })
        .collect();

    transform(&mut cosine);
    transform(&mut sine);

    let expected = size as f32 / 2.0;

    assert!((cosine[bin].re - expected).abs() < 1e-2);
    assert!(cosine[bin].im.abs() < 1e-2);

    assert!(sine[bin].re.abs() < 1e-2);
    assert!((sine[bin].im + expected).abs() < 1e-2);
}

#[test]
fn silence_contains_no_frequency_amplitudes() {
    for size in [1, 2, 64, 1024, 2048, 4096] {
        let samples = vec![0.0; size];
        let heard = amplitudes(&samples);

        assert_eq!(heard.len(), size / 2 + 1);

        for amplitude in heard {
            assert_eq!(amplitude, 0.0);
            assert_eq!(decibels(amplitude), -200.0);
        }
    }
}

#[test]
fn decibels_follow_logarithmic_amplitude_scaling() {
    let cases = [(1.0, 0.0), (10.0, 20.0), (0.1, -20.0), (0.01, -40.0), (0.001, -60.0), (0.5, -6.0206), (2.0, 6.0206)];

    for (amplitude, expected) in cases {
        assert!((decibels(amplitude) - expected).abs() < 1e-3, "amplitude={amplitude}");
    }

    assert_eq!(decibels(0.0), -200.0);
    assert_eq!(decibels(1e-15), -200.0);
}

#[test]
fn frequency_bins_span_dc_to_nyquist() {
    for rate in [8000u32, 44100, 48000, 96000, 192000] {
        for size in [256usize, 1024, 2048, 4096] {
            assert_eq!(frequency(0, size, rate), 0.0);

            assert_eq!(frequency(size / 2, size, rate), rate as f32 / 2.0);

            assert_eq!(frequency(size / 4, size, rate), rate as f32 / 4.0);

            assert_eq!(frequency(1, size, rate), rate as f32 / size as f32);
        }
    }
}

#[test]
fn a_peak_exactly_between_two_bins_is_interpolated() {
    let spectrum = [0.17, 0.849, 0.849, 0.17];

    let (bin, loud) = peak(&spectrum, 0, spectrum.len()).unwrap();

    assert!((bin - 1.5).abs() < 1e-4, "expected bin 1.5, found {bin}");

    assert!((loud - 1.0).abs() < 0.01, "expected amplitude 1.0, found {loud}");
}

#[test]
fn silence_does_not_produce_an_interpolated_peak() {
    let spectrum = [0.0; 5];

    let (bin, loud) = peak(&spectrum, 1, 4).unwrap();

    assert_eq!(loud, 0.0);
    assert_eq!(bin.fract(), 0.0);
}

#[test]
fn a_flat_spectrum_is_not_interpolated() {
    let spectrum = [0.5; 5];

    let (bin, loud) = peak(&spectrum, 1, 4).unwrap();

    assert_eq!(loud, 0.5);
    assert_eq!(bin.fract(), 0.0);
}

#[test]
fn a_half_bin_peak_is_found_from_either_side() {
    let spectrum = [0.17, 0.849, 0.849, 0.17];

    let left = peak(&spectrum, 1, 2).unwrap();
    let right = peak(&spectrum, 2, 3).unwrap();

    assert!((left.0 - 1.5).abs() < 1e-4);
    assert!((right.0 - 1.5).abs() < 1e-4);

    assert!((left.1 - right.1).abs() < 1e-4);
}
