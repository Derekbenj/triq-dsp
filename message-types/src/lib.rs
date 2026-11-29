//! The messages that triq nodes for sound send each other.
//!
//! A message is kept here, and not with the crate that sends it, so that the crate that hears
//! it needs nothing of the sender's: a view takes sound whether it comes from a microphone or
//! from a file. A message is plain data and depends on nothing but triq.
//!
//! | File | The messages |
//! | --- | --- |
//! | `audio.rs` | [`Audio`]: what a stretch of sound is, beside its samples |
mod audio;

pub use audio::Audio;
