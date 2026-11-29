//! What a view keeps of the sound it hears.
use std::collections::VecDeque;
use triq_dsp_message_types::Audio;

/// The newest of the sound a view has heard, as one channel, and what that sound is.
#[derive(Debug, Default)]
pub struct Heard {
    /// Frames a second, and samples in a frame, as the newest stretch said: 0 before any.
    pub rate: u32,
    pub channels: u32,
    /// How many frames were taken in all, and how many are known to be missing between them.
    pub taken: u64,
    pub lost: u64,
    /// The newest samples, the oldest of them first.
    samples: VecDeque<f32>,
    /// The frame the next stretch begins with, if nothing is lost before it.
    next: Option<u64>,
}

impl Heard {
    /// Take a stretch in, and keep no more than the newest `keep` samples. Sound at another
    /// rate, or of another number of channels, is other sound: what was kept is let go.
    pub fn take(&mut self, samples: &[f32], said: Audio, keep: usize) {
        if (said.rate, said.channels) != (self.rate, self.channels) {
            (self.rate, self.channels, self.next) = (said.rate, said.channels, None);
            self.samples.clear();
        }
        // A stretch that begins after the last ended says how much is missing. One that
        // begins before is a source that began again.
        self.lost += self.next.map_or(0, |next| said.first.saturating_sub(next));
        self.next = Some(said.next(samples.len()));
        let one = said.mono(samples);
        self.taken += one.len() as u64;
        self.samples.extend(one);
        let over = self.samples.len().saturating_sub(keep);
        self.samples.drain(..over);
    }

    /// The newest `count` samples that are kept, or as many as there are, the oldest first.
    pub fn newest(&self, count: usize) -> Vec<f32> {
        self.samples.iter().skip(self.samples.len().saturating_sub(count)).copied().collect()
    }

    /// How many samples are kept.
    pub fn kept(&self) -> usize {
        self.samples.len()
    }
}
