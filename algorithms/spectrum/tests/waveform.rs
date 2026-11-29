//! The view of sound as it is, drawn without a window, with the test sending sound to it.
#[path = "support/window.rs"]
mod window;
use serde_json::json;
use triq::prelude::*;
use triq_algorithm_spectrum::{WAVEFORM, WaveformViews, envelope};
use window::*;

#[test]
fn the_sound_under_each_point_across_is_drawn_from_its_lowest_to_its_highest() {
    // Eight samples over four points: two under each.
    let samples = [0.0, 1.0, -1.0, 0.5, 0.25, 0.75, -0.5, 0.0];
    assert_eq!(envelope(&samples, 4), [(0.0, 1.0), (-1.0, 0.5), (0.25, 0.75), (-0.5, 0.0)]);
    // Where they do not go evenly, each sample is still under one point, and each point has some.
    assert_eq!(envelope(&[0.1, 0.2, 0.3, 0.4, 0.5], 2), [(0.1, 0.2), (0.3, 0.5)]);
    // Fewer samples than points: each is a point of its own.
    assert_eq!(envelope(&[0.5, -0.5], 4), [(0.5, 0.5), (-0.5, -0.5)]);
    assert_eq!(envelope(&[], 4), []);
    assert_eq!(envelope(&samples, 0), []);
}

#[test]
fn a_waveform_view_draws_the_newest_of_the_sound_it_hears_and_says_how_loud_it_is() -> triq::Result {
    let rt = Runtime::new(&unique("wave"))?;
    let source: Source = rt.attach("source")?;
    let mut harness = window(|window| WaveformViews::new(&rt, window), [900.0, 300.0]);
    harness.step();
    // The kind is offered once the window has its views, and says what it can be told.
    let factory = rt.inventory().factories.into_iter().find(|factory| factory.kind == WAVEFORM).expect("the kind");
    assert_eq!(factory.params, json!({ "seconds": 2.0, "gain": 1.0 }));
    rt.spawn_kind(WAVEFORM, "wave", Placement::Dedicated, json!({ "seconds": 0.5 }))?;
    rt.connect("source/sound", "wave/sound")?;
    assert!(until_shows(&mut harness, "nothing heard yet"), "{:?}", written(&harness));

    // Half a second of a sine that is half as loud as can be: 6 dB under that at its
    // highest, and 3 dB less than that over the whole of it.
    let next = play(&source, 440.0, 0.5, 0, 0.5)?;
    assert!(until_shows(&mut harness, "peak -6.0 dB"), "{:?}", written(&harness));
    assert!(shows(&harness, "48000 Hz") && shows(&harness, "1 channel"), "{:?}", written(&harness));
    assert!(shows(&harness, "rms -9.0 dB") && shows(&harness, "0.50 s"), "{:?}", written(&harness));
    assert!(!shows(&harness, "lost"), "{:?}", written(&harness));
    picture(&mut harness, "waveform.png");
    // It shows the newest: quieter sound takes the place of the louder as it comes.
    let next = play(&source, 440.0, 0.125, next, 0.5)?;
    assert!(until_shows(&mut harness, "peak -18.1 dB"), "{:?}", written(&harness));

    // A stretch that is missing is said.
    play(&source, 440.0, 0.125, next + 4800, 0.1)?;
    assert!(until_shows(&mut harness, "4800 frames lost"), "{:?}", written(&harness));

    // Settings that cannot be are refused, and the view stays as it was.
    assert!(rt.set_params("wave", json!({ "seconds": 0.0 })).is_err());
    assert!(rt.set_params("wave", json!({ "gain": -1.0 })).is_err());
    assert!(rt.set_params("wave", json!({ "length": 3.0 })).is_err());
    rt.set_params("wave", json!({ "seconds": 0.25, "gain": 4.0 }))?;
    play(&source, 440.0, 0.125, 0, 0.3)?;
    assert!(until_shows(&mut harness, "0.25 s"), "{:?}", written(&harness));
    Ok(())
}
