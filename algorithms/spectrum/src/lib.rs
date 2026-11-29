//! Which frequencies a sound is made of, and views of sound that draw it.
pub mod fourier;
mod heard;
mod scale;

pub use heard::Heard;
pub use scale::Frequencies;
