//! A view of how the frequencies of a sound change: time from left to right, the newest on
//! the right, frequency from bottom to top, and the louder the brighter.
//!
//! A column of it is one transform. One is made for every quarter of a transform that is
//! heard, so each shares three quarters of its sound with the one before: a sound that
//! begins is seen to begin, and not only to be there.
use crate::fourier::{amplitudes, decibels};
use crate::heard::Heard;
use crate::scale::{Frequencies, Loudness, looked_over, refused};
use crate::view::Picture;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use triq_dsp_message_types::Audio;
use triq_views::egui::{Align2, Color32, ColorImage, FontId, Rect, Sense, TextureHandle, TextureOptions, Ui, pos2};

/// The kind of node this is offered as.
pub const SPECTROGRAM: &str = "spectrogram";

/// What a spectrogram view can be told. All of it can change while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpectrogramParams {
    /// How many samples each transform takes: a power of two, from 64 to 65536. More of them
    /// tell frequencies apart that are nearer each other, and tell less well when a sound began.
    pub size: usize,
    /// How much of the newest sound is shown, up to two minutes.
    pub seconds: f32,
    /// The frequencies shown. No higher than half the sound's rate is shown, whatever this says.
    pub lowest_hz: f32,
    pub highest_hz: f32,
    /// Whether frequencies are spread by octaves, as they are heard, or evenly.
    pub log_frequency: bool,
    /// The loudness that is darkest and the loudness that is brightest, in decibels under as
    /// loud as can be.
    pub floor_db: f32,
    pub ceiling_db: f32,
}

impl Default for SpectrogramParams {
    fn default() -> Self {
        let (lowest_hz, highest_hz, log_frequency) = (0.0, 8000.0, false);
        Self { size: 2048, seconds: 10.0, lowest_hz, highest_hz, log_frequency, floor_db: -100.0, ceiling_db: -20.0 }
    }
}

/// What a spectrogram view shows.
#[derive(Default)]
pub struct Spectrogram {
    params: SpectrogramParams,
    heard: Heard,
    /// How many samples were heard since the last column was due.
    since: usize,
    /// The columns, the oldest first: each is how loud every frequency was, in decibels.
    columns: VecDeque<Vec<f32>>,
    /// How many columns were made in all, and how many had been when it was last coloured,
    /// for a place how large: it is coloured again when either is another.
    made: u64,
    coloured: Option<(u64, [usize; 2])>,
    texture: Option<TextureHandle>,
    /// Where it was last drawn, which is where the pointer is looked for.
    room: Option<Rect>,
}

impl Spectrogram {
    /// How many samples lie between one column and the next: a quarter of a transform.
    fn step(&self) -> usize {
        self.params.size / 4
    }

    /// How many columns its seconds hold, for the sound that is heard.
    fn holds(&self) -> usize {
        ((self.params.seconds * self.heard.rate as f32 / self.step() as f32).round() as usize).max(1)
    }

    /// The columns there are, the oldest first.
    pub fn columns(&self) -> impl Iterator<Item = &[f32]> {
        self.columns.iter().map(Vec::as_slice)
    }

    /// The frequencies and the loudness that are shown, for the sound that is heard.
    fn shown(&self) -> (Frequencies, Loudness) {
        let SpectrogramParams { lowest_hz, highest_hz, log_frequency, floor_db, ceiling_db, .. } = self.params;
        let shown = Frequencies { lowest: lowest_hz, highest: highest_hz, log: log_frequency };
        (shown.within(self.heard.rate), Loudness { floor_db, ceiling_db })
    }

    /// The place of the transform a frequency is nearest to.
    fn place(&self, hz: f32) -> usize {
        ((hz * self.params.size as f32 / self.heard.rate as f32).round() as usize).min(self.params.size / 2)
    }

    /// The columns as a picture of so many points across and down: every column it holds has
    /// its place across, the newest at the right, and where several are under one point the
    /// newest of them is shown.
    fn picture(&self, [across, down]: [usize; 2]) -> ColorImage {
        let (shown, loudness) = self.shown();
        // The place of the transform that each row is, from the top down.
        let rows: Vec<usize> =
            (0..down).map(|row| self.place(shown.at(1.0 - (row as f32 + 0.5) / down as f32))).collect();
        let (holds, there) = (self.holds(), self.columns.len());
        // The column under each point across; none where its seconds are not yet full.
        let under = |point: usize| ((point + 1) * holds / across + there).checked_sub(holds + 1);
        let columns: Vec<Option<&Vec<f32>>> =
            (0..across).map(|point| under(point).and_then(|at| self.columns.get(at))).collect();
        let dark = heat(0.0);
        let pixel =
            |at: usize| columns[at % across].map_or(dark, |column| heat(loudness.place(column[rows[at / across]])));
        ColorImage::new([across, down], (0..across * down).map(pixel).collect())
    }
}

impl Picture for Spectrogram {
    const KIND: &'static str = SPECTROGRAM;
    type Params = SpectrogramParams;

    fn set(&mut self, params: SpectrogramParams) -> triq::Result {
        let shown = Frequencies { lowest: params.lowest_hz, highest: params.highest_hz, log: params.log_frequency };
        looked_over(params.size, shown, Loudness { floor_db: params.floor_db, ceiling_db: params.ceiling_db })?;
        if !(0.1..=120.0).contains(&params.seconds) {
            return Err(refused(format!("seconds is {}: from 0.1 to 120 can be shown", params.seconds)));
        }
        // Columns of another size are of another transform.
        if params.size != self.params.size {
            self.columns.clear();
            self.since = 0;
        }
        (self.params, self.coloured) = (params, None);
        Ok(())
    }

    /// Sound is taken a quarter of a transform at a time, however it was cut into stretches,
    /// and a column made after each once a whole transform has been heard.
    fn take(&mut self, samples: &[f32], said: Audio) {
        if (said.rate, said.channels) != (self.heard.rate, self.heard.channels) {
            self.columns.clear();
            self.since = 0;
        }
        let (size, channels) = (self.params.size, said.channels.max(1) as usize);
        let mut first = said.first;
        let mut left = samples;
        while !left.is_empty() {
            let frames = (self.step() - self.since).min(left.len().div_ceil(channels));
            let (now, later) = left.split_at((frames * channels).min(left.len()));
            self.heard.take(now, Audio { first, ..said }, size);
            (first, left, self.since) = (first + frames as u64, later, self.since + frames);
            if self.since < self.step() {
                continue;
            }
            self.since = 0;
            if self.heard.kept() == size {
                self.columns.push_back(amplitudes(&self.heard.newest(size)).into_iter().map(decibels).collect());
                self.made += 1;
            }
        }
        let over = self.columns.len().saturating_sub(self.holds());
        self.columns.drain(..over);
    }

    fn draw(&mut self, ui: &mut Ui) {
        let (size, kept, step) = (self.params.size, self.heard.kept(), self.step());
        if self.columns.is_empty() {
            let waits =
                if kept == 0 { "nothing heard yet".to_owned() } else { format!("{kept} of {size} samples heard") };
            ui.weak(waits);
            return;
        }
        let (rate, seconds) = (self.heard.rate as f32, self.params.seconds);
        let (shown, _) = self.shown();
        // What is under the pointer: which frequency, how long ago, and how loud it was.
        let pointed = ui.ctx().pointer_hover_pos().zip(self.room).filter(|(at, room)| room.contains(*at));
        let pointed = pointed.and_then(|(at, room)| {
            let hz = shown.at((room.bottom() - at.y) / room.height());
            let ago = (room.right() - at.x) / room.width() * seconds;
            let back = (ago * rate / step as f32) as usize;
            let column = self.columns.len().checked_sub(back + 1).and_then(|at| self.columns.get(at))?;
            Some((hz, ago, column[self.place(hz)]))
        });
        let mut over = format!(
            "{size} samples · {:.1} Hz apart · a column every {:.1} ms · {:.1} s of {seconds:.1} s",
            rate / size as f32,
            1000.0 * step as f32 / rate,
            self.columns.len() as f32 * step as f32 / rate,
        );
        if let Some((hz, ago, db)) = pointed {
            over += &format!(" · pointer {hz:.0} Hz, {ago:.2} s ago, at {db:.1} dB");
        }
        if self.heard.lost > 0 {
            over += &format!(" · {} frames lost", self.heard.lost);
        }
        ui.weak(over);

        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let room = response.rect;
        self.room = Some(room);
        // It is coloured for the place it has, a point of the picture to each of the screen's,
        // and again only when there is another column or another place.
        let points = [room.width().max(1.0) as usize, room.height().max(1.0) as usize];
        if self.coloured != Some((self.made, points)) {
            let picture = self.picture(points);
            match &mut self.texture {
                Some(texture) => texture.set(picture, TextureOptions::NEAREST),
                None => self.texture = Some(ui.ctx().load_texture(SPECTROGRAM, picture, TextureOptions::NEAREST)),
            }
            self.coloured = Some((self.made, points));
        }
        if let Some(texture) = &self.texture {
            let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture.id(), room, all, Color32::WHITE);
        }
        // The marks: round frequencies up the side, and every second along the bottom.
        let (small, ink) = (FontId::proportional(10.0), Color32::from_white_alpha(170));
        for hz in shown.marks() {
            let at = pos2(room.left() + 3.0, room.bottom() - shown.place(hz) * room.height());
            painter.text(at, Align2::LEFT_CENTER, Frequencies::written(hz), small.clone(), ink);
        }
        let every = (seconds / 10.0).ceil().max(1.0) as usize;
        for ago in (every..seconds as usize).step_by(every) {
            let at = pos2(room.right() - ago as f32 / seconds * room.width(), room.bottom() - 2.0);
            painter.text(at, Align2::CENTER_BOTTOM, format!("-{ago} s"), small.clone(), ink);
        }
    }
}

/// The colour of a loudness, from 0 at the floor to 1 at the ceiling: from nearly black,
/// through purple and red, to pale yellow, each step brighter than the one before.
pub fn heat(place: f32) -> Color32 {
    const STOPS: [[f32; 3]; 5] =
        [[0.0, 0.0, 4.0], [59.0, 15.0, 112.0], [182.0, 54.0, 121.0], [251.0, 136.0, 97.0], [252.0, 253.0, 191.0]];
    let along = place.clamp(0.0, 1.0) * (STOPS.len() - 1) as f32;
    let (from, part) = ((along as usize).min(STOPS.len() - 2), along - (along as usize).min(STOPS.len() - 2) as f32);
    let mixed =
        |colour: usize| (STOPS[from][colour] + part * (STOPS[from + 1][colour] - STOPS[from][colour])).round() as u8;
    Color32::from_rgb(mixed(0), mixed(1), mixed(2))
}
