//! This computer's microphones as triq nodes.
//!
//! A program asks this crate for one thing, in one call: [`offer`] puts `microphone` nodes on
//! the program's runtime. Each sends what one microphone hears, as
//! `triq_dsp_message_types::Audio` beside its samples, and only while its setting `listening`
//! is true: a node does not listen as it is made.
//!
//! [`Listeners`] is the nodes, whatever the microphones are: [`SystemMicrophones`] for the
//! computer's own, pretend ones in tests.
mod listeners;
mod system;

pub use listeners::{Format, Listeners, MICROPHONE, MicrophoneParams, MicrophonePorts, Microphones, Open};
pub use system::{Listened, SystemMicrophones};

/// Offer the microphones of this computer as `microphone` nodes of `runtime`.
///
/// Call it on the program's main thread, and keep that thread for what it returns:
/// [`Listeners::run`] to the end of the program, or [`Listeners::step`] from a loop of the
/// program's own. No microphone is opened by this: a node opens one when it is told to listen.
pub fn offer(runtime: &triq::Runtime) -> triq::Result<Listeners<'_, SystemMicrophones>> {
    Listeners::new(runtime, SystemMicrophones::default())
}
