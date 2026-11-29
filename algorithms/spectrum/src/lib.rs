//! Which frequencies a sound is made of, and views of sound that draw it.
pub mod fourier;
mod heard;
mod scale;
mod view;
mod waveform;

pub use heard::Heard;
pub use scale::Frequencies;
pub use view::{Picture, SoundPorts, SoundViews};
pub use waveform::{WAVEFORM, Waveform, WaveformParams, envelope};

/// Every waveform view of one program.
pub type WaveformViews = SoundViews<Waveform>;
