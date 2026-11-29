//! What this crate adds to a window of views.
use triq::Runtime;
use triq_algorithm_spectrum::{SPECTROGRAM, SPECTRUM, WAVEFORM};
use triq_views::Views;

#[test]
fn the_crate_adds_its_three_views_of_sound_to_a_window_of_views() -> triq::Result {
    // A program with a window of views asks each crate it uses for its views, as
    // `triq_views::run` hands it the window.
    let runtime = Runtime::new(&format!("sw{}", std::process::id()))?;
    let mut views = Views::new(runtime, &egui::Context::default());
    triq_algorithm_spectrum::views(&mut views)?;
    // The kinds a window offers, which is how the workbench comes to list them.
    let kinds: Vec<String> = views.runtime().inventory().factories.into_iter().map(|factory| factory.kind).collect();
    assert_eq!(kinds, [SPECTROGRAM, SPECTRUM, WAVEFORM]);
    Ok(())
}
