//! Which frequencies a sound is made of, and views of sound that draw it.
//!
//! A program asks this crate for one thing, in one call: [`views`] adds three kinds of view
//! to the program's window of views. Each has one input, `sound`, which takes what a
//! microphone node sends, or anything else that sends `f32[] + Audio`.
//!
//! | Kind | What it draws | File |
//! | --- | --- | --- |
//! | `waveform` | the newest of the sound as it is, with how loud it is | `waveform.rs` |
//! | `spectrum` | how loud each frequency is in the newest of it | `spectrum.rs` |
//! | `spectrogram` | how that changes: time across, frequency up, louder brighter | `spectrogram.rs` |
//!
//! The arithmetic is apart from the drawing, and plain: [`fourier`] is the transform, written
//! out, and what is made of it; `heard.rs` what a view keeps of the sound it hears; `scale.rs`
//! where a frequency and a loudness are drawn. `view.rs` is what the three have in common: a
//! view is a node the runtime runs, which takes every stretch as it arrives into its
//! [`Picture`], and the window draws the pictures.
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

/// Add the views of sound to a window of views: `waveform`, `spectrum` and `spectrogram`.
pub fn views(views: &mut triq_views::Views) -> triq::Result {
    views.add(WaveformViews::new(views.runtime(), views.window())?);
    views.add(SpectrumViews::new(views.runtime(), views.window())?);
    views.add(SpectrogramViews::new(views.runtime(), views.window())?);
    Ok(())
}
