//! Sound as a message: its samples, one after another, and beside them what they are.
use std::time::{Duration, Instant};
use triq::prelude::*;
use triq_dsp_message_types::Audio;

#[derive(Ports)]
struct Source {
    sound: Output<[f32], Audio>,
}

#[derive(Ports)]
struct Listener {
    sound: Input<[f32], Audio>,
}

/// The next stretch of sound on `input`, with what came beside it. Panics if none comes within five seconds.
fn next(input: &Input<[f32], Audio>) -> triq::Result<(Vec<f32>, Audio)> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(sample) = input.recv()? {
            return Ok((sample.to_vec(), *sample.header()));
        }
        assert!(Instant::now() < deadline, "nothing arrived within five seconds");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_stretch_of_sound_is_its_samples_and_what_they_are() -> triq::Result {
    let rt = Runtime::new(&format!("sound{}", std::process::id()))?;
    let (source, listener): (Source, Listener) = (rt.attach("source")?, rt.attach("listener")?);
    // The port says what it carries, as any tool reads it: samples, and a header that is called Audio.
    let nodes = rt.inventory().nodes;
    let carried = &nodes.iter().find(|node| node.name == "source").expect("the source").outputs[0];
    assert_eq!(carried.port.message.to_string(), "f32[] + Audio");
    rt.connect("source/sound", "listener/sound")?;

    // Two channels at 48 kHz: three frames are six samples, left and right in turn.
    let stereo = Audio { rate: 48_000, channels: 2, first: 960 };
    let samples = [0.0, 0.5, 0.25, -0.5, 1.0, -1.0];
    source.sound.send_slice_with(&samples, stereo)?;
    let (heard, said) = next(&listener.sound)?;
    assert_eq!((heard.as_slice(), said), (samples.as_slice(), stereo));
    // How many frames that is, how long, and which frame the next stretch begins with if none is lost.
    assert_eq!(said.frames(heard.len()), 3);
    assert_eq!(said.seconds(heard.len()), 3.0 / 48_000.0);
    assert_eq!(said.next(heard.len()), 963);

    // A stretch with nothing in it, as a source with nothing to say may send, is a message as any other.
    source.sound.send_slice_with(&[], Audio { first: 963, ..stereo })?;
    assert_eq!(next(&listener.sound)?, (vec![], Audio { first: 963, ..stereo }));
    // A header that says no channels has no frames, whatever the samples.
    assert_eq!(Audio::default().frames(6), 0);
    Ok(())
}

#[test]
fn several_channels_are_mixed_to_one_by_their_mean() {
    let stereo = Audio { rate: 48_000, channels: 2, first: 0 };
    assert_eq!(stereo.mono(&[0.0, 0.5, 0.25, -0.75, 1.0, -1.0]), [0.25, -0.25, 0.0]);
    // One channel is as it is; and samples that are no whole frame are left out.
    let mono = Audio { channels: 1, ..stereo };
    assert_eq!(mono.mono(&[0.1, 0.2]), [0.1, 0.2]);
    assert_eq!(stereo.mono(&[0.5, 0.5, 1.0]), [0.5]);
    assert_eq!(Audio::default().mono(&[0.5, 0.5]), Vec::<f32>::new());
}
