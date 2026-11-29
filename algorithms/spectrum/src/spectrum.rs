//! A view of which frequencies a sound is made of: how loud each is in the newest of it, as
//! a line from the lowest frequency to the highest, with the loudest written over it.
use crate::fourier::{amplitudes, decibels, peak};
use crate::heard::Heard;
use crate::scale::{Frequencies, Loudness, looked_over, refused};
use crate::view::Picture;
use serde::{Deserialize, Serialize};
use triq_dsp_message_types::Audio;
use triq_views::egui::{Align2, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2};

/// The kind of node this is offered as.
pub const SPECTRUM: &str = "spectrum";

/// What a spectrum view can be told. All of it can change while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpectrumParams {
    /// How many samples each transform takes: a power of two, from 64 to 65536. More of them
    /// tell frequencies apart that are nearer each other, and are longer in the hearing: at
    /// 48 kHz, 4096 are 11.7 Hz apart and 85 ms long, and 65536 are 0.7 Hz apart and 1.4 s long.
    pub size: usize,
    /// The frequencies shown. No higher than half the sound's rate is shown, whatever this says.
    pub lowest_hz: f32,
    pub highest_hz: f32,
    /// Whether frequencies are spread by octaves, as they are heard, or evenly.
    pub log_frequency: bool,
    /// The loudness at the bottom and at the top, in decibels under as loud as can be.
    pub floor_db: f32,
    pub ceiling_db: f32,
    /// How much of what was shown stays in what is shown, from 0 to under 1: 0 is each
    /// transform as it is, and more is a steadier picture that follows the sound more slowly.
    pub smoothing: f32,
}

impl Default for SpectrumParams {
    fn default() -> Self {
        let (lowest_hz, highest_hz, log_frequency) = (20.0, 20_000.0, true);
        Self { size: 4096, lowest_hz, highest_hz, log_frequency, floor_db: -120.0, ceiling_db: 0.0, smoothing: 0.5 }
    }
}

/// What a spectrum view shows.
#[derive(Default)]
pub struct Spectrum {
    params: SpectrumParams,
    heard: Heard,
    /// How loud each frequency is shown, in decibels, and how much had been heard when that
    /// was worked out: it is worked out again when more has been.
    levels: Vec<f32>,
    at: u64,
    /// The loudest frequency among those shown, and how loud it is.
    loudest: Option<(f32, f32)>,
    /// Where it was last drawn, which is where the pointer is looked for.
    room: Option<Rect>,
}

impl Spectrum {
    /// The frequencies and the loudness that are shown, for the sound that is heard.
    fn shown(&self) -> (Frequencies, Loudness) {
        let SpectrumParams { lowest_hz, highest_hz, log_frequency, floor_db, ceiling_db, .. } = self.params;
        let shown = Frequencies { lowest: lowest_hz, highest: highest_hz, log: log_frequency };
        (shown.within(self.heard.rate), Loudness { floor_db, ceiling_db })
    }

    /// The frequency of a place of the transform, and the place a frequency is nearest to.
    fn hz(&self, place: f32) -> f32 {
        place * self.heard.rate as f32 / self.params.size as f32
    }

    /// Transform the newest of the sound, and mix what comes of it into what is shown.
    fn transform(&mut self, shown: &Frequencies) {
        let loud = amplitudes(&self.heard.newest(self.params.size));
        let place = |hz: f32| hz * self.params.size as f32 / self.heard.rate as f32;
        let (first, last) = (place(shown.lowest).ceil() as usize, place(shown.highest).floor() as usize);
        self.loudest = peak(&loud, first, last + 1).map(|(place, loud)| (self.hz(place), decibels(loud)));
        let (stays, now) = (self.params.smoothing, loud.into_iter().map(decibels));
        self.levels = match self.levels.len() == now.len() {
            true => self.levels.iter().zip(now).map(|(was, now)| stays * was + (1.0 - stays) * now).collect(),
            false => now.collect(),
        };
        self.at = self.heard.taken;
    }
}

impl Picture for Spectrum {
    const KIND: &'static str = SPECTRUM;
    type Params = SpectrumParams;

    fn set(&mut self, params: SpectrumParams) -> triq::Result {
        let shown = Frequencies { lowest: params.lowest_hz, highest: params.highest_hz, log: params.log_frequency };
        looked_over(params.size, shown, Loudness { floor_db: params.floor_db, ceiling_db: params.ceiling_db })?;
        if !(0.0..1.0).contains(&params.smoothing) {
            return Err(refused(format!("smoothing is {}: it is from 0 to under 1", params.smoothing)));
        }
        // What was shown was of other settings.
        (self.params, self.at) = (params, 0);
        self.levels.clear();
        Ok(())
    }

    fn take(&mut self, samples: &[f32], said: Audio) {
        self.heard.take(samples, said, self.params.size);
    }

    fn draw(&mut self, ui: &mut Ui) {
        let (size, kept) = (self.params.size, self.heard.kept());
        if kept < size {
            let waits =
                if kept == 0 { "nothing heard yet".to_owned() } else { format!("{kept} of {size} samples heard") };
            ui.weak(waits);
            return;
        }
        let (shown, loudness) = self.shown();
        if self.at != self.heard.taken || self.levels.is_empty() {
            self.transform(&shown);
        }
        // What is over it: how fine it is, the loudest frequency, and what is under the pointer.
        let level = |hz: f32| self.levels[((hz / self.hz(1.0)).round() as usize).min(size / 2)];
        let pointed = ui.ctx().pointer_hover_pos().zip(self.room).filter(|(at, room)| room.contains(*at));
        let pointed = pointed.map(|(at, room)| shown.at((at.x - room.left()) / room.width()));
        let mut over = format!("{size} samples · {:.1} Hz apart", self.hz(1.0));
        if let Some((hz, db)) = self.loudest {
            over += &format!(" · loudest {hz:.1} Hz at {db:.1} dB");
        }
        if let Some(hz) = pointed {
            over += &format!(" · pointer {hz:.1} Hz at {:.1} dB", level(hz));
        }
        if self.heard.lost > 0 {
            over += &format!(" · {} frames lost", self.heard.lost);
        }
        ui.weak(over);

        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let room = response.rect;
        self.room = Some(room);
        painter.rect_filled(room, 2.0, ui.visuals().extreme_bg_color);
        let across = |hz: f32| room.left() + shown.place(hz) * room.width();
        let down = |db: f32| room.bottom() - loudness.place(db) * room.height();
        // The marks: round frequencies along the bottom, and every 20 dB up the side.
        let (faint, small) = (Stroke::new(1.0, ui.visuals().faint_bg_color), FontId::proportional(10.0));
        let ink = ui.visuals().weak_text_color();
        for hz in shown.marks() {
            painter.vline(across(hz), room.y_range(), faint);
            let at = pos2(across(hz) + 3.0, room.bottom() - 2.0);
            painter.text(at, Align2::LEFT_BOTTOM, Frequencies::written(hz), small.clone(), ink);
        }
        for db in loudness.marks() {
            painter.hline(room.x_range(), down(db), faint);
            painter.text(
                pos2(room.left() + 3.0, down(db) + 1.0),
                Align2::LEFT_TOP,
                format!("{db:.0}"),
                small.clone(),
                ink,
            );
        }
        // The line: each frequency that is shown, and where several are under one point
        // across, the loudest of them.
        let mut line: Vec<Pos2> = Vec::new();
        for (place, db) in self.levels.iter().enumerate() {
            let hz = self.hz(place as f32);
            if hz < shown.lowest || hz > shown.highest {
                continue;
            }
            let at = pos2(across(hz), down(*db));
            match line.last_mut() {
                Some(last) if last.x.floor() == at.x.floor() => last.y = last.y.min(at.y),
                _ => line.push(at),
            }
        }
        painter.add(Shape::line(line, Stroke::new(1.5, ui.visuals().hyperlink_color)));
        if let Some(hz) = pointed {
            painter.vline(across(hz), room.y_range(), Stroke::new(1.0, ink));
        }
    }
}
