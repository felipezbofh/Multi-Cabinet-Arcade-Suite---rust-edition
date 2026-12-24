use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub const STREAM_SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveShape {
    Square,
    Pulse25,
    Triangle,
    Saw,
    Noise,
}

#[derive(Clone, Debug)]
pub enum AudioEvent {
    Tone {
        freq_start: f32,
        freq_end: f32,
        duration: f32,
        wave: WaveShape,
        gain: f32,
    },
    StopAll,
}

struct ToneVoice {
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    elapsed: f32,
    phase: f32,
    wave: WaveShape,
    gain: f32,
    lfsr: u32,
}

struct MixerState {
    sample_rate: f32,
    master_volume: f32,
    muted: bool,
    tones: Vec<ToneVoice>,
    pcm_ring: VecDeque<f32>,
    pcm_pos: f64,
    last_pcm: f32,
}

impl MixerState {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            master_volume: 0.60,
            muted: false,
            tones: Vec::with_capacity(32),
            pcm_ring: VecDeque::with_capacity(8192),
            pcm_pos: 0.0,
            last_pcm: 0.0,
        }
    }

    fn push_event(&mut self, ev: AudioEvent) {
        match ev {
            AudioEvent::StopAll => {
                self.tones.clear();
                self.pcm_ring.clear();
                self.pcm_pos = 0.0;
                self.last_pcm = 0.0;
            }
            AudioEvent::Tone {
                freq_start,
                freq_end,
                duration,
                wave,
                gain,
            } => {
                if self.tones.len() >= 28 {
                    self.tones.remove(0);
                }
                self.tones.push(ToneVoice {
                    freq_start: freq_start.max(20.0),
                    freq_end: freq_end.max(20.0),
                    duration: duration.max(0.01),
                    elapsed: 0.0,
                    phase: 0.0,
                    wave,
                    gain: gain.clamp(0.0, 1.0),
                    lfsr: 0xACE1 ^ ((self.tones.len() as u32).wrapping_mul(7919)),
                });
            }
        }
    }

    fn push_pcm_f32(&mut self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        // Bound max ring latency (~125 ms @ 44.1 kHz) so frame hitches never build permanent lag.
        const MAX_RING: usize = 5500;
        const TARGET_TRIM: usize = 3200;
        self.pcm_ring.extend(samples.iter().copied());
        if self.pcm_ring.len() > MAX_RING {
            let drop_n = self.pcm_ring.len() - TARGET_TRIM;
            self.pcm_ring.drain(..drop_n);
            self.pcm_pos = 0.0;
        }
    }

    fn push_pcm_i16(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        const MAX_RING: usize = 5500;
        const TARGET_TRIM: usize = 3200;
        self.pcm_ring
            .extend(samples.iter().map(|&s| (s as f32) / 32768.0));
        if self.pcm_ring.len() > MAX_RING {
            let drop_n = self.pcm_ring.len() - TARGET_TRIM;
            self.pcm_ring.drain(..drop_n);
            self.pcm_pos = 0.0;
        }
    }

    fn render_sample(&mut self) -> f32 {
        if self.muted {
            self.advance_silently();
            return 0.0;
        }
        let dt = 1.0 / self.sample_rate;
        let mut acc = 0.0f32;

        // Hardware PCM stream resampled cleanly from STREAM_SAMPLE_RATE (44100 Hz) to device rate.
        let step = (STREAM_SAMPLE_RATE as f64) / (self.sample_rate.max(8000.0) as f64);
        if self.pcm_ring.len() >= 2 {
            let i0 = (self.pcm_pos as usize).min(self.pcm_ring.len() - 1);
            let i1 = (i0 + 1).min(self.pcm_ring.len() - 1);
            let frac = (self.pcm_pos - (i0 as f64)) as f32;
            let s0 = self.pcm_ring[i0];
            let s1 = self.pcm_ring[i1];
            let pcm = s0 + (s1 - s0) * frac;
            self.last_pcm = pcm;
            acc += pcm;
            self.pcm_pos += step;
            let pop = (self.pcm_pos as usize).min(self.pcm_ring.len().saturating_sub(1));
            if pop > 0 {
                self.pcm_ring.drain(..pop);
                self.pcm_pos -= pop as f64;
            }
        } else if let Some(&s0) = self.pcm_ring.front() {
            self.last_pcm = s0;
            acc += s0;
            self.pcm_ring.clear();
            self.pcm_pos = 0.0;
        } else if self.last_pcm.abs() > 1e-4 {
            // Smooth decay on brief underruns to avoid audible clicks.
            self.last_pcm *= 0.96;
            acc += self.last_pcm;
        }

        // Auxiliary synthesized tones (UI cues, fallback effects).
        let mut i = 0;
        while i < self.tones.len() {
            let v = &mut self.tones[i];
            let t = (v.elapsed / v.duration).clamp(0.0, 1.0);
            let freq = v.freq_start + (v.freq_end - v.freq_start) * t;
            let env = (1.0 - t).powf(0.6) * (v.elapsed / 0.004).min(1.0);

            v.phase = (v.phase + freq * dt) % 1.0;
            let raw_wave = match v.wave {
                WaveShape::Square => {
                    if v.phase < 0.5 { 1.0 } else { -1.0 }
                }
                WaveShape::Pulse25 => {
                    if v.phase < 0.25 { 1.0 } else { -1.0 }
                }
                WaveShape::Triangle => 1.0 - 4.0 * (v.phase - 0.5).abs(),
                WaveShape::Saw => 2.0 * v.phase - 1.0,
                WaveShape::Noise => {
                    let bit = ((v.lfsr >> 0) ^ (v.lfsr >> 2) ^ (v.lfsr >> 3) ^ (v.lfsr >> 5)) & 1;
                    v.lfsr = (v.lfsr >> 1) | (bit << 15);
                    if (v.lfsr & 1) == 0 { 0.85 } else { -0.85 }
                }
            };
            acc += raw_wave * env * v.gain * 0.25;
            v.elapsed += dt;
            if v.elapsed >= v.duration {
                self.tones.swap_remove(i);
            } else {
                i += 1;
            }
        }

        let scaled = acc * self.master_volume;
        scaled.tanh()
    }

    fn advance_silently(&mut self) {
        let dt = 1.0 / self.sample_rate;
        self.tones.retain_mut(|v| {
            v.elapsed += dt;
            v.elapsed < v.duration
        });
        let step = (STREAM_SAMPLE_RATE as f64) / (self.sample_rate.max(8000.0) as f64);
        if !self.pcm_ring.is_empty() {
            self.pcm_pos += step;
            let pop = (self.pcm_pos as usize).min(self.pcm_ring.len());
            if pop > 0 {
                self.pcm_ring.drain(..pop);
                self.pcm_pos -= pop as f64;
            }
        }
        self.last_pcm = 0.0;
    }
}

pub struct AudioEngine {
    state: Arc<Mutex<MixerState>>,
    _stream: Option<cpal::Stream>,
    pub backend_status: String,
}

impl AudioEngine {
    pub fn new() -> Self {
        let host = cpal::default_host();
        if let Some(device) = host.default_output_device() {
            if let Ok(config) = device.default_output_config() {
                let sample_rate = config.sample_rate().0 as f32;
                let channels = config.channels() as usize;
                let state = Arc::new(Mutex::new(MixerState::new(sample_rate)));
                let state_cb = Arc::clone(&state);

                let stream_res = match config.sample_format() {
                    cpal::SampleFormat::F32 => device.build_output_stream(
                        &config.into(),
                        move |data: &mut [f32], _| {
                            if let Ok(mut guard) = state_cb.lock() {
                                for frame in data.chunks_mut(channels.max(1)) {
                                    let val = guard.render_sample();
                                    for ch in frame.iter_mut() {
                                        *ch = val;
                                    }
                                }
                            }
                        },
                        |_| {},
                        None,
                    ),
                    cpal::SampleFormat::I16 => {
                        let state_i16 = Arc::clone(&state);
                        device.build_output_stream(
                            &config.into(),
                            move |data: &mut [i16], _| {
                                if let Ok(mut guard) = state_i16.lock() {
                                    for frame in data.chunks_mut(channels.max(1)) {
                                        let val = (guard.render_sample() * 32767.0) as i16;
                                        for ch in frame.iter_mut() {
                                            *ch = val;
                                        }
                                    }
                                }
                            },
                            |_| {},
                            None,
                        )
                    }
                    cpal::SampleFormat::U16 => {
                        let state_u16 = Arc::clone(&state);
                        device.build_output_stream(
                            &config.into(),
                            move |data: &mut [u16], _| {
                                if let Ok(mut guard) = state_u16.lock() {
                                    for frame in data.chunks_mut(channels.max(1)) {
                                        let val = ((guard.render_sample() * 0.5 + 0.5) * 65535.0) as u16;
                                        for ch in frame.iter_mut() {
                                            *ch = val;
                                        }
                                    }
                                }
                            },
                            |_| {},
                            None,
                        )
                    }
                    _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
                };

                if let Ok(stream) = stream_res {
                    if stream.play().is_ok() {
                        let backend = if cfg!(target_os = "macos") {
                            "CoreAudio"
                        } else if cfg!(target_os = "windows") {
                            "WASAPI"
                        } else {
                            "ALSA/Pulse"
                        };
                        return Self {
                            state,
                            _stream: Some(stream),
                            backend_status: format!("{} @ {} Hz", backend, sample_rate as u32),
                        };
                    }
                }
            }
        }

        Self {
            state: Arc::new(Mutex::new(MixerState::new(44100.0))),
            _stream: None,
            backend_status: "Silent fallback (no audio device)".to_string(),
        }
    }

    pub fn push(&self, events: &[AudioEvent]) {
        if events.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.state.lock() {
            for ev in events {
                guard.push_event(ev.clone());
            }
        }
    }

    pub fn push_pcm_f32(&self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.state.lock() {
            guard.push_pcm_f32(samples);
        }
    }

    pub fn push_pcm_i16(&self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.state.lock() {
            guard.push_pcm_i16(samples);
        }
    }

    pub fn clear_pcm(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.pcm_ring.clear();
            guard.pcm_pos = 0.0;
            guard.last_pcm = 0.0;
        }
    }

    pub fn queued_pcm_samples(&self) -> usize {
        self.state.lock().map(|g| g.pcm_ring.len()).unwrap_or(0)
    }

    pub fn set_volume(&self, volume: f32) {
        if let Ok(mut guard) = self.state.lock() {
            guard.master_volume = volume.clamp(0.0, 1.0);
        }
    }

    pub fn volume(&self) -> f32 {
        self.state.lock().map(|g| g.master_volume).unwrap_or(0.60)
    }

    pub fn set_muted(&self, muted: bool) {
        if let Ok(mut guard) = self.state.lock() {
            guard.muted = muted;
        }
    }

    pub fn is_muted(&self) -> bool {
        self.state.lock().map(|g| g.muted).unwrap_or(false)
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}
