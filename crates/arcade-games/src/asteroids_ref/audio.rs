#![allow(dead_code, unused_imports, clippy::all)]
//! Native Atari Asteroids (1979) discrete & LFSR sound synthesizer.
//!
//! Generates 44,100 Hz mono PCM frames (`735` samples per 60 Hz frame) for:
//! - Dynamic two-tone heartbeat thump
//! - Player and saucer laser fire sweeps
//! - Low-pass filtered LFSR ship thrust rumble
//! - Size-scaled asteroid and player ship explosions
//! - Large and small flying saucer FM warble loops
//! - Extra-life 3-pulse chime, hyperspace warp, and coin credit tone

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735

/// Discrete explosion intensities matching Atari Asteroids hardware filter bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplosionSize {
    Small,
    Medium,
    Large,
    Ship,
}

/// Active flying saucer warble state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaucerSound {
    Off,
    Large,
    Small,
}

/// One-shot sound effects triggerable by the game simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Coin,
    Fire,
    SaucerFire,
    Hyperspace,
    ExtraLife,
    Explosion(ExplosionSize),
}

struct ThumpState {
    active: bool,
    phase: f32,
    freq: f32,
    env: f32,
    lpf: f32,
}

struct SweepVoice {
    active: bool,
    phase: f32,
    freq: f32,
    end_freq: f32,
    decay: f32,
    env: f32,
    gain: f32,
}

struct ExplosionVoice {
    active: bool,
    env: f32,
    decay: f32,
    lpf: f32,
    lpf_alpha: f32,
    gain: f32,
    sub_phase: f32,
    sub_gain: f32,
}

/// Complete real-time Atari Asteroids audio synthesizer.
pub struct AsteroidsAudio {
    lfsr: u32,
    thump: ThumpState,
    player_fire: SweepVoice,
    saucer_fire: SweepVoice,
    hyperspace: SweepVoice,
    explosion: ExplosionVoice,
    thrust_active: bool,
    thrust_env: f32,
    thrust_lpf1: f32,
    thrust_lpf2: f32,
    saucer_mode: SaucerSound,
    saucer_carrier_phase: f32,
    saucer_lfo_phase: f32,
    extra_life_ticks: u32,
    extra_life_phase: f32,
    coin_ticks: u32,
    coin_phase: f32,
}

impl Default for AsteroidsAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl AsteroidsAudio {
    pub fn new() -> Self {
        Self {
            lfsr: 0x7FFF,
            thump: ThumpState {
                active: false,
                phase: 0.0,
                freq: 72.0,
                env: 0.0,
                lpf: 0.0,
            },
            player_fire: SweepVoice {
                active: false,
                phase: 0.0,
                freq: 0.0,
                end_freq: 0.0,
                decay: 0.0,
                env: 0.0,
                gain: 0.0,
            },
            saucer_fire: SweepVoice {
                active: false,
                phase: 0.0,
                freq: 0.0,
                end_freq: 0.0,
                decay: 0.0,
                env: 0.0,
                gain: 0.0,
            },
            hyperspace: SweepVoice {
                active: false,
                phase: 0.0,
                freq: 0.0,
                end_freq: 0.0,
                decay: 0.0,
                env: 0.0,
                gain: 0.0,
            },
            explosion: ExplosionVoice {
                active: false,
                env: 0.0,
                decay: 0.0,
                lpf: 0.0,
                lpf_alpha: 0.03,
                gain: 0.0,
                sub_phase: 0.0,
                sub_gain: 0.0,
            },
            thrust_active: false,
            thrust_env: 0.0,
            thrust_lpf1: 0.0,
            thrust_lpf2: 0.0,
            saucer_mode: SaucerSound::Off,
            saucer_carrier_phase: 0.0,
            saucer_lfo_phase: 0.0,
            extra_life_ticks: 0,
            extra_life_phase: 0.0,
            coin_ticks: 0,
            coin_phase: 0.0,
        }
    }

    pub fn stop_all(&mut self) {
        self.thump.active = false;
        self.player_fire.active = false;
        self.saucer_fire.active = false;
        self.hyperspace.active = false;
        self.explosion.active = false;
        self.thrust_active = false;
        self.thrust_env = 0.0;
        self.saucer_mode = SaucerSound::Off;
        self.extra_life_ticks = 0;
        self.coin_ticks = 0;
    }

    pub fn set_thrust(&mut self, active: bool) {
        self.thrust_active = active;
    }

    pub fn set_saucer(&mut self, mode: SaucerSound) {
        if self.saucer_mode != mode {
            self.saucer_mode = mode;
            if mode == SaucerSound::Off {
                self.saucer_carrier_phase = 0.0;
                self.saucer_lfo_phase = 0.0;
            }
        }
    }

    /// Triggers one pulse of the classic alternating low/high heartbeat thump.
    pub fn trigger_thump(&mut self, high_tone: bool) {
        self.thump.active = true;
        self.thump.phase = 0.0;
        self.thump.freq = if high_tone { 78.0 } else { 64.0 };
        self.thump.env = 1.0;
    }

    pub fn play_sfx(&mut self, sfx: SfxKind) {
        match sfx {
            SfxKind::Coin => {
                self.coin_ticks = (SAMPLE_RATE as f32 * 0.14) as u32;
                self.coin_phase = 0.0;
            }
            SfxKind::Fire => {
                self.player_fire = SweepVoice {
                    active: true,
                    phase: 0.0,
                    freq: 1180.0,
                    end_freq: 210.0,
                    decay: 0.99942,
                    env: 1.0,
                    gain: 0.24,
                };
            }
            SfxKind::SaucerFire => {
                self.saucer_fire = SweepVoice {
                    active: true,
                    phase: 0.0,
                    freq: 1480.0,
                    end_freq: 330.0,
                    decay: 0.99935,
                    env: 1.0,
                    gain: 0.20,
                };
            }
            SfxKind::Hyperspace => {
                self.hyperspace = SweepVoice {
                    active: true,
                    phase: 0.0,
                    freq: 260.0,
                    end_freq: 1320.0,
                    decay: 0.99955,
                    env: 0.9,
                    gain: 0.20,
                };
            }
            SfxKind::ExtraLife => {
                self.extra_life_ticks = (SAMPLE_RATE as f32 * 0.36) as u32;
                self.extra_life_phase = 0.0;
            }
            SfxKind::Explosion(size) => {
                let (lpf_alpha, decay, gain, sub_gain) = match size {
                    ExplosionSize::Small => (0.075, 0.99968, 0.36, 0.05),
                    ExplosionSize::Medium => (0.045, 0.99978, 0.44, 0.10),
                    ExplosionSize::Large => (0.026, 0.99985, 0.52, 0.16),
                    ExplosionSize::Ship => (0.032, 0.99990, 0.62, 0.22),
                };
                self.explosion = ExplosionVoice {
                    active: true,
                    env: 1.0,
                    decay,
                    lpf: self.explosion.lpf * 0.3,
                    lpf_alpha,
                    gain,
                    sub_phase: 0.0,
                    sub_gain,
                };
            }
        }
    }

    #[inline]
    fn next_noise(&mut self) -> f32 {
        // 15-bit Atari-style LFSR (taps 14 and 13)
        let bit = ((self.lfsr >> 14) ^ (self.lfsr >> 13)) & 1;
        self.lfsr = ((self.lfsr << 1) | bit) & 0x7FFF;
        if self.lfsr == 0 {
            self.lfsr = 0x5555;
        }
        if (self.lfsr & 1) != 0 { 1.0 } else { -1.0 }
    }

    #[inline]
    fn step_sweep(v: &mut SweepVoice, sr: f32) -> f32 {
        if !v.active {
            return 0.0;
        }
        let cur_freq = v.end_freq + (v.freq - v.end_freq) * v.env;
        v.phase = (v.phase + cur_freq / sr) % 1.0;
        let wave = if v.phase < 0.38 { 1.0 } else { -1.0 };
        let out = wave * v.env * v.gain;
        v.env *= v.decay;
        if v.env < 0.008 {
            v.active = false;
        }
        out
    }

    /// Synthesizes one 60 Hz frame (`735` samples) into `out`.
    pub fn step_frame_audio(&mut self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(SAMPLES_PER_FRAME);
        let sr = SAMPLE_RATE as f32;

        for _ in 0..SAMPLES_PER_FRAME {
            let noise = self.next_noise();
            let mut mix = 0.0f32;

            // 1. Heartbeat thump
            if self.thump.active {
                self.thump.phase = (self.thump.phase + self.thump.freq / sr) % 1.0;
                let sq = if self.thump.phase < 0.5 { 1.0 } else { -1.0 };
                self.thump.lpf += 0.045 * (sq - self.thump.lpf);
                mix += self.thump.lpf * self.thump.env * 0.42;
                self.thump.env *= 0.99905;
                if self.thump.env < 0.006 {
                    self.thump.active = false;
                }
            }

            // 2. Player fire, saucer fire, hyperspace
            mix += Self::step_sweep(&mut self.player_fire, sr);
            mix += Self::step_sweep(&mut self.saucer_fire, sr);
            mix += Self::step_sweep(&mut self.hyperspace, sr);

            // 3. Thrust rumble
            let target_thrust = if self.thrust_active { 1.0 } else { 0.0 };
            let rate = if self.thrust_active { 0.012 } else { 0.004 };
            self.thrust_env += (target_thrust - self.thrust_env) * rate;
            if self.thrust_env > 0.002 {
                self.thrust_lpf1 += 0.036 * (noise - self.thrust_lpf1);
                self.thrust_lpf2 += 0.028 * (self.thrust_lpf1 - self.thrust_lpf2);
                mix += self.thrust_lpf2 * self.thrust_env * 0.48;
            }

            // 4. Explosion burst
            if self.explosion.active {
                self.explosion.lpf += self.explosion.lpf_alpha * (noise - self.explosion.lpf);
                self.explosion.sub_phase = (self.explosion.sub_phase + 52.0 / sr) % 1.0;
                let sub = (self.explosion.sub_phase * std::f32::consts::TAU).sin()
                    * self.explosion.sub_gain;
                mix += (self.explosion.lpf * self.explosion.gain + sub) * self.explosion.env;
                self.explosion.env *= self.explosion.decay;
                if self.explosion.env < 0.005 {
                    self.explosion.active = false;
                }
            }

            // 5. Saucer warble loop
            if self.saucer_mode != SaucerSound::Off {
                let (base_hz, depth_hz, lfo_hz, gain) = match self.saucer_mode {
                    SaucerSound::Large => (188.0, 52.0, 7.6, 0.16),
                    SaucerSound::Small => (535.0, 125.0, 14.5, 0.14),
                    SaucerSound::Off => (0.0, 0.0, 0.0, 0.0),
                };
                self.saucer_lfo_phase = (self.saucer_lfo_phase + lfo_hz / sr) % 1.0;
                let tri = if self.saucer_lfo_phase < 0.5 {
                    self.saucer_lfo_phase * 4.0 - 1.0
                } else {
                    3.0 - self.saucer_lfo_phase * 4.0
                };
                let freq = base_hz + tri * depth_hz;
                self.saucer_carrier_phase = (self.saucer_carrier_phase + freq / sr) % 1.0;
                let wave = if self.saucer_carrier_phase < 0.5 {
                    0.75
                } else {
                    -0.75
                };
                mix += wave * gain;
            }

            // 6. Extra-life 3-beep chime
            if self.extra_life_ticks > 0 {
                let elapsed = (SAMPLE_RATE as f32 * 0.36) as u32 - self.extra_life_ticks;
                let ms = (elapsed * 1000) / SAMPLE_RATE;
                let gate = ms < 75 || (135..210).contains(&ms) || (270..355).contains(&ms);
                self.extra_life_phase = (self.extra_life_phase + 1480.0 / sr) % 1.0;
                if gate {
                    let sq = if self.extra_life_phase < 0.5 { 1.0 } else { -1.0 };
                    mix += sq * 0.18;
                }
                self.extra_life_ticks -= 1;
            }

            // 7. Coin credit tone
            if self.coin_ticks > 0 {
                let elapsed = (SAMPLE_RATE as f32 * 0.14) as u32 - self.coin_ticks;
                let freq = if elapsed < SAMPLE_RATE / 25 { 980.0 } else { 1318.0 };
                self.coin_phase = (self.coin_phase + freq / sr) % 1.0;
                let sq = if self.coin_phase < 0.5 { 1.0 } else { -1.0 };
                mix += sq * 0.16;
                self.coin_ticks -= 1;
            }

            // Soft limiter to prevent harsh clipping when multiple explosions overlap
            let limited = (mix * 0.85).tanh().clamp(-1.0, 1.0);
            out.push(limited);
        }
    }
}
