//! `triq-peripheral-microphone [--runtime <name>]`: offers this computer's microphones as nodes.
//!
//! Create a node of kind `microphone`, wire its `sound` output wherever sound is wanted, and
//! set its `listening` to true: `triq change microphone/mic '{"listening": true}'`.
use triq::Runtime;

/// What this program takes: said, and nothing else done, when it is started with `--help`.
const TAKES: &str = "\
usage: triq-peripheral-microphone [--runtime <name>]
  offers this computer's microphones as microphone nodes, which listen only while they are told to
  --runtime <name>  what its runtime is called: microphone, unless another is given
                    a name alone says the same";

fn main() -> triq::Result {
    triq::help(TAKES);
    // Its runtime is called what follows `--runtime`, or a name that stands alone.
    let name = std::env::args().skip(1).find(|told| told != "--runtime").unwrap_or_else(|| "microphone".into());
    let runtime = Runtime::new(&name)?;
    let mut listeners = triq_peripheral_microphone::offer(&runtime)?;
    println!("{name}: offering microphones as `microphone` nodes. Try `triq spawn {name} microphone mic`.");
    listeners.run()
}
