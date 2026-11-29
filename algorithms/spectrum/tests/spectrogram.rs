//! The view of how the frequencies of a sound change, drawn without a window, with the test
//! sending sound to it.
#[path = "support/window.rs"]
mod window;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use triq::prelude::*;
use triq_algorithm_spectrum::{Picture, SPECTROGRAM, Spectrogram, SpectrogramParams, SpectrogramViews, heat};
use triq_dsp_message_types::Audio;
use window::*;

/// The place of a column that is loudest: which frequency it is, counted in steps of the transform.
fn loudest(column: &[f32]) -> usize {
    (0..column.len()).max_by(|one, other| column[*one].total_cmp(&column[*other])).expect("a column")
}

#[test]
fn a_column_is_made_for_every_quarter_of_a_transform_that_is_heard() -> triq::Result {
    // Without a window or a node: the picture itself, given sound a stretch at a time.
    let mut fall = Spectrogram::default();
    fall.set(SpectrogramParams { seconds: 1.0, ..Default::default() })?;
    let mono = Audio { rate: RATE, channels: 1, first: 0 };
    let hear = |fall: &mut Spectrogram, hz: f32, first: u64, frames: usize| {
        fall.take(&sine(hz, 0.5, first, frames), Audio { first, ..mono });
        first + frames as u64
    };
    // A transform takes 2048 samples, and a column is made every 512: none before 2048 are heard.
    let next = hear(&mut fall, 1000.0, 0, 2047);
    assert_eq!(fall.columns().count(), 0);
    let next = hear(&mut fall, 1000.0, next, 1);
    assert_eq!(fall.columns().count(), 1);
    // However the sound is cut into stretches: here one of 3000 samples, which is five columns
    // and most of a sixth.
    let next = hear(&mut fall, 1000.0, next, 3000);
    assert_eq!(fall.columns().count(), 6);
    // Each column is how loud every frequency was, in decibels: 1025 of them, 23.4 Hz apart,
    // of which the loudest is the sine's.
    assert!(fall.columns().all(|column| column.len() == 1025 && loudest(column) == 43));
    assert!(fall.columns().all(|column| (column[43] - -7.0).abs() < 1.5), "{:?}", fall.columns().next().map(|c| c[43]));

    // No more columns are kept than its seconds hold: 94 of them are a second at 48 kHz.
    let next = hear(&mut fall, 3000.0, next, 3 * RATE as usize);
    assert_eq!(fall.columns().count(), 94);
    assert!(fall.columns().all(|column| loudest(column) == 128));
    // Sound at another rate is other sound: what was shown of the first is let go.
    fall.take(&[0.0; 512], Audio { rate: 44_100, channels: 1, first: next });
    assert_eq!(fall.columns().count(), 0);
    Ok(())
}

#[test]
fn louder_is_brighter() {
    let light = |place: f32| {
        let colour = heat(place);
        u32::from(colour.r()) + u32::from(colour.g()) + u32::from(colour.b())
    };
    let steps: Vec<u32> = (0..=20).map(|step| light(step as f32 / 20.0)).collect();
    assert!(steps.windows(2).all(|pair| pair[0] < pair[1]), "{steps:?}");
    assert!(light(0.0) < 40 && light(1.0) > 600, "{steps:?}");
    // What is under the floor is as dark as the floor, and what is over the ceiling as bright as it.
    assert_eq!((heat(-1.0), heat(2.0)), (heat(0.0), heat(1.0)));
}

#[test]
fn a_spectrogram_view_shows_how_the_frequencies_of_a_sound_change() -> triq::Result {
    let rt = Runtime::new(&unique("fall"))?;
    let source: Source = rt.attach("source")?;
    let mut harness = window(|window| SpectrogramViews::new(&rt, window), [900.0, 420.0]);
    harness.step();
    let factory = rt.inventory().factories.into_iter().find(|factory| factory.kind == SPECTROGRAM).expect("the kind");
    let as_made = json!({
        "size": 2048, "seconds": 10.0, "lowest_hz": 0.0, "highest_hz": 8000.0, "log_frequency": false,
        "floor_db": -100.0, "ceiling_db": -20.0,
    });
    assert_eq!(factory.params, as_made);
    rt.spawn_kind(SPECTROGRAM, "fall", Placement::Dedicated, json!({ "seconds": 2.0 }))?;
    rt.connect("source/sound", "fall/sound")?;
    assert!(until_shows(&mut harness, "nothing heard yet"), "{:?}", written(&harness));

    // A second of 1 kHz, and then a second of 3 kHz: two seconds are shown, the newest on the right.
    let next = play(&source, 1000.0, 0.5, 0, 1.0)?;
    play(&source, 3000.0, 0.5, next, 1.0)?;
    assert!(until_shows(&mut harness, "2.0 s of 2.0 s"), "{:?}", written(&harness));
    assert!(shows(&harness, "2048 samples") && shows(&harness, "23.4 Hz apart"), "{:?}", written(&harness));
    assert!(shows(&harness, "a column every 10.7 ms"), "{:?}", written(&harness));
    picture(&mut harness, "spectrogram.png");

    // As it is drawn: from under the words to the bottom, as far from the window's edge as the
    // words are from its side, it is as high as 0 to 8 kHz, evenly. So 1 kHz is an eighth of
    // the way up and 3 kHz three eighths: the brightest of a quarter of the way across is the
    // first, and of three quarters across the second. Drawing it needs a GPU.
    let words = harness.get_by_label_contains("samples").rect();
    harness.run_steps(2);
    if let Ok(drawn) = harness.render() {
        let scale = drawn.height() as f32 / 420.0;
        let (top, bottom) = ((words.bottom() + 3.0) * scale, (420.0 - words.left()) * scale);
        let brightest = |across: f32| {
            let x = (across * drawn.width() as f32) as u32;
            let light = |y: &u32| drawn.get_pixel(x, *y).0[..3].iter().map(|part| u32::from(*part)).sum::<u32>();
            let y = (top as u32 + 2..bottom as u32 - 2).max_by_key(light).expect("a row");
            8000.0 * (bottom - y as f32) / (bottom - top)
        };
        let (first, second) = (brightest(0.25), brightest(0.75));
        assert!((first - 1000.0).abs() < 150.0 && (second - 3000.0).abs() < 150.0, "{first} Hz and {second} Hz");
    }

    // With the pointer over it, it says the frequency under the pointer and how long ago that was.
    harness.hover_at(egui::pos2(450.0, 300.0));
    assert!(until_shows(&mut harness, "pointer "), "{:?}", written(&harness));
    assert!(shows(&harness, "s ago"), "{:?}", written(&harness));
    harness.remove_cursor();

    // Settings that cannot be are refused, and the view stays as it was.
    for wrong in
        [json!({ "size": 1000 }), json!({ "seconds": 0.0 }), json!({ "seconds": 500.0 }), json!({ "hop": 256 })]
    {
        assert!(rt.set_params("fall", wrong.clone()).is_err(), "{wrong} is taken");
    }
    harness.run_steps(2);
    assert!(shows(&harness, "2.0 s of 2.0 s"), "{:?}", written(&harness));
    Ok(())
}
