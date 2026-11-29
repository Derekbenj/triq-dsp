//! The microphones' loop, with pretend microphones in place of the computer's: a node listens
//! only while it is told to, and sends on what its microphone hears.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use triq::prelude::*;
use triq::{NodeInfo, NodeState, Remote};
use triq_dsp_message_types::Audio;
use triq_peripheral_microphone::{Format, Listeners, MICROPHONE, Microphones, Open};

/// Microphones that tests plug in, make sounds at and unplug. The first that was plugged in is
/// the one the system has chosen for input.
#[derive(Clone, Default)]
struct Pretend(Arc<Mutex<Room>>);

#[derive(Default)]
struct Room {
    there: Vec<(String, Format)>,
    /// Those that are listened to now.
    open: Vec<String>,
    /// What each has heard that nobody has taken yet.
    heard: BTreeMap<String, Vec<f32>>,
}

impl Pretend {
    fn plug(&self, name: &str, rate: u32, channels: u32) {
        self.0.lock().unwrap().there.push((name.into(), Format { rate, channels }));
    }
    fn unplug(&self, name: &str) {
        self.0.lock().unwrap().there.retain(|(there, _)| there != name);
    }
    /// A sound at a microphone. One that nobody listens to hears nothing.
    fn sound(&self, name: &str, samples: &[f32]) {
        let mut room = self.0.lock().unwrap();
        if room.open.iter().any(|open| open == name) {
            room.heard.entry(name.into()).or_default().extend(samples);
        }
    }
    fn open(&self) -> Vec<String> {
        self.0.lock().unwrap().open.clone()
    }
}

/// One of them, listened to for as long as this is kept.
struct Listened {
    name: String,
    format: Format,
    room: Arc<Mutex<Room>>,
}

impl Open for Listened {
    fn format(&self) -> Format {
        self.format
    }
    fn heard(&mut self) -> Option<Vec<f32>> {
        let mut room = self.room.lock().unwrap();
        let there = room.there.iter().any(|(there, _)| *there == self.name);
        there.then(|| room.heard.remove(&self.name).unwrap_or_default())
    }
}

impl Drop for Listened {
    fn drop(&mut self) {
        let mut room = self.room.lock().unwrap();
        if let Some(at) = room.open.iter().position(|open| *open == self.name) {
            room.open.remove(at);
        }
        room.heard.remove(&self.name);
    }
}

impl Microphones for Pretend {
    type Open = Listened;

    fn names(&mut self) -> Vec<String> {
        self.0.lock().unwrap().there.iter().map(|(name, _)| name.clone()).collect()
    }

    fn open(&mut self, name: Option<&str>) -> triq::Result<Listened> {
        let mut room = self.0.lock().unwrap();
        let found = room.there.iter().find(|(there, _)| name.is_none_or(|name| name == there)).cloned();
        let (name, format) = found.ok_or_else(|| match name {
            Some(name) => Error::Unknown(format!("microphone {name:?}: this computer has none of that name")),
            None => Error::Unknown("this computer has no microphone".into()),
        })?;
        room.open.push(name.clone());
        Ok(Listened { name, format, room: self.0.clone() })
    }
}

#[derive(Ports)]
struct Probe {
    sound: Input<[f32], Audio>,
}

fn unique(tag: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!("m{}-{}-{tag}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// A turn of the microphones' loop is 5 ms after the last, as the program's is.
const TURN: Duration = Duration::from_millis(5);

struct Bench<'r> {
    room: Pretend,
    listeners: Listeners<'r, Pretend>,
    remote: Remote,
    probe: Probe,
    now: Instant,
}

impl<'r> Bench<'r> {
    /// The microphones offered on a runtime, with one plugged in: one channel at 48 kHz.
    fn new(rt: &'r Runtime) -> triq::Result<Self> {
        let room = Pretend::default();
        room.plug("Built-in", 48_000, 1);
        let probe: Probe = rt.attach("probe")?;
        let listeners = Listeners::new(rt, room.clone())?;
        Ok(Self { room, listeners, remote: Remote::open(rt.name())?, probe, now: Instant::now() })
    }

    /// The next turn of the microphones' loop.
    fn turn(&mut self) -> triq::Result {
        self.now += TURN;
        self.listeners.step(self.now)
    }

    /// Create a microphone node, and listen to what it sends.
    fn microphone(&mut self, name: &str, params: Value) -> triq::Result {
        self.remote.spawn(MICROPHONE, name, Placement::Dedicated, params)?;
        self.remote.connect(&format!("{name}/sound"), "probe/sound")?;
        self.turn()
    }

    /// Give a node new settings, and let the loop take them.
    fn set(&mut self, name: &str, params: Value) -> triq::Result {
        self.remote.set_params(name, params)?;
        self.turn()
    }

    /// A sound at a microphone, and the stretches the probe hears of it in the turn after:
    /// each as its samples and what was said beside them.
    fn sound(&mut self, name: &str, samples: &[f32]) -> triq::Result<Vec<(Vec<f32>, Audio)>> {
        self.room.sound(name, samples);
        self.turn()?;
        let mut heard = Vec::new();
        while let Some(stretch) = self.probe.sound.recv()? {
            heard.push((stretch.to_vec(), *stretch.header()));
        }
        Ok(heard)
    }

    fn node(&self, name: &str) -> triq::Result<NodeInfo> {
        Ok(self.remote.inventory()?.nodes.into_iter().find(|node| node.name == name).expect("the node"))
    }

    /// What the factory tells the world about the microphones there are.
    fn devices(&self) -> triq::Result<Value> {
        Ok(self.remote.inventory()?.factories[0].info["devices"].clone())
    }
}

/// What is said beside a stretch from the microphone that is built in, which begins with that frame.
fn built_in(first: u64) -> Audio {
    Audio { rate: 48_000, channels: 1, first }
}

#[test]
fn a_node_listens_only_while_it_is_told_to() -> triq::Result {
    let rt = Runtime::new(&unique("told"))?;
    let mut bench = Bench::new(&rt)?;
    let factory = &bench.remote.inventory()?.factories[0];
    assert_eq!((factory.kind.as_str(), factory.local), (MICROPHONE, true));
    assert_eq!(factory.params, json!({ "listening": false, "device": null }));

    // As it is made, a node does not listen: its microphone is not open, whatever sounds there are.
    bench.microphone("mic", json!(null))?;
    assert!(bench.room.open().is_empty(), "nothing is listened to: {:?}", bench.room.open());
    assert_eq!(bench.sound("Built-in", &[0.1, 0.2])?, []);

    // Told to listen, it opens the microphone the system has chosen, and sends on what that
    // hears: each stretch says how many frames were sent before it.
    bench.set("mic", json!({ "listening": true }))?;
    assert_eq!(bench.room.open(), ["Built-in"]);
    assert_eq!(bench.sound("Built-in", &[0.1, 0.2, 0.3])?, [(vec![0.1, 0.2, 0.3], built_in(0))]);
    assert_eq!(bench.sound("Built-in", &[0.4])?, [(vec![0.4], built_in(3))]);
    // A turn in which it heard nothing sends nothing.
    assert_eq!(bench.sound("Built-in", &[])?, []);

    // Told to stop, it closes the microphone: nothing of it is open while nobody listens.
    bench.set("mic", json!({ "listening": false }))?;
    assert!(bench.room.open().is_empty());
    assert_eq!(bench.sound("Built-in", &[0.5])?, []);
    // And told to listen again, it goes on counting from where it was.
    bench.set("mic", json!({ "listening": true }))?;
    assert_eq!(bench.sound("Built-in", &[0.6, 0.7])?, [(vec![0.6, 0.7], built_in(4))]);

    // Settings that are not its own are refused, and it stays as it was.
    assert!(bench.remote.set_params("mic", json!({ "listen": true })).is_err());
    bench.turn()?;
    assert_eq!(bench.room.open(), ["Built-in"]);
    Ok(())
}

#[test]
fn a_node_that_is_paused_or_removed_does_not_listen() -> triq::Result {
    let rt = Runtime::new(&unique("paused"))?;
    let mut bench = Bench::new(&rt)?;
    bench.microphone("mic", json!({ "listening": true }))?;
    assert_eq!(bench.room.open(), ["Built-in"]);

    bench.remote.pause("mic")?;
    bench.turn()?;
    assert_eq!(bench.node("mic")?.state, NodeState::Paused);
    assert!(bench.room.open().is_empty(), "a paused node has no microphone open");
    assert_eq!(bench.sound("Built-in", &[0.1])?, []);
    // It is still told to listen: resumed, it does.
    bench.remote.resume("mic")?;
    bench.turn()?;
    assert_eq!(bench.room.open(), ["Built-in"]);
    assert_eq!(bench.sound("Built-in", &[0.2])?, [(vec![0.2], built_in(0))]);

    bench.remote.remove("mic")?;
    bench.turn()?;
    assert!(bench.room.open().is_empty(), "a node that is gone has no microphone open");
    Ok(())
}

#[test]
fn a_node_listens_to_the_microphone_it_is_given_by_name() -> triq::Result {
    let rt = Runtime::new(&unique("named"))?;
    let mut bench = Bench::new(&rt)?;
    bench.turn()?;
    assert_eq!(bench.devices()?, json!(["Built-in"]));
    // A second microphone, of two channels at another rate: the factory says it is there.
    bench.room.plug("Desk", 44_100, 2);
    bench.turn()?;
    assert_eq!(bench.devices()?, json!(["Built-in", "Desk"]));

    bench.microphone("mic", json!({ "listening": true, "device": "Desk" }))?;
    assert_eq!(bench.room.open(), ["Desk"]);
    let desk = Audio { rate: 44_100, channels: 2, first: 0 };
    assert_eq!(bench.sound("Desk", &[0.1, -0.1, 0.2, -0.2])?, [(vec![0.1, -0.1, 0.2, -0.2], desk)]);
    // Given another while it listens, it listens to that one instead.
    bench.set("mic", json!({ "listening": true, "device": null }))?;
    assert_eq!(bench.room.open(), ["Built-in"]);
    assert_eq!(bench.sound("Built-in", &[0.3])?, [(vec![0.3], built_in(2))]);

    // A name that no microphone has is said on the node, which then listens to nothing.
    bench.set("mic", json!({ "listening": true, "device": "Stage" }))?;
    assert!(bench.room.open().is_empty());
    let problem = bench.node("mic")?.last_error.expect("what is wrong");
    assert!(problem.contains("Stage") && problem.contains("none of that name"), "{problem}");
    Ok(())
}

#[test]
fn a_microphone_that_is_unplugged_is_said_to_be_gone() -> triq::Result {
    let rt = Runtime::new(&unique("gone"))?;
    let mut bench = Bench::new(&rt)?;
    bench.room.plug("Desk", 44_100, 2);
    bench.microphone("mic", json!({ "listening": true, "device": "Desk" }))?;
    assert_eq!(bench.room.open(), ["Desk"]);

    bench.room.unplug("Desk");
    bench.turn()?;
    assert!(bench.room.open().is_empty());
    assert_eq!(bench.devices()?, json!(["Built-in"]));
    let problem = bench.node("mic")?.last_error.expect("what is wrong");
    assert!(problem.contains("Desk") && problem.contains("gone"), "{problem}");
    // It is not looked for again turn after turn: plugged in again, it is listened to once
    // the node is told to.
    bench.room.plug("Desk", 44_100, 2);
    bench.turn()?;
    assert!(bench.room.open().is_empty());
    bench.set("mic", json!({ "listening": true, "device": "Desk" }))?;
    assert_eq!(bench.room.open(), ["Desk"]);
    Ok(())
}
