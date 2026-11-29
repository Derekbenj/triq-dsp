//! Where a frequency is drawn, between the lowest and the highest that are shown.

/// The frequencies a view shows, and how they are spread: evenly, each hertz as far across as
/// any other, or by octaves, each doubling as far across as any other, which is how they are heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frequencies {
    pub lowest: f32,
    pub highest: f32,
    pub log: bool,
}

impl Frequencies {
    /// The same for sound of that rate, with ends that something can be drawn between: no
    /// higher than half the rate, which is as high as such sound goes, and that high where
    /// no highest is given; by octaves no lower than 10 Hz, since 0 Hz has no place there;
    /// and the highest above the lowest.
    pub fn within(self, rate: u32) -> Self {
        let top = rate as f32 / 2.0;
        let highest = if self.highest > 0.0 { self.highest.min(top) } else { top };
        let lowest = self.lowest.max(if self.log { 10.0 } else { 0.0 });
        Self { lowest, highest: highest.max(lowest + 1.0), log: self.log }
    }

    /// Where a frequency is: 0 at the lowest, 1 at the highest.
    pub fn place(&self, hz: f32) -> f32 {
        match self.log {
            true => (hz / self.lowest).ln() / (self.highest / self.lowest).ln(),
            false => (hz - self.lowest) / (self.highest - self.lowest),
        }
    }

    /// The frequency at a place.
    pub fn at(&self, place: f32) -> f32 {
        match self.log {
            true => self.lowest * (self.highest / self.lowest).powf(place),
            false => self.lowest + place * (self.highest - self.lowest),
        }
    }

    /// The frequencies that are written beside it: 1, 2 and 5 of every tenfold by octaves,
    /// and otherwise round ones evenly apart, about eight of them.
    pub fn marks(&self) -> Vec<f32> {
        let shown = |hz: &f32| self.lowest * 0.999 <= *hz && *hz <= self.highest * 1.001;
        // The tenfolds from the one a frequency is in, upwards.
        let tenfolds = |from: f32| (0..12).map(move |up| 10f32.powi(from.log10().floor() as i32 + up));
        if self.log {
            let all = tenfolds(self.lowest.max(1.0)).flat_map(|ten| [ten, 2.0 * ten, 5.0 * ten]);
            return all.take_while(|hz| *hz <= self.highest * 1.001).filter(shown).collect();
        }
        let wanted = (self.highest - self.lowest) / 8.0;
        let round = tenfolds(wanted.max(1e-3)).flat_map(|ten| [ten, 2.0 * ten, 5.0 * ten]);
        let step = round.into_iter().find(|step| *step >= wanted * 0.999).unwrap_or(wanted);
        let first = (self.lowest / step).ceil() as usize;
        (first..).map(|times| times as f32 * step).take_while(|hz| *hz <= self.highest * 1.001).collect()
    }

    /// A frequency as it is written: `50`, `1k`, `2.5k`.
    pub fn written(hz: f32) -> String {
        let thousands = hz / 1000.0;
        match (hz >= 1000.0, thousands.fract() == 0.0) {
            (true, true) => format!("{thousands:.0}k"),
            (true, false) => format!("{thousands:.1}k"),
            _ => format!("{hz:.0}"),
        }
    }
}
