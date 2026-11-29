//! A stretch of sound.
use triq::prelude::*;

/// What a stretch of sound is, beside its samples. The samples are numbers from -1 to 1, frame
/// after frame, where a frame is one sample for each channel, all of one moment; this travels
/// with them as the message's header. A port that carries sound is `Output<[f32], Audio>`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ZeroCopySend, Fields)]
#[repr(C)]
#[type_name("Audio")]
pub struct Audio {
    /// Frames a second.
    pub rate: u32,
    /// Samples in a frame: 1 for one microphone, 2 for left and right.
    pub channels: u32,
    /// How many frames its source sent before this stretch. The stretch after it begins with
    /// [`Audio::next`], so whoever hears a later one knows how much was lost.
    pub first: u64,
}

impl Audio {
    /// How many frames so many samples are.
    pub fn frames(&self, samples: usize) -> usize {
        samples.checked_div(self.channels as usize).unwrap_or(0)
    }

    /// How long so many samples last.
    pub fn seconds(&self, samples: usize) -> f64 {
        self.frames(samples) as f64 / f64::from(self.rate)
    }

    /// The frame that the stretch after one of so many samples begins with.
    pub fn next(&self, samples: usize) -> u64 {
        self.first + self.frames(samples) as u64
    }

    /// The samples as one channel: each frame's mean. Samples that are no whole frame are left out.
    pub fn mono(&self, samples: &[f32]) -> Vec<f32> {
        let channels = self.channels as usize;
        let mean = |frame: &[f32]| frame.iter().sum::<f32>() / channels as f32;
        if channels == 0 { Vec::new() } else { samples.chunks_exact(channels).map(mean).collect() }
    }
}
