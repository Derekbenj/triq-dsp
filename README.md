# triq-dsp

Sound as [triq](https://github.com/Derekbenj/triq) messages, and the nodes that send it and
draw it: a microphone that listens when it is told to, and a window of views that show the
sound as it is, which frequencies it is made of, and how those change.

It is a library of its own that builds on triq's `main`, as `triq-nodes` does: nothing in triq
is changed for it. Its programs are found by `triq serve`, the tool and the workbench once
the folder they are built into is registered.

## What is here

| Program | Family on the page | Its runtime | What it offers |
| --- | --- | --- | --- |
| `triq-peripheral-microphone` | `peripheral` | `microphone` | the kind `microphone`: what one of this computer's microphones hears |
| `triq-algorithm-spectrum-views` | `algorithm` | `spectrum-views` | a window with the kinds `waveform`, `spectrum` and `spectrogram` |

Sound travels as `f32[] + Audio`: its samples, from -1 to 1, frame after frame, and beside them
`Audio`, which says how many frames a second, how many samples a frame, and how many frames
were sent before. Anything that sends that can be wired to a view, and anything that takes it
to a microphone.

## Start it

```sh
cargo build --release
triq register "$PWD/target/release"      # once: the folder is remembered

triq serve                               # the page: Start each program on its card
# or from terminals of your own:
triq peripheral-microphone
triq algorithm-spectrum-views
```

Then make the nodes and wire them, in the workbench or with the tool:

```sh
triq spawn microphone microphone mic
triq spawn spectrum-views waveform wave
triq spawn spectrum-views spectrum fine --params '{"size": 16384}'
triq spawn spectrum-views spectrogram fall
triq connect microphone/mic/sound spectrum-views/wave/sound
triq connect microphone/mic/sound spectrum-views/fine/sound
triq connect microphone/mic/sound spectrum-views/fall/sound

triq change microphone/mic '{"listening": true}'     # now it listens
triq change microphone/mic '{"listening": false}'    # and now it does not
```

## The microphone

A `microphone` node does not listen as it is made. Its microphone is opened when `listening`
is set to true and closed when it is set to false, and it is closed while the node is paused:
the system's sign that a microphone is in use is on only while a node listens.

| Setting | What it is | As made |
| --- | --- | --- |
| `listening` | whether it listens and sends | `false` |
| `device` | the microphone, by a name the factory advertises; `null` for the one the system has chosen for input | `null` |

The names are beside the kind in `triq json --kind microphone`, under `devices`, the system's
own choice first. A microphone that cannot be opened, or that is unplugged, is said on the
node, and is not tried again until the node is told something.

On a Mac the system asks, the first time a node listens, whether the program it was started
from may use the microphone: the terminal, for programs started from one or by `triq serve`
in one. Without that leave the node hears silence, or is told so and says it. The leave is
given under Privacy & Security, Microphone, in the system's settings.

## The views

Each view has one input, `sound`, and can be told its settings while it runs. Settings that
cannot be are refused, with what is wrong with them, and the view stays as it was.

**`waveform`**: the newest of the sound from left to right, from its lowest to its highest
under each point across, with its rate, how loud it is at its highest and over all that is
shown, and how many frames were lost on the way.

| Setting | What it is | As made |
| --- | --- | --- |
| `seconds` | how much of the newest sound is shown, from 0.001 to 60 | `2.0` |
| `gain` | how many times as high the sound is drawn as it is | `1.0` |

**`spectrum`**: how loud each frequency is in the newest of the sound, in decibels under as
loud as can be. Over it are how far apart the frequencies it tells are, the loudest of those
shown, found to a tenth of a hertz, and the frequency under the pointer.

| Setting | What it is | As made |
| --- | --- | --- |
| `size` | how many samples a transform takes: a power of two from 64 to 65536. At 48 kHz, 4096 tell frequencies 11.7 Hz apart, and 65536 tell them 0.7 Hz apart and take 1.4 s to hear | `4096` |
| `lowest_hz`, `highest_hz` | the frequencies shown | `20`, `20000` |
| `log_frequency` | spread by octaves, as they are heard, or evenly | `true` |
| `floor_db`, `ceiling_db` | the loudness at the bottom and at the top | `-120`, `0` |
| `smoothing` | how much of what was shown stays in what is shown, from 0 to under 1 | `0.5` |

**`spectrogram`**: how the frequencies change. Time goes from left to right, the newest on
the right; frequency from bottom to top; and the louder, the brighter. A column is one
transform, made for every quarter of one that is heard.

| Setting | What it is | As made |
| --- | --- | --- |
| `size` | how many samples a transform takes, as for `spectrum` | `2048` |
| `seconds` | how much of the newest sound is shown, from 0.1 to 120 | `10.0` |
| `lowest_hz`, `highest_hz` | the frequencies shown | `0`, `8000` |
| `log_frequency` | spread by octaves, or evenly | `false` |
| `floor_db`, `ceiling_db` | the loudness that is darkest and the one that is brightest | `-100`, `-20` |

## How it is laid out

One workspace, laid out as `triq-nodes` is: the messages in a crate of their own, and a crate
for each set of nodes that go together, in a folder for what they are.

```text
triq-dsp/
  Cargo.toml                 the workspace: a line in `members` for each crate
  message-types/             triq-dsp-message-types: Audio, and no node
  peripherals/
    microphone/              triq-peripheral-microphone
      src/listeners.rs       the nodes, whatever the microphones are
      src/system.rs          this computer's microphones, with cpal
      src/bin/               the program
  algorithms/
    spectrum/                triq-algorithm-spectrum
      src/fourier.rs         the transform, written out, and what is made of it
      src/heard.rs           what a view keeps of the sound it hears
      src/scale.rs           where a frequency and a loudness are drawn
      src/view.rs            what the three views have in common
      src/waveform.rs  spectrum.rs  spectrogram.rs
      src/bin/               the window of views
```

The transform is the radix-2 Fourier transform, written out in `fourier.rs` and not taken
from a crate, so that it can be read and changed. In an optimised build it takes 0.08 ms for
4096 samples and 1.1 ms for 65536.

A view of sound is a node the runtime runs, on a thread of its own, which takes every
stretch as it arrives into what it shows, its `Picture`; the window draws the pictures. A
new kind of view is a `Picture`: its name, its settings, what it does with a stretch, and how
it is drawn.

## Build and test

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

The microphone's tests use pretend microphones, and the views are drawn without a window,
with the tests sending them sound: no test listens to this computer's microphone, and none
opens a window. Drawing a view for its picture needs a GPU.
