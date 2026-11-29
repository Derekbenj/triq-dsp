//! This computer's own microphones, listened to with cpal: CoreAudio on a Mac, ALSA on Linux,
//! WASAPI on Windows.
//!
//! The system hands over what a microphone hears on a thread of its own, a buffer at a time.
//! Each buffer is put where the program's loop finds it, as numbers from -1 to 1 whatever the
//! microphone's own samples are.
use crate::{Format, Listeners, Microphones, Open};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// How long a turn of the program's loop is.
const TURN: Duration = Duration::from_millis(5);
/// How long the list of microphones is taken to hold. The loop asks for it every turn, and
/// the system takes a moment to give it.
const LISTED: Duration = Duration::from_secs(1);

/// The microphones of this computer.
pub struct SystemMicrophones {
    host: cpal::Host,
    /// When the system was last asked which there are, and what it said.
    listed: Option<(Instant, Vec<String>)>,
}

impl Default for SystemMicrophones {
    fn default() -> Self {
        Self { host: cpal::default_host(), listed: None }
    }
}

/// What a device is called, as a person knows it.
fn name(device: &cpal::Device) -> Option<String> {
    Some(device.description().ok()?.name().to_owned())
}

/// What went wrong with a microphone, as a person is told it. One that this program may not
/// listen to is a matter of the system's settings, which the system's own words do not say.
fn said(error: cpal::Error) -> triq::Error {
    triq::Error::Other(match error.kind() {
        ErrorKind::PermissionDenied => {
            "this program may not listen to the microphone: in the system's privacy settings, \
                                        allow the program it was started from, such as the terminal, to use it"
                .to_owned()
        }
        _ => format!("the microphone could not be listened to: {error}"),
    })
}

impl Microphones for SystemMicrophones {
    type Open = Listened;

    fn names(&mut self) -> Vec<String> {
        if let Some((at, names)) = &self.listed
            && at.elapsed() < LISTED
        {
            return names.clone();
        }
        let chosen = self.host.default_input_device().as_ref().and_then(name);
        let all = self.host.input_devices().into_iter().flatten();
        let mut names: Vec<String> =
            all.filter_map(|device| name(&device)).filter(|name| Some(name) != chosen.as_ref()).collect();
        names.sort();
        names.dedup();
        names.splice(0..0, chosen);
        self.listed = Some((Instant::now(), names.clone()));
        names
    }

    fn open(&mut self, named: Option<&str>) -> triq::Result<Listened> {
        let device = match named {
            None => self.host.default_input_device(),
            Some(named) => {
                self.host.input_devices().map_err(said)?.find(|device| name(device).as_deref() == Some(named))
            }
        };
        let device = device.ok_or_else(|| match named {
            Some(named) => triq::Error::Unknown(format!("microphone {named:?}: this computer has none of that name")),
            None => triq::Error::Unknown("microphone: this computer has none".into()),
        })?;
        let config = device.default_input_config().map_err(said)?;
        let format = Format { rate: config.sample_rate(), channels: u32::from(config.channels()) };
        let (heard, hears) = channel();
        let gone = Arc::new(AtomicBool::new(false));
        let stream = match config.sample_format() {
            SampleFormat::F32 => listen::<f32>(&device, config.into(), heard, gone.clone()),
            SampleFormat::F64 => listen::<f64>(&device, config.into(), heard, gone.clone()),
            SampleFormat::I8 => listen::<i8>(&device, config.into(), heard, gone.clone()),
            SampleFormat::I16 => listen::<i16>(&device, config.into(), heard, gone.clone()),
            SampleFormat::I32 => listen::<i32>(&device, config.into(), heard, gone.clone()),
            SampleFormat::U8 => listen::<u8>(&device, config.into(), heard, gone.clone()),
            SampleFormat::U16 => listen::<u16>(&device, config.into(), heard, gone.clone()),
            other => {
                return Err(triq::Error::Mismatch(format!(
                    "the microphone's samples are {other}, which are not taken"
                )));
            }
        };
        let stream = stream.map_err(said)?;
        stream.play().map_err(said)?;
        Ok(Listened { format, hears, gone, _stream: stream })
    }
}

/// Listen to a device whose samples are `T`: each buffer it hears is sent on as numbers from
/// -1 to 1. Something wrong with the stream that it does not get over is the microphone gone.
fn listen<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    heard: Sender<Vec<f32>>,
    gone: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let buffer = move |samples: &[T], _: &cpal::InputCallbackInfo| {
        _ = heard.send(samples.iter().map(|sample| f32::from_sample(*sample)).collect());
    };
    // A stream gets over a buffer that came late, and over the system moving it to another device.
    let wrong = move |error: cpal::Error| {
        if !matches!(error.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged) {
            gone.store(true, Ordering::Relaxed);
        }
    };
    device.build_input_stream(config, buffer, wrong, None)
}

/// One of this computer's microphones, listened to for as long as this is kept: dropping it
/// closes the stream, and the system then shows the microphone as no longer in use.
pub struct Listened {
    format: Format,
    hears: Receiver<Vec<f32>>,
    gone: Arc<AtomicBool>,
    _stream: cpal::Stream,
}

impl Open for Listened {
    fn format(&self) -> Format {
        self.format
    }

    fn heard(&mut self) -> Option<Vec<f32>> {
        (!self.gone.load(Ordering::Relaxed)).then(|| self.hears.try_iter().flatten().collect())
    }
}

impl Listeners<'_, SystemMicrophones> {
    /// Send on what the microphones hear until the program is asked to stop: a turn every
    /// 5 ms. This keeps the thread it is called on, which is the one the microphones were
    /// offered on: on some systems a stream may not leave the thread that opened it.
    pub fn run(&mut self) -> triq::Result {
        while !self.runtime().stopping() {
            self.step()?;
            std::thread::sleep(TURN);
        }
        Ok(())
    }
}
