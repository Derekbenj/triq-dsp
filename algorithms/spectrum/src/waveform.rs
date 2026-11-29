//! A view of sound as it is: the newest of it, from left to right, as high and as low as it
//! goes, with how loud it is written over it.
use crate::fourier::decibels;
use crate::heard::Heard;
use crate::view::Picture;
use serde::{Deserialize, Serialize};
use triq_dsp_message_types::Audio;
use triq_views::egui::{Sense, Shape, Stroke, Ui, pos2};

/// The kind of node this is offered as.
pub const WAVEFORM: &str = "waveform";

/// What a waveform view can be told. Both can change while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WaveformParams {
    /// How much of the newest sound is shown: two seconds show speech come and go, a
    /// hundredth of one shows the wave itself.
    pub seconds: f32,
    /// How many times as high the sound is drawn as it is: at 1, sound as loud as can be
    /// reaches the top and the bottom.
    pub gain: f32,
}

impl Default for WaveformParams {
    fn default() -> Self {
        Self { seconds: 2.0, gain: 1.0 }
    }
}

/// What a waveform view shows.
#[derive(Default)]
pub struct Waveform {
    params: WaveformParams,
    heard: Heard,
}

impl Picture for Waveform {
    const KIND: &'static str = WAVEFORM;
    type Params = WaveformParams;

    fn set(&mut self, params: WaveformParams) -> triq::Result {
        // The longest is a minute, which at 48 kHz is some three million samples kept.
        if !(0.001..=60.0).contains(&params.seconds) {
            return Err(triq::Error::Mismatch(format!("seconds is {}: from 0.001 to 60 can be shown", params.seconds)));
        }
        if !(params.gain > 0.0 && params.gain.is_finite()) {
            return Err(triq::Error::Mismatch(format!("gain is {}: it is a number above 0", params.gain)));
        }
        self.params = params;
        Ok(())
    }

    fn take(&mut self, samples: &[f32], said: Audio) {
        let keep = (self.params.seconds * said.rate as f32).round() as usize;
        self.heard.take(samples, said, keep.max(1));
    }

    fn draw(&mut self, ui: &mut Ui) {
        let heard = &self.heard;
        let shown = heard.newest(usize::MAX);
        if shown.is_empty() {
            ui.weak("nothing heard yet");
            return;
        }
        // What the sound is, and how loud: at its highest, and over all that is shown.
        let peak = shown.iter().fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        let rms = (shown.iter().map(|sample| sample * sample).sum::<f32>() / shown.len() as f32).sqrt();
        let channels =
            if heard.channels == 1 { "1 channel".to_owned() } else { format!("{} channels", heard.channels) };
        let lost = if heard.lost == 0 { String::new() } else { format!(" · {} frames lost", heard.lost) };
        ui.weak(format!(
            "{} Hz · {channels} · {:.2} s · peak {:.1} dB · rms {:.1} dB{lost}",
            heard.rate,
            shown.len() as f32 / heard.rate as f32,
            decibels(peak),
            decibels(rms),
        ));

        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let room = response.rect;
        painter.rect_filled(room, 2.0, ui.visuals().extreme_bg_color);
        painter.hline(room.x_range(), room.center().y, Stroke::new(1.0, ui.visuals().weak_text_color()));
        let line = Stroke::new(1.0, ui.visuals().hyperlink_color);
        let down = |sample: f32| room.center().y - (sample * self.params.gain).clamp(-1.0, 1.0) * room.height() / 2.0;
        let across = room.width().max(1.0) as usize;
        let under = envelope(&shown, across);
        let x = |point: usize| room.left() + (point as f32 + 0.5) * room.width() / under.len() as f32;
        if under.len() < across {
            // Fewer samples than points across: the wave itself, from sample to sample.
            let wave = under.iter().enumerate().map(|(point, (sample, _))| pos2(x(point), down(*sample)));
            painter.add(Shape::line(wave.collect(), line));
        } else {
            for (point, (lowest, highest)) in under.iter().enumerate() {
                painter.vline(x(point), down(*highest)..=down(*lowest), line);
            }
        }
    }
}

/// The sound under each of so many points across: its lowest and its highest there. Every
/// sample is under one point, and every point has at least one; with fewer samples than
/// points, each sample is a point of its own.
pub fn envelope(samples: &[f32], across: usize) -> Vec<(f32, f32)> {
    let points = across.min(samples.len());
    let from = |point: usize| point * samples.len() / points;
    let ends =
        |under: &[f32]| under.iter().fold((f32::MAX, f32::MIN), |(low, high), each| (low.min(*each), high.max(*each)));
    (0..points).map(|point| ends(&samples[from(point)..from(point + 1)])).collect()
}
