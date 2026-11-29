//! Microphones as nodes, in a program that keeps its own loop.
//!
//! [`Listeners`] offers a factory on the program's runtime, and is stepped by the program: do
//! what was asked, send on what each node's microphone heard, advertise the microphones there
//! are.
//!
//! A node listens only while its setting `listening` is true, and it is false as a node is
//! made. While a node does not listen, and while it is paused, its microphone is not open:
//! nothing of this program has it. Which microphone a node listens to is not a connection in
//! the graph. It is a setting of the node, `device`, a name the factory advertises: without
//! one, it is the microphone the system has chosen for input.
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use triq::prelude::*;
use triq::{Local, LocalFactory};
use triq_dsp_message_types::Audio;

/// The kind of node this offers.
pub const MICROPHONE: &str = "microphone";

#[derive(Ports)]
pub struct MicrophonePorts {
    /// What the microphone hears, a stretch for each turn of the program's loop. An input may
    /// have 64 of them waiting, which is a third of a second: a listener that is kept from
    /// running for a moment loses nothing.
    #[port(queue = 64)]
    pub sound: Output<[f32], Audio>,
}

/// A microphone node's settings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MicrophoneParams {
    /// Whether it listens. While it does not, its microphone is not open, and it sends nothing.
    pub listening: bool,
    /// The microphone to listen to, by a name the factory advertises; none for the one the
    /// system has chosen for input.
    pub device: Option<String>,
}

/// What a microphone sends: frames a second, and samples in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub rate: u32,
    pub channels: u32,
}

/// Where sound comes from: this computer's microphones in the real program, pretend ones in tests.
pub trait Microphones {
    /// One of them, listened to for as long as it is kept.
    type Open: Open;
    /// The microphones there are, by name: the one the system has chosen for input first.
    fn names(&mut self) -> Vec<String>;
    /// Start listening to the one of that name, or without a name to the one the system has chosen.
    fn open(&mut self, name: Option<&str>) -> triq::Result<Self::Open>;
}

/// A microphone that is listened to. Dropping it ends the listening.
pub trait Open {
    fn format(&self) -> Format;
    /// What it heard since it was last asked, frame after frame; `None` once it is gone.
    fn heard(&mut self) -> Option<Vec<f32>>;
}

/// The microphone nodes of one program, and the microphones they listen to.
pub struct Listeners<'r, M: Microphones> {
    /// The program's runtime, which may offer other kinds of node as well.
    runtime: &'r Runtime,
    requests: LocalFactory<MicrophonePorts, MicrophoneParams>,
    microphones: M,
    nodes: BTreeMap<String, Listener<M::Open>>,
    /// What the factory last advertised.
    advertised: Option<Vec<String>>,
}

struct Listener<O> {
    ports: MicrophonePorts,
    params: MicrophoneParams,
    paused: bool,
    /// Its microphone, while it listens.
    open: Option<O>,
    /// Its microphone could not be opened, or went away: it is not tried again until the node
    /// is told something.
    failed: bool,
    /// How many frames it has sent.
    sent: u64,
}

impl<'r, M: Microphones> Listeners<'r, M> {
    /// Offer `microphone` nodes on `runtime`, each of which listens to one of `microphones`.
    pub fn new(runtime: &'r Runtime, microphones: M) -> triq::Result<Self> {
        let requests = runtime.local_factory(MICROPHONE)?;
        Ok(Self { runtime, requests, microphones, nodes: BTreeMap::new(), advertised: None })
    }

    pub fn runtime(&self) -> &'r Runtime {
        self.runtime
    }

    /// One turn of the program's loop: do what was asked, open and close microphones as the
    /// nodes are told to listen, send on what each heard, and advertise the microphones there are.
    pub fn step(&mut self) -> triq::Result {
        while let Some(request) = self.requests.try_next() {
            match request {
                Local::Spawn { name, params, ports } => {
                    let (paused, failed) = (false, false);
                    self.nodes.insert(name, Listener { ports, params, paused, open: None, failed, sent: 0 });
                }
                // Another microphone is another to open.
                Local::Params { name, params } => self.tell(&name, |node| {
                    if node.params.device != params.device {
                        node.open = None;
                    }
                    node.params = params;
                }),
                Local::Pause { name } => self.tell(&name, |node| node.paused = true),
                Local::Resume { name } => self.tell(&name, |node| node.paused = false),
                // Dropping the node drops its ports, which ends it, and its microphone with it.
                Local::Remove { name } => _ = self.nodes.remove(&name),
            }
        }
        self.attend();
        self.send()?;
        self.advertise()
    }

    /// A node was told something: a microphone that could not be opened is tried again.
    fn tell(&mut self, node: &str, told: impl FnOnce(&mut Listener<M::Open>)) {
        if let Some(node) = self.nodes.get_mut(node) {
            told(node);
            node.failed = false;
        }
    }

    /// Close the microphone of every node that is not to listen, and open that of every node
    /// that is and has none. One that cannot be opened is said on its node.
    fn attend(&mut self) {
        for (name, node) in &mut self.nodes {
            if !node.params.listening || node.paused {
                node.open = None;
                continue;
            }
            if node.failed || node.open.is_some() {
                continue;
            }
            match self.microphones.open(node.params.device.as_deref()) {
                Ok(open) => node.open = Some(open),
                Err(problem) => {
                    node.failed = true;
                    let _ = self.runtime.report(name, &problem.to_string());
                }
            }
        }
    }

    /// Send on what each microphone heard since the last turn.
    fn send(&mut self) -> triq::Result {
        for (name, node) in &mut self.nodes {
            let Some(open) = &mut node.open else { continue };
            let (Format { rate, channels }, heard) = (open.format(), open.heard());
            let Some(samples) = heard else {
                let which = node.params.device.as_deref().unwrap_or("the system has chosen");
                let _ = self.runtime.report(name, &format!("the microphone {which} is gone"));
                (node.open, node.failed) = (None, true);
                continue;
            };
            if !samples.is_empty() {
                let said = Audio { rate, channels, first: node.sent };
                node.ports.sound.send_slice_with(&samples, said)?;
                node.sent = said.next(samples.len());
            }
        }
        Ok(())
    }

    /// Tell the world which microphones there are, when that changes.
    fn advertise(&mut self) -> triq::Result {
        let devices = self.microphones.names();
        if self.advertised.as_ref() != Some(&devices) {
            self.runtime.set_factory_info(MICROPHONE, json!({ "devices": devices }))?;
            self.advertised = Some(devices);
        }
        Ok(())
    }
}
