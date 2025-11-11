use std::{
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use cpal::{
    Sample, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use once_cell::sync::Lazy;

use crate::decode;

static GLOBAL_SAMPLE: Lazy<Arc<RwLock<Vec<f32>>>> =
    Lazy::new(|| Arc::new(RwLock::new(vec![0.0; 1024])));

pub static GLOBAL_PROGRESS: Lazy<Arc<RwLock<f32>>> =
    Lazy::new(|| Arc::new(RwLock::new(0.0)));

pub struct AudioEngine {
    pub driver_config: Option<StreamConfig>,
    pub is_playing: Arc<AtomicBool>,
    pub position: Arc<AtomicUsize>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            is_playing: Arc::new(AtomicBool::new(false)),
            position: Arc::new(AtomicUsize::new(0)),
            driver_config: None,
        }
    }

    pub fn run(&mut self) {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .expect("no output device available");
        let mut supported_configs_range = device
            .supported_output_configs()
            .expect("error while querying configs");
        let supported_config = supported_configs_range
            .next()
            .expect("no supported config?!")
            .with_max_sample_rate();

        let err_fn = |err| eprintln!("an error occurred on the output audio stream: {}", err);
        let _sample_format = supported_config.sample_format();
        let config: StreamConfig = supported_config.into();

        self.driver_config = Some(config.clone());

        let atom_pos = self.position.clone();
        let is_playing = self.is_playing.clone();

        thread::spawn(move || {
            // let stream = device
            //     .build_output_stream(&config, write2buffer::<f32>, err_fn, None)
            //     .unwrap();

            let stream = device
                .build_output_stream(
                    &config,
                    move |output: &mut [f32], _| {
                        if is_playing.load(Ordering::Relaxed) {
                            let lock = GLOBAL_SAMPLE.read().unwrap();
                            let mut pos = atom_pos.load(Ordering::Relaxed);

                            for (_i, sample) in output.iter_mut().enumerate() {
                                let value = lock.get(pos).unwrap_or(&0.0);
                                // let value = lock.pop().unwrap_or(0.0);
                                *sample = *value;
                                pos += 1;
                            }

                            atom_pos.store(pos, Ordering::Relaxed);

                            let mut pg_lock = GLOBAL_PROGRESS.write().unwrap();
                            *pg_lock = pos as f32 / lock.len() as f32;
                        } else {
                            for sample in output.iter_mut() {
                                *sample = 0.0;
                            }
                        }
                    },
                    err_fn,
                    None,
                )
                .unwrap();

            stream.play().unwrap();

            loop {
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }

    pub fn pause(&self) {
        self.is_playing.store(false, Ordering::Relaxed);
    }

    pub fn play(&self) {
        self.is_playing.store(true, Ordering::Relaxed);
    }

    pub fn set_position(&self, position: usize) {
        self.position.store(position, Ordering::Relaxed);
    }

    /// from 0.0 to 1.0
    pub fn get_progress(&self) -> f32 {
        let pos = self.position.load(Ordering::Relaxed);
        let len = GLOBAL_SAMPLE.read().unwrap().len();

        pos as f32 / len as f32
    }
}

#[allow(dead_code, unused)]
fn write2buffer<T>(data: &mut [T], _: &cpal::OutputCallbackInfo)
where
    T: Sample + cpal::FromSample<f32> + std::convert::From<f32>,
{
    let mut lock = GLOBAL_SAMPLE.read().unwrap();

    for (i, sample) in data.iter_mut().enumerate() {
        // let value = *lock.get(i).unwrap_or(&0.0);
        // let value = lock.pop().unwrap_or(0.0);
        // *sample = Sample::from_sample(value);
    }
}

pub fn load_audio_ext(path: &str, auto_play: bool) {
    let lock = crate::AUDIO_ENGINE.lock().unwrap();

    let driver_sample_rate = if lock.driver_config.as_ref().is_some() {
        lock.driver_config.as_ref().unwrap().sample_rate.0
    } else {
        44100
    };

    if auto_play {
        lock.pause();
        lock.set_position(0);
    }

    load_audio(path, driver_sample_rate);

    if auto_play {
        lock.play();
    }
}

pub fn load_audio(path: &str, driver_sample_rate: u32) {
    let (samples, channels, source_sample_rate) = decode::auto_decode(path).unwrap();
    // let mut samples = data.0.clone();
    // samples.reverse();

    println!(
        "channels: {}, source_sample_rate: {}, driver_sample_rate: {}",
        channels, source_sample_rate, driver_sample_rate
    );

    if channels == 2 {
        let resampled = resample_stereo(&samples, source_sample_rate, driver_sample_rate);
        let mut lock = GLOBAL_SAMPLE.write().unwrap();
        *lock = resampled;
    } else {
        let resampled = resample_mono(&samples, source_sample_rate, driver_sample_rate);
        let mut lock = GLOBAL_SAMPLE.write().unwrap();
        *lock = resampled;
    }
}

fn resample_stereo(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    assert!(samples.len() % 2 == 0, "立体声数据长度应为偶数");

    let (left, right): (Vec<f32>, Vec<f32>) =
        samples.chunks(2).map(|chunk| (chunk[0], chunk[1])).unzip();

    let left_resampled = resample_mono(&left, from_rate, to_rate);
    let right_resampled = resample_mono(&right, from_rate, to_rate);

    // 合并为交错立体声
    let mut interleaved = Vec::with_capacity(left_resampled.len() * 2);

    for (l, r) in left_resampled.into_iter().zip(right_resampled) {
        interleaved.push(l);

        interleaved.push(r);
    }

    interleaved
}

fn resample_mono(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    let ratio = to_rate as f32 / from_rate as f32;

    let new_len = (samples.len() as f32 * ratio).round() as usize;

    let mut resampled = Vec::with_capacity(new_len);

    for i in 0..new_len {
        let pos = i as f32 / ratio;
        let idx = pos.floor() as usize;
        let frac = pos.fract();
        let s0 = samples.get(idx).copied().unwrap_or(0.0);
        let s1 = samples.get(idx + 1).copied().unwrap_or(0.0);

        resampled.push(s0 * (1.0 - frac) + s1 * frac);
    }

    resampled
}
