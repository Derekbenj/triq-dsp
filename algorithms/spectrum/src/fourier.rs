//! Which frequencies a stretch of sound is made of: the Fourier transform, as plain arithmetic.
//!
//! It is written out here, and not taken from a crate, so that it can be read and changed:
//! it is the radix-2 transform, which takes a power of two many numbers and does its work in
//! as many passes as that power.
use std::f32::consts::TAU;

/// A number of two parts, as the transform works with: what is in step with a wave, and what
/// is a quarter of a wave behind it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Complex {
    pub re: f32, // what is in step with the wave
    pub im: f32,
}

/// The transform of some numbers, in their place: after it, the number at each place says how
/// much the numbers had of the wave that turns that many times over all of them.
///
/// There must be a power of two of them: it halves them again and again. First the numbers
/// are put in the order the halving leaves them in, which is each place's bits backwards;
/// then pairs of them are added and taken from each other, the second of a pair turned first,
/// in runs of two, of four, of eight, until one run is all of them.
pub fn transform(values: &mut [Complex]) {
    let size = values.len();
    if size < 2 {
        return;
    }
    assert!(size.is_power_of_two(), "the transform takes a power of two of numbers, and {size} is none");
    let bits = size.trailing_zeros();
    for at in 0..size {
        let backwards = at.reverse_bits() >> (usize::BITS - bits);
        if at < backwards {
            values.swap(at, backwards);
        }
    }
    //this is crazy;
    debug_assert!(bits > 0, "two numbers or more have a bit to turn round");
    // Every turn there is: so many of them make half a turn backwards.
    let turns: Vec<(f32, f32)> = (0..size / 2).map(|at| (-TAU * at as f32 / size as f32).sin_cos()).collect();
    let mut half = 1;
    while half < size {
        for run in (0..size).step_by(2 * half) {
            for at in 0..half {
                let (sin, cos) = turns[at * (size / 2 / half)];
                let (first, second) = (values[run + at], values[run + at + half]);
                let turned = Complex { re: second.re * cos - second.im * sin, im: second.re * sin + second.im * cos };
                values[run + at] = Complex { re: first.re + turned.re, im: first.im + turned.im };
                values[run + at + half] = Complex { re: first.re - turned.re, im: first.im - turned.im };
            }
        }
        half *= 2;
    }
}

/// How loud each frequency is in a stretch of sound: from no frequency at all, which is a
/// steady push, up to half the rate, in steps of the rate over the length of the stretch. A
/// sine reads as loud as it is: 1 for one that reaches from -1 to 1.
///
/// The stretch is weighed first so that it fades in and out, by a Hann window: without that,
/// a wave that does not fit the stretch a whole number of times would be smeared over every
/// frequency. Weighed, it is spread over its two neighbours and no further.
///
/// Of a stretch that is no power of two long, the newest power of two many samples are taken.
pub fn amplitudes(samples: &[f32]) -> Vec<f32> {
    if samples.len() == 1 {
        return vec![samples[0].abs()];
    }

    let size = if samples.is_empty() { 0 } else { 1 << samples.len().ilog2() };
    let newest = &samples[samples.len() - size..];
    let weight = |at: usize| 0.5 - 0.5 * (TAU * at as f32 / size as f32).cos();
    let mut values: Vec<Complex> =
        newest.iter().enumerate().map(|(at, sample)| Complex { re: sample * weight(at), im: 0.0 }).collect();
    transform(&mut values);
    // What all the weights come to: a sine has half of it at its frequency, and a steady push all.
    let weights = size as f32 / 2.0;
    let loud = |(at, value): (usize, &Complex)| {
        let all = value.re.hypot(value.im) / weights;
        if at == 0 || at == size / 2 { all } else { 2.0 * all }
    };
    values.iter().take(size / 2 + 1).enumerate().map(loud).collect()
}

/// The frequency that a place in the transform of so many samples is, at that rate.
pub fn frequency(place: usize, size: usize, rate: u32) -> f32 {
    place as f32 * rate as f32 / size as f32
}

/// Loudness in decibels: 0 for 1, 6 less for each halving, and no less than -200.
pub fn decibels(loud: f32) -> f32 {
    (20.0 * loud.log10()).max(-200.0)
}

/// The loudest of some frequencies, among the places from `from` up to `to`: where it is, as a
/// place that may lie between two, and how loud. None where there is no place to look at.
///
/// A sine between two places is spread over both. In a stretch weighed as [`amplitudes`]
/// weighs it, how loud the louder neighbour is beside the loudest place says just how far
/// towards it the sine lies, and how much louder it is than the place reads: that finds a
/// frequency many times finer than the places are apart. It is done where the loudest place
/// is louder than both its neighbours; any other is the edge of something louder outside.
pub fn peak(amplitudes: &[f32], from: usize, to: usize) -> Option<(f32, f32)> {
    let to = to.min(amplitudes.len());
    let at = (from..to).max_by(|one, other| amplitudes[*one].total_cmp(&amplitudes[*other]))?;
    let here = amplitudes[at];
    let (before, after) = (at.checked_sub(1).and_then(|at| amplitudes.get(at)), amplitudes.get(at + 1));
    match (before, after) {
        (Some(before), Some(after))
            if here > 0.0 && *before <= here && *after <= here && (*before < here || *after < here) =>
        {
            let (beside, towards) = if after > before { (*after, 1.0) } else { (*before, -1.0) };
            let beside = beside / here;
            let aside = ((2.0 * beside - 1.0) / (beside + 1.0)).clamp(0.0, 0.5);
            let turn = std::f32::consts::PI * aside;
            let louder = if aside < 1e-4 { 1.0 } else { turn * (1.0 - aside * aside) / turn.sin() };
            Some((at as f32 + towards * aside, here * louder))
        }
        _ => Some((at as f32, here)),
    }
}
