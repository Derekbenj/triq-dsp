//! A window of views that is none, and a source of sound for them. Included with `#[path]`.
//!
//! The views are drawn as a window would draw them, side by side, with the test sending them
//! sound. Each view is a node the runtime runs; the window draws what it left.
#![allow(dead_code)]
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use triq::prelude::*;
use triq_dsp_message_types::Audio;
use triq_views::Kind;

/// What a test sends sound from. An input may have as many stretches waiting as a microphone's.
#[derive(Ports)]
pub struct Source {
    #[port(queue = 64)]
    pub sound: Output<[f32], Audio>,
}

pub type Window<'a, K> = Harness<'a, Option<K>>;

pub fn unique(tag: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!("s{}-{}-{tag}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// A window with every view of one kind in it, side by side: the kind is made with the
/// window, as a program makes it.
pub fn window<'a, K: Kind + 'a>(
    make: impl Fn(&egui::Context) -> triq::Result<K> + 'a,
    size: [f32; 2],
) -> Window<'a, K> {
    Harness::builder().with_size(size).wgpu().build_ui_state(
        move |ui, views: &mut Option<K>| {
            let views = views.get_or_insert_with(|| make(ui.ctx()).expect("the views"));
            let names = views.names();
            ui.columns(names.len().max(1), |columns| {
                for (column, name) in columns.iter_mut().zip(&names) {
                    views.show(column, name);
                }
            });
        },
        None,
    )
}

pub fn shows<K>(harness: &Window<'_, K>, label: &str) -> bool {
    harness.query_all_by_label_contains(label).next().is_some()
}

/// Draw until `label` is on screen; false when five seconds pass first.
pub fn until_shows<K>(harness: &mut Window<'_, K>, label: &str) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.step();
        if shows(harness, label) || Instant::now() > deadline {
            return shows(harness, label);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Everything that is written in the window, for when a test does not find what it looks for.
pub fn written<K>(harness: &Window<'_, K>) -> Vec<String> {
    let labels = harness.query_all_by_role(egui::accesskit::Role::Label);
    labels.filter_map(|label| label.accesskit_node().label()).collect()
}

/// Save a picture of the window, for a human to look at. Drawing it needs a GPU.
pub fn picture<K>(harness: &mut Window<'_, K>, name: &str) {
    harness.run_steps(2);
    match harness.render() {
        Ok(image) => image.save(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)).expect("save a picture"),
        Err(reason) => eprintln!("no picture: {reason}"),
    }
}

/// One channel at 48 kHz.
pub const RATE: u32 = 48_000;

/// A sine of that frequency and loudness: so many frames of it, from that frame on.
pub fn sine(hz: f32, loud: f32, first: u64, frames: usize) -> Vec<f32> {
    (first..first + frames as u64)
        .map(|at| loud * (TAU * hz * (at % u64::from(RATE)) as f32 / RATE as f32).sin())
        .collect()
}

/// Send so many seconds of a sine, in stretches of a hundredth of a second, as a microphone
/// would, beginning with that frame. The frame the next would begin with.
pub fn play(source: &Source, hz: f32, loud: f32, first: u64, seconds: f32) -> triq::Result<u64> {
    let stretch = RATE as usize / 100;
    let stretches = (seconds * 100.0).round() as u64;
    for number in 0..stretches {
        let first = first + number * stretch as u64;
        source.sound.send_slice_with(&sine(hz, loud, first, stretch), Audio { rate: RATE, channels: 1, first })?;
        // No faster than a view takes them: a hundred stretches at once are more than may wait.
        if number % 32 == 31 {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    Ok(first + stretches * stretch as u64)
}
