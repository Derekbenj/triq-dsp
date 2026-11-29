//! `triq-algorithm-spectrum-views [--runtime <name>]`: a window that offers views of sound.
//!
//! The workbench creates and wires them like any other node: create a `waveform`, a
//! `spectrum` or a `spectrogram`, drag a microphone's `sound` to its input, and the sound is
//! drawn here.
use triq::Runtime;

/// What this program takes: said, and nothing else done, when it is started with `--help`.
const TAKES: &str = "\
usage: triq-algorithm-spectrum-views [--runtime <name>]
  a window that offers waveform, spectrum and spectrogram nodes, which draw the sound they hear
  --runtime <name>  what its runtime is called: spectrum-views, unless another is given
                    a name alone says the same";

fn main() -> triq_views::eframe::Result {
    triq::help(TAKES);
    // Its runtime is called what follows `--runtime`, or a name that stands alone.
    let name = std::env::args().skip(1).find(|told| told != "--runtime").unwrap_or_else(|| "spectrum-views".into());
    println!("{name}: a window of views of sound. Try `triq spawn {name} spectrum fine`.");
    triq_views::run(Runtime::builder(&name), triq_algorithm_spectrum::views)
}
