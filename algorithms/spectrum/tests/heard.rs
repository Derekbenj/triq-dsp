//! What a view keeps of the sound it hears, and where a frequency is drawn.
use triq_algorithm_spectrum::{Frequencies, Heard};
use triq_dsp_message_types::Audio;

#[test]
fn a_view_keeps_the_newest_of_what_it_hears_as_one_channel() {
    let mut heard = Heard::default();
    assert_eq!((heard.rate, heard.newest(8)), (0, vec![]));
    // Two frames of left and right: each is kept as the mean of the two.
    let stereo = Audio { rate: 48_000, channels: 2, first: 0 };
    heard.take(&[0.0, 0.5, 0.25, -0.75], stereo, 3);
    assert_eq!(heard.newest(8), [0.25, -0.25]);
    assert_eq!((heard.rate, heard.channels, heard.taken, heard.lost), (48_000, 2, 2, 0));
    // No more is kept than is asked for: the oldest goes. The newest are had, the oldest of them first.
    heard.take(&[1.0, 1.0, 0.5, 0.5], Audio { first: 2, ..stereo }, 3);
    assert_eq!(heard.newest(8), [-0.25, 1.0, 0.5]);
    assert_eq!(heard.newest(2), [1.0, 0.5]);
    assert_eq!((heard.taken, heard.lost), (4, 0));

    // A stretch that begins later than the one before it ended says how much was lost between them.
    heard.take(&[0.0, 0.0], Audio { first: 10, ..stereo }, 3);
    assert_eq!((heard.taken, heard.lost), (5, 6));
    // One that begins earlier is a source that began again: nothing is known to be lost.
    heard.take(&[0.0, 0.0], Audio { first: 0, ..stereo }, 3);
    assert_eq!(heard.lost, 6);

    // Sound at another rate, or of another number of channels, is other sound: what was
    // kept is let go.
    heard.take(&[0.1, 0.2], Audio { rate: 44_100, channels: 1, first: 0 }, 3);
    assert_eq!((heard.rate, heard.channels, heard.newest(8)), (44_100, 1, vec![0.1, 0.2]));
}

#[test]
fn a_frequency_has_its_place_evenly_or_by_its_octaves() {
    // By octaves: each doubling is as far across as any other, so the middle of 20 Hz to 20 kHz
    // is the frequency that is as many times 20 as 20 kHz is times it.
    let octaves = Frequencies { lowest: 20.0, highest: 20_000.0, log: true };
    assert_eq!((octaves.place(20.0), octaves.place(20_000.0)), (0.0, 1.0));
    assert!((octaves.place(632.46) - 0.5).abs() < 1e-4);
    assert!((octaves.at(0.5) - 632.46).abs() < 0.1);
    let across = octaves.place(200.0) - octaves.place(100.0);
    assert!((octaves.place(8000.0) - octaves.place(4000.0) - across).abs() < 1e-5);
    // Evenly: each hertz is as far across as any other.
    let even = Frequencies { lowest: 0.0, highest: 8000.0, log: false };
    assert_eq!((even.place(0.0), even.place(2000.0), even.place(8000.0)), (0.0, 0.25, 1.0));
    assert_eq!(even.at(0.75), 6000.0);

    // The frequencies that are written beside it: round ones, a few to each tenfold by
    // octaves, and evenly spaced otherwise.
    assert_eq!(octaves.marks(), [20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0]);
    assert_eq!(even.marks(), [0.0, 1000.0, 2000.0, 3000.0, 4000.0, 5000.0, 6000.0, 7000.0, 8000.0]);
    let narrow = Frequencies { lowest: 300.0, highest: 3400.0, log: false };
    assert_eq!(narrow.marks(), [500.0, 1000.0, 1500.0, 2000.0, 2500.0, 3000.0]);
    assert_eq!(Frequencies::written(50.0), "50");
    assert_eq!(Frequencies::written(1000.0), "1k");
    assert_eq!(Frequencies::written(2500.0), "2.5k");
    assert_eq!(Frequencies::written(20_000.0), "20k");

    // Ends that are no ends are made some: by octaves there is no place for 0 Hz, and the
    // highest is above the lowest. Half the rate is as high as sound of that rate goes.
    let mended = Frequencies { lowest: 0.0, highest: 0.0, log: true }.within(48_000);
    assert!(mended.lowest > 0.0 && mended.highest > mended.lowest, "{mended:?}");
    assert_eq!(octaves.within(16_000).highest, 8000.0);
}
