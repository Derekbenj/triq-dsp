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
