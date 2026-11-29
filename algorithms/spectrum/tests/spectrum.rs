//! The view of which frequencies a sound is made of, drawn without a window, with the test
//! sending sound to it.
#[path = "support/window.rs"]
mod window;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use triq::prelude::*;
use triq_algorithm_spectrum::{SPECTRUM, SpectrumViews};
use window::*;

#[test]
fn a_spectrum_view_shows_how_loud_each_frequency_of_the_sound_is() -> triq::Result {
    let rt = Runtime::new(&unique("spectrum"))?;
    let source: Source = rt.attach("source")?;
    let mut harness = window(|window| SpectrumViews::new(&rt, window), [900.0, 420.0]);
    harness.step();
    let factory = rt.inventory().factories.into_iter().find(|factory| factory.kind == SPECTRUM).expect("the kind");
    let as_made = json!({
        "size": 4096, "lowest_hz": 20.0, "highest_hz": 20000.0, "log_frequency": true,
        "floor_db": -120.0, "ceiling_db": 0.0, "smoothing": 0.5,
    });
    assert_eq!(factory.params, as_made);
    // One that shows each transform as it is, with nothing of the ones before in it.
    rt.spawn_kind(SPECTRUM, "fine", Placement::Dedicated, json!({ "smoothing": 0.0 }))?;
    rt.connect("source/sound", "fine/sound")?;
    assert!(until_shows(&mut harness, "nothing heard yet"), "{:?}", written(&harness));

    // The transform takes 4096 samples: with fewer heard, it says how many it has.
    let next = play(&source, 1000.0, 0.5, 0, 0.05)?;
    assert!(until_shows(&mut harness, "2400 of 4096 samples heard"), "{:?}", written(&harness));
    // With enough, the loudest frequency is the sine's own, as loud as the sine is: found
    // finer than the 11.7 Hz that 4096 samples at 48 kHz tell apart.
    let next = play(&source, 1000.0, 0.5, next, 0.3)?;
    assert!(until_shows(&mut harness, "loudest 1000.0 Hz at -6.0 dB"), "{:?}", written(&harness));
    assert!(shows(&harness, "4096 samples") && shows(&harness, "11.7 Hz apart"), "{:?}", written(&harness));
    picture(&mut harness, "spectrum.png");

    // With the pointer over it, it says the frequency under the pointer and how loud that is.
    let under = harness.get_by_label_contains("loudest").rect();
    harness.hover_at(under.left_bottom() + egui::vec2(300.0, 150.0));
    assert!(until_shows(&mut harness, "pointer "), "{:?}", written(&harness));
    harness.remove_cursor();

    // More samples tell frequencies apart that are nearer each other: 16384 of them, 2.9 Hz.
    rt.set_params("fine", json!({ "size": 16384, "smoothing": 0.0, "log_frequency": false, "highest_hz": 4000.0 }))?;
    play(&source, 2501.5, 0.25, next, 0.6)?;
    assert!(until_shows(&mut harness, "loudest 2501.5 Hz at -12.0 dB"), "{:?}", written(&harness));
    assert!(shows(&harness, "2.9 Hz apart"), "{:?}", written(&harness));
    picture(&mut harness, "spectrum-fine.png");

    // Settings that cannot be are refused, each with what is wrong with it, and the view stays as it was.
    for wrong in [
        json!({ "size": 3000 }),
        json!({ "size": 32 }),
        json!({ "size": 131072 }),
        json!({ "lowest_hz": 500.0, "highest_hz": 400.0 }),
        json!({ "floor_db": 0.0, "ceiling_db": -20.0 }),
        json!({ "smoothing": 1.0 }),
        json!({ "points": 4096 }),
    ] {
        assert!(rt.set_params("fine", wrong.clone()).is_err(), "{wrong} is taken");
    }
    harness.run_steps(2);
    assert!(shows(&harness, "16384 samples"), "{:?}", written(&harness));
    Ok(())
}
