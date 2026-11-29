//! What the views of sound have in common.
//!
//! A view of sound must take every stretch as it arrives, a hundred of them a second, while a
//! window draws when it likes and has one thread to draw with. So a view is an ordinary node,
//! run on the thread or the pool it was placed on, where it takes each stretch into what it
//! shows: its [`Picture`]. The window only draws the pictures its views left for it, when one
//! of them says there is something new.
//!
//! triq does not know these are views, and neither does the workbench.
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use triq::prelude::*;
use triq_dsp_message_types::Audio;
use triq_views::Kind;
use triq_views::egui::{self, Ui};

#[derive(Ports)]
pub struct SoundPorts {
    pub sound: Input<[f32], Audio>,
}

/// What one view shows of the sound it hears. A kind of view of sound is one of these, and
/// nothing else: its node hands it each stretch, and the window has it draw itself. The two
/// never do so at once.
pub trait Picture: Default + Send + 'static {
    /// What the kind of node is called.
    const KIND: &'static str;
    /// Its settings, which can change while it runs.
    type Params: Serialize + DeserializeOwned + Default + Send + 'static;

    /// Take new settings, or say why they cannot be: it then stays as it was.
    fn set(&mut self, params: Self::Params) -> triq::Result;
    /// A stretch of sound arrived.
    fn take(&mut self, samples: &[f32], said: Audio);
    /// Draw it in the room `ui` has.
    fn draw(&mut self, ui: &mut Ui);
}

/// Where the views of one kind and their window meet.
struct Board<P> {
    /// The window. A view that has heard something asks it to draw again.
    window: egui::Context,
    /// What every view has for the window, by the view's name.
    pictures: Mutex<BTreeMap<String, P>>,
}

/// Every view of one kind in a program: a kind of view, to be handed to `triq_views::Views`.
pub struct SoundViews<P: Picture> {
    board: Arc<Board<P>>,
}

impl<P: Picture> SoundViews<P> {
    /// Offer the kind on `runtime`, which runs each of its nodes where it is placed. They are
    /// drawn in `window`, which a view asks to draw when it has heard something.
    pub fn new(runtime: &Runtime, window: &egui::Context) -> triq::Result<Self> {
        let board = Arc::new(Board { window: window.clone(), pictures: Mutex::default() });
        runtime.register_with(P::KIND, {
            let board = board.clone();
            move |name, params| Listener::new(name, params, board.clone())
        })?;
        Ok(Self { board })
    }
}

impl<P: Picture> Kind for SoundViews<P> {
    fn names(&mut self) -> Vec<String> {
        self.board.pictures.lock().unwrap().keys().cloned().collect()
    }

    fn show(&mut self, ui: &mut Ui, name: &str) {
        if let Some(picture) = self.board.pictures.lock().unwrap().get_mut(name) {
            picture.draw(ui);
        }
    }
}

/// The node behind one view. It runs on the runtime's threads.
struct Listener<P: Picture> {
    name: String,
    board: Arc<Board<P>>,
}

impl<P: Picture> Listener<P> {
    /// The view is there for the window from the start, before it has heard anything.
    fn new(name: &str, params: P::Params, board: Arc<Board<P>>) -> triq::Result<Self> {
        let mut picture = P::default();
        picture.set(params)?;
        board.pictures.lock().unwrap().insert(name.to_owned(), picture);
        board.window.request_repaint();
        Ok(Self { name: name.to_owned(), board })
    }
}

impl<P: Picture> Node for Listener<P> {
    type Ports = SoundPorts;
    type Params = P::Params;

    /// A view that no window draws. Those of a window are made by its [`SoundViews`].
    fn new(params: P::Params) -> triq::Result<Self> {
        let board = Board { window: egui::Context::default(), pictures: Mutex::default() };
        Self::new("", params, Arc::new(board))
    }

    /// Called when sound arrives: every stretch that waits is taken, so that none waits long
    /// enough to be lost.
    fn run(&mut self, ports: &mut SoundPorts) -> triq::Result {
        let mut pictures = self.board.pictures.lock().unwrap();
        let Some(picture) = pictures.get_mut(&self.name) else { return Ok(()) };
        while let Some(stretch) = ports.sound.recv()? {
            picture.take(&stretch, *stretch.header());
        }
        drop(pictures);
        self.board.window.request_repaint();
        Ok(())
    }

    fn set_params(&mut self, params: P::Params) -> triq::Result {
        let set = self.board.pictures.lock().unwrap().get_mut(&self.name).map_or(Ok(()), |picture| picture.set(params));
        self.board.window.request_repaint();
        set
    }
}

impl<P: Picture> Drop for Listener<P> {
    fn drop(&mut self) {
        self.board.pictures.lock().unwrap().remove(&self.name);
        self.board.window.request_repaint();
    }
}
