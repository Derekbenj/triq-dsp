//! Which frequencies a sound is made of, and views of sound that draw it.
pub mod fourier;
mod heard;
mod scale;
mod spectrum;
mod view;
mod waveform;

pub use heard::Heard;
pub use scale::{Frequencies, Loudness};
pub use spectrum::{SPECTRUM, Spectrum, SpectrumParams};
pub use view::{Picture, SoundPorts, SoundViews};
pub use waveform::{WAVEFORM, Waveform, WaveformParams, envelope};

/// Every waveform view of one program, and every spectrum view.
pub type WaveformViews = SoundViews<Waveform>;
pub type SpectrumViews = SoundViews<Spectrum>;
