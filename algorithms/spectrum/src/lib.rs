//! Which frequencies a sound is made of, and views of sound that draw it.
pub mod fourier;
mod heard;
mod scale;
mod spectrogram;
mod spectrum;
mod view;
mod waveform;

pub use heard::Heard;
pub use scale::{Frequencies, Loudness};
pub use spectrogram::{SPECTROGRAM, Spectrogram, SpectrogramParams, heat};
pub use spectrum::{SPECTRUM, Spectrum, SpectrumParams};
pub use view::{Picture, SoundPorts, SoundViews};
pub use waveform::{WAVEFORM, Waveform, WaveformParams, envelope};

/// Every view of one kind in a program: of sound as it is, of its frequencies, and of how
/// those change.
pub type WaveformViews = SoundViews<Waveform>;
pub type SpectrumViews = SoundViews<Spectrum>;
pub type SpectrogramViews = SoundViews<Spectrogram>;
