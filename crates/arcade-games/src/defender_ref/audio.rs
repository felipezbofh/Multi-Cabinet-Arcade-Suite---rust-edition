#![allow(dead_code, unused_imports, clippy::all)]
//! Native Williams Defender (1980) sound synthesizer.
//!
//! Generates 44,100 Hz mono PCM frames (`735` samples per 60 Hz frame) for:
//! - Multi-beam horizontal laser zap
//! - Filtered jet thrust rumble
//! - Smart Bomb thunder + descending sweep
//! - Enemy, player ship, and planet destruction explosions
//! - Lander warp-in trill & Humanoid abduction alert / rescue arpeggios
//! - Hyperspace warp, extra-life fanfare, and coin tone

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735

/// One-shot Williams Defender sound effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Coin,
    Laser,
    EnemyExplosion,
    SmartBomb,
    Hyperspace,
    WarpIn,
    AbductAlert,
    HumanoidCatch,
    HumanoidDrop,
    PlanetExplosion,
    PlayerDeath,
    ExtraLife,
}

struct SweepVoice {
    active: bool,
    phase: f32,
    start_freq: f32,
    end_freq: f32,
    env: f32,
    decay: f32,
    gain: f32,
}

struct NoiseVoice {
    active: bool,
    env: f32,
    decay: f32,
    lpf: f32,
    lpf_alpha: f32,
    gain: f32,
}

/// Complete real-time Williams Defender audio synthesizer.
pub struct DefenderAudio {
    lfsr: u32,
    laser: SweepVoice,
    warp: SweepVoice,
    alert: SweepVoice,
    noise: NoiseVoice,
    thrust_active: bool,
    thrust_env: f32,
    thrust_lpf: f32,
    fanfare_ticks: u32,
    fanfare_phase: f32,
    fanfare_is_rescue: bool,
    coin_ticks: u32,
    coin_phase: f32,
}

impl Default for DefenderAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl DefenderAudio {
    pub fn new() -> Self {
        Self {
            lfsr: 0x3A5E7,
            laser: SweepVoice {
                active: false,
                phase: 0.0,
                start_freq: 0.0,
                end_freq: 0.0,
                env: 0.0,
                decay: 0.0,
                gain: 0.0,
            },
            warp: SweepVoice {
                active: false,
                phase: 0.0,
                start_freq: 0.0,
                end_freq: 0.0,
                env: 0.0,
                decay: 0.0,
                gain: 0.0,
            },
            alert: SweepVoice {
                active: false,
                phase: 0.0,
                start_freq: 0.0,
                end_freq: 0.0,
                env: 0.0,
                decay: 0.0,
                gain: 0.0,
            },
            noise: NoiseVoice {
                active: false,
                env: 0.0,
                decay: 0.0,
                lpf: 0.0,
                lpf_alpha: 0.08,
                gain: 0.0,
            },
            thrust_active: false,
            thrust_env: 0.0,
            thrust_lpf: 0.0,
            fanfare_ticks: 0,
            fanfare_phase: 0.0,
            fanfare_is_rescue: false,
            coin_ticks: 0,
            coin_phase: 0.0,
        }
    }

    pub fn stop_all(&mut self) {
        self.laser.active = false;
        self.warp.active = false;
        self.alert.active = false;
        self.noise.active = false;
        self.thrust_active = false;
        self.thrust_env = 0.0;
        self.fanfare_ticks = 0;
        self.coin_ticks = 0;
    }

    pub fn set_thrust(&mut self, active: bool) {
        self.thrust_active = active;
    }

    pub fn play_sfx(&mut self, sfx: SfxKind) {
        match sfx {
            SfxKind::Coin => {
                self.coin_ticks = (SAMPLE_RATE as f32 * 0.14) as u32;
                self.coin_phase = 0.0;
            }
            SfxKind::Laser => {
                self.laser = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 1650.0,
                    end_freq: 220.0,
                    env: 1.0,
                    decay: 0.99915,
                    gain: 0.22,
                };
            }
            SfxKind::EnemyExplosion => {
                self.noise = NoiseVoice {
                    active: true,
                    env: 1.0,
                    decay: 0.99968,
                    lpf: 0.0,
                    lpf_alpha: 0.11,
                    gain: 0.38,
                };
            }
            SfxKind::SmartBomb => {
                self.laser = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 620.0,
                    end_freq: 48.0,
                    env: 1.0,
                    decay: 0.99978,
                    gain: 0.28,
                };
                self.noise = NoiseVoice {
                    active: true,
                    env: 1.0,
                    decay: 0.99982,
                    lpf: 0.0,
                    lpf_alpha: 0.07,
                    gain: 0.55,
                };
            }
            SfxKind::Hyperspace => {
                self.warp = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 240.0,
                    end_freq: 1580.0,
                    env: 1.0,
                    decay: 0.9995,
                    gain: 0.22,
                };
            }
            SfxKind::WarpIn => {
                self.warp = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 310.0,
                    end_freq: 980.0,
                    env: 1.0,
                    decay: 0.99955,
                    gain: 0.16,
                };
            }
            SfxKind::AbductAlert => {
                self.alert = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 920.0,
                    end_freq: 640.0,
                    env: 1.0,
                    decay: 0.99945,
                    gain: 0.20,
                };
            }
            SfxKind::HumanoidCatch | SfxKind::HumanoidDrop => {
                self.fanfare_ticks = (SAMPLE_RATE as f32 * 0.30) as u32;
                self.fanfare_phase = 0.0;
                self.fanfare_is_rescue = true;
            }
            SfxKind::PlanetExplosion => {
                self.noise = NoiseVoice {
                    active: true,
                    env: 1.0,
                    decay: 0.99993,
                    lpf: 0.0,
                    lpf_alpha: 0.04,
                    gain: 0.65,
                };
            }
            SfxKind::PlayerDeath => {
                self.laser = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 480.0,
                    end_freq: 55.0,
                    env: 1.0,
                    decay: 0.99985,
                    gain: 0.26,
                };
                self.noise = NoiseVoice {
                    active: true,
                    env: 1.0,
                    decay: 0.99989,
                    lpf: 0.0,
                    lpf_alpha: 0.055,
                    gain: 0.58,
                };
            }
            SfxKind::ExtraLife => {
                self.fanfare_ticks = (SAMPLE_RATE as f32 * 0.45) as u32;
                self.fanfare_phase = 0.0;
                self.fanfare_is_rescue = false;
            }
        }
    }

    #[inline]
    fn next_noise(&mut self) -> f32 {
        let bit = ((self.lfsr >> 17) ^ (self.lfsr >> 14)) & 1;
        self.lfsr = ((self.lfsr << 1) | bit) & 0x3FFFF;
        if self.lfsr == 0 {
            self.lfsr = 0x1A2B3;
        }
        if (self.lfsr & 1) != 0 { 1.0 } else { -1.0 }
    }

    #[inline]
    fn step_sweep(v: &mut SweepVoice, sr: f32) -> f32 {
        if !v.active {
            return 0.0;
        }
        let f = v.end_freq + (v.start_freq - v.end_freq) * v.env;
        v.phase = (v.phase + f / sr) % 1.0;
        let sq = if v.phase < 0.42 { 1.0 } else { -1.0 };
        let out = sq * v.env * v.gain;
        v.env *= v.decay;
        if v.env < 0.006 {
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

            mix += Self::step_sweep(&mut self.laser, sr);
            mix += Self::step_sweep(&mut self.warp, sr);
            mix += Self::step_sweep(&mut self.alert, sr);

            // Jet thrust rumble
            let target = if self.thrust_active { 1.0 } else { 0.0 };
            let rate = if self.thrust_active { 0.015 } else { 0.005 };
            self.thrust_env += (target - self.thrust_env) * rate;
            if self.thrust_env > 0.002 {
                self.thrust_lpf += 0.032 * (noise - self.thrust_lpf);
                mix += self.thrust_lpf * self.thrust_env * 0.35;
            }

            // Explosion noise
            if self.noise.active {
                self.noise.lpf += self.noise.lpf_alpha * (noise - self.noise.lpf);
                mix += self.noise.lpf * self.noise.env * self.noise.gain;
                self.noise.env *= self.noise.decay;
                if self.noise.env < 0.005 {
                    self.noise.active = false;
                }
            }

            // Rescue / extra-life arpeggio
            if self.fanfare_ticks > 0 {
                let total = if self.fanfare_is_rescue {
                    (SAMPLE_RATE as f32 * 0.30) as u32
                } else {
                    (SAMPLE_RATE as f32 * 0.45) as u32
                };
                let elapsed = total - self.fanfare_ticks;
                let step = (elapsed * 4) / total.max(1);
                let note = if self.fanfare_is_rescue {
                    match step {
                        0 => 587.33,
                        1 => 783.99,
                        2 => 987.77,
                        _ => 1174.66,
                    }
                } else {
                    match step {
                        0 => 523.25,
                        1 => 659.25,
                        2 => 783.99,
                        _ => 1046.50,
                    }
                };
                self.fanfare_phase = (self.fanfare_phase + note / sr) % 1.0;
                let sq = if self.fanfare_phase < 0.5 { 1.0 } else { -1.0 };
                mix += sq * 0.16;
                self.fanfare_ticks -= 1;
            }

            // Coin credit tone
            if self.coin_ticks > 0 {
                let elapsed = (SAMPLE_RATE as f32 * 0.14) as u32 - self.coin_ticks;
                let freq = if elapsed < SAMPLE_RATE / 25 { 980.0 } else { 1318.0 };
                self.coin_phase = (self.coin_phase + freq / sr) % 1.0;
                let sq = if self.coin_phase < 0.5 { 1.0 } else { -1.0 };
                mix += sq * 0.15;
                self.coin_ticks -= 1;
            }

            out.push((mix * 0.85).tanh().clamp(-1.0, 1.0));
        }
    }
}
