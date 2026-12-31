//! Software mixer for embedded Dingo Dash music (with crossfading) and polyphonic SFX.

use super::assets::{bank, NUM_SOUNDS};

const MAX_VOICES: usize = 16;

#[derive(Clone, Copy, Default)]
struct SfxVoice {
    active: bool,
    snd_id: usize,
    pos: f64,
    rate: f64,
    gain: f32,
}

pub struct DingoMixer {
    cur_music: Option<usize>,
    cur_pos: f64,
    prev_music: Option<usize>,
    prev_pos: f64,
    fade: f32,
    muted: bool,
    voices: [SfxVoice; MAX_VOICES],
    rng_state: u64,
}

impl Default for DingoMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl DingoMixer {
    pub fn new() -> Self {
        Self {
            cur_music: None,
            cur_pos: 0.0,
            prev_music: None,
            prev_pos: 0.0,
            fade: 1.0,
            muted: false,
            voices: [SfxVoice::default(); MAX_VOICES],
            rng_state: 0xD146_0DA5_4202_6111,
        }
    }

    pub fn reset(&mut self) {
        self.cur_music = None;
        self.cur_pos = 0.0;
        self.prev_music = None;
        self.prev_pos = 0.0;
        self.fade = 1.0;
        self.voices = [SfxVoice::default(); MAX_VOICES];
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn set_music(&mut self, snd_id: usize) {
        if snd_id >= NUM_SOUNDS || self.cur_music == Some(snd_id) {
            return;
        }
        self.prev_music = self.cur_music;
        self.prev_pos = self.cur_pos;
        self.cur_music = Some(snd_id);
        self.cur_pos = 0.0;
        self.fade = if self.prev_music.is_some() { 0.0 } else { 0.35 };
    }

    pub fn play_sfx(&mut self, snd_id: usize, pitch_jitter: bool, gain: f32) {
        if snd_id >= NUM_SOUNDS || self.muted {
            return;
        }
        let jitter = if pitch_jitter {
            self.rng_state = self.rng_state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let r = ((self.rng_state >> 40) as f32) / ((1u32 << 24) as f32);
            0.92 + r * 0.16
        } else {
            1.0
        };
        let slot_idx = self.voices.iter().position(|v| !v.active).unwrap_or(0);
        let v = &mut self.voices[slot_idx];
        v.active = true;
        v.snd_id = snd_id;
        v.pos = 0.0;
        v.rate = jitter as f64;
        v.gain = gain;
    }

    #[inline]
    fn sample_linear(samples: &[f32], pos: f64) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }
        let idx = pos.floor() as usize;
        if idx >= samples.len() {
            return 0.0;
        }
        let next = (idx + 1).min(samples.len() - 1);
        let frac = (pos - idx as f64) as f32;
        samples[idx] + (samples[next] - samples[idx]) * frac
    }

    pub fn render_frame(&mut self, target_rate: u32, dt: f32, out: &mut Vec<f32>) {
        let sr = target_rate.max(8000) as f64;
        let frames = ((sr * dt.max(0.0) as f64).round() as usize).clamp(1, 4096);
        if self.muted {
            out.resize(out.len() + frames, 0.0);
            return;
        }
        let assets = bank();
        let fade_step = (1.0 / (sr * 1.15)) as f32;

        out.reserve(frames);
        for _ in 0..frames {
            let mut mix = 0.0f32;

            if self.fade < 1.0 {
                self.fade = (self.fade + fade_step).min(1.0);
            }

            if let Some(mid) = self.cur_music {
                let clip = &assets.sounds[mid];
                if !clip.samples.is_empty() {
                    let s = Self::sample_linear(&clip.samples, self.cur_pos);
                    mix += s * 0.42 * self.fade;
                    self.cur_pos += clip.sample_rate as f64 / sr;
                    if self.cur_pos >= clip.samples.len() as f64 {
                        self.cur_pos -= clip.samples.len() as f64;
                    }
                }
            }

            if self.fade < 1.0 {
                if let Some(pid) = self.prev_music {
                    let clip = &assets.sounds[pid];
                    if !clip.samples.is_empty() {
                        let s = Self::sample_linear(&clip.samples, self.prev_pos);
                        mix += s * 0.42 * (1.0 - self.fade);
                        self.prev_pos += clip.sample_rate as f64 / sr;
                        if self.prev_pos >= clip.samples.len() as f64 {
                            self.prev_pos -= clip.samples.len() as f64;
                        }
                    }
                }
            } else {
                self.prev_music = None;
            }

            for v in &mut self.voices {
                if !v.active {
                    continue;
                }
                let clip = &assets.sounds[v.snd_id];
                if clip.samples.is_empty() {
                    v.active = false;
                    continue;
                }
                mix += Self::sample_linear(&clip.samples, v.pos) * v.gain;
                v.pos += v.rate * (clip.sample_rate as f64 / sr);
                if v.pos >= clip.samples.len() as f64 {
                    v.active = false;
                }
            }

            out.push(mix.clamp(-0.98, 0.98));
        }
    }
}
