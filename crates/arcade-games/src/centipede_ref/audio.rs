#![allow(dead_code, unused_imports, clippy::all)]
//! Native Atari Centipede (1980) POKEY-inspired audio synthesizer.
//!
//! Generates 44,100 Hz mono PCM frames (`735` samples per 60 Hz frame) for:
//! - Centipede rhythmic march pulse (scales tempo/pitch as segments shrink)
//! - Player bug-blaster laser fire & segment/mushroom pops
//! - Spider bouncing warble loop
//! - Flea descending whistle
//! - Scorpion metallic trill
//! - Player & enemy poly-noise explosions
//! - Mushroom restoration plinks, extra-life fanfare (12,000 pts), and coin tone

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735

/// One-shot Centipede sound effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Coin,
    Fire,
    HitSegment,
    HitMushroom,
    MushroomRestore,
    ExplosionEnemy,
    ExplosionPlayer,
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

/// Complete real-time Atari Centipede audio synthesizer.
pub struct CentipedeAudio {
    lfsr: u32,
    fire: SweepVoice,
    pop: SweepVoice,
    noise: NoiseVoice,

    centipede_active: bool,
    centipede_segments: usize,
    centipede_phase: f32,
    centipede_gate_phase: f32,

    spider_active: bool,
    spider_phase: f32,
    spider_lfo_phase: f32,

    flea_active: bool,
    flea_progress: f32,
    flea_phase: f32,

    scorpion_active: bool,
    scorpion_phase: f32,
    scorpion_lfo_phase: f32,

    extra_life_ticks: u32,
    extra_life_phase: f32,
    coin_ticks: u32,
    coin_phase: f32,
}

impl Default for CentipedeAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl CentipedeAudio {
    pub fn new() -> Self {
        Self {
            lfsr: 0x1FFFF,
            fire: SweepVoice {
                active: false,
                phase: 0.0,
                start_freq: 0.0,
                end_freq: 0.0,
                env: 0.0,
                decay: 0.0,
                gain: 0.0,
            },
            pop: SweepVoice {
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
                lpf_alpha: 0.05,
                gain: 0.0,
            },
            centipede_active: false,
            centipede_segments: 0,
            centipede_phase: 0.0,
            centipede_gate_phase: 0.0,
            spider_active: false,
            spider_phase: 0.0,
            spider_lfo_phase: 0.0,
            flea_active: false,
            flea_progress: 0.0,
            flea_phase: 0.0,
            scorpion_active: false,
            scorpion_phase: 0.0,
            scorpion_lfo_phase: 0.0,
            extra_life_ticks: 0,
            extra_life_phase: 0.0,
            coin_ticks: 0,
            coin_phase: 0.0,
        }
    }

    pub fn stop_all(&mut self) {
        self.fire.active = false;
        self.pop.active = false;
        self.noise.active = false;
        self.centipede_active = false;
        self.spider_active = false;
        self.flea_active = false;
        self.scorpion_active = false;
        self.extra_life_ticks = 0;
        self.coin_ticks = 0;
    }

    pub fn set_centipede(&mut self, active: bool, segment_count: usize) {
        self.centipede_active = active && segment_count > 0;
        self.centipede_segments = segment_count;
    }

    pub fn set_spider(&mut self, active: bool) {
        self.spider_active = active;
    }

    pub fn set_flea(&mut self, active: bool, progress: f32) {
        self.flea_active = active;
        self.flea_progress = progress.clamp(0.0, 1.0);
    }

    pub fn set_scorpion(&mut self, active: bool) {
        self.scorpion_active = active;
    }

    pub fn play_sfx(&mut self, sfx: SfxKind) {
        match sfx {
            SfxKind::Coin => {
                self.coin_ticks = (SAMPLE_RATE as f32 * 0.14) as u32;
                self.coin_phase = 0.0;
            }
            SfxKind::Fire => {
                self.fire = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 1450.0,
                    end_freq: 310.0,
                    env: 1.0,
                    decay: 0.9988,
                    gain: 0.18,
                };
            }
            SfxKind::HitSegment => {
                self.pop = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 760.0,
                    end_freq: 340.0,
                    env: 1.0,
                    decay: 0.9989,
                    gain: 0.22,
                };
            }
            SfxKind::HitMushroom => {
                self.pop = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 460.0,
                    end_freq: 190.0,
                    env: 1.0,
                    decay: 0.9982,
                    gain: 0.16,
                };
            }
            SfxKind::MushroomRestore => {
                self.pop = SweepVoice {
                    active: true,
                    phase: 0.0,
                    start_freq: 520.0,
                    end_freq: 920.0,
                    env: 1.0,
                    decay: 0.9985,
                    gain: 0.16,
                };
            }
            SfxKind::ExplosionEnemy => {
                self.noise = NoiseVoice {
                    active: true,
                    env: 1.0,
                    decay: 0.99965,
                    lpf: 0.0,
                    lpf_alpha: 0.14,
                    gain: 0.34,
                };
            }
            SfxKind::ExplosionPlayer => {
                self.noise = NoiseVoice {
                    active: true,
                    env: 1.0,
                    decay: 0.99988,
                    lpf: 0.0,
                    lpf_alpha: 0.06,
                    gain: 0.50,
                };
            }
            SfxKind::ExtraLife => {
                self.extra_life_ticks = (SAMPLE_RATE as f32 * 0.48) as u32;
                self.extra_life_phase = 0.0;
            }
        }
    }

    #[inline]
    fn next_poly_noise(&mut self) -> f32 {
        let bit = ((self.lfsr >> 16) ^ (self.lfsr >> 11)) & 1;
        self.lfsr = ((self.lfsr << 1) | bit) & 0x1FFFF;
        if self.lfsr == 0 {
            self.lfsr = 0x13579;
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
        let sq = if v.phase < 0.5 { 1.0 } else { -1.0 };
        let out = sq * v.env * v.gain;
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
            let poly = self.next_poly_noise();
            let mut mix = 0.0f32;

            // 1. Player fire & pop
            mix += Self::step_sweep(&mut self.fire, sr);
            mix += Self::step_sweep(&mut self.pop, sr);

            // 2. Centipede march buzz
            if self.centipede_active {
                let segs = self.centipede_segments.clamp(1, 12) as f32;
                let step_hz = 7.5 + (12.0 - segs) * 0.65;
                let tone_hz = 96.0 + (12.0 - segs) * 4.5;
                self.centipede_gate_phase = (self.centipede_gate_phase + step_hz / sr) % 1.0;
                self.centipede_phase = (self.centipede_phase + tone_hz / sr) % 1.0;
                if self.centipede_gate_phase < 0.45 {
                    let sq = if self.centipede_phase < 0.35 { 1.0 } else { -1.0 };
                    mix += sq * 0.11;
                }
            }

            // 3. Spider bouncing warble
            if self.spider_active {
                self.spider_lfo_phase = (self.spider_lfo_phase + 11.5 / sr) % 1.0;
                let step_idx = (self.spider_lfo_phase * 4.0) as usize;
                let freq = match step_idx {
                    0 => 280.0,
                    1 => 420.0,
                    2 => 540.0,
                    _ => 350.0,
                };
                self.spider_phase = (self.spider_phase + freq / sr) % 1.0;
                let sq = if self.spider_phase < 0.5 { 1.0 } else { -1.0 };
                mix += sq * 0.10;
            }

            // 4. Flea descending whistle
            if self.flea_active {
                let freq = 1120.0 - self.flea_progress * 820.0;
                self.flea_phase = (self.flea_phase + freq / sr) % 1.0;
                let sq = if self.flea_phase < 0.5 { 1.0 } else { -1.0 };
                mix += sq * 0.12;
            }

            // 5. Scorpion metallic trill
            if self.scorpion_active {
                self.scorpion_lfo_phase = (self.scorpion_lfo_phase + 18.0 / sr) % 1.0;
                let freq = if self.scorpion_lfo_phase < 0.5 {
                    410.0
                } else {
                    585.0
                };
                self.scorpion_phase = (self.scorpion_phase + freq / sr) % 1.0;
                let sq = if self.scorpion_phase < 0.5 { 1.0 } else { -1.0 };
                mix += sq * 0.11;
            }

            // 6. Poly-noise explosion
            if self.noise.active {
                self.noise.lpf += self.noise.lpf_alpha * (poly - self.noise.lpf);
                mix += self.noise.lpf * self.noise.env * self.noise.gain;
                self.noise.env *= self.noise.decay;
                if self.noise.env < 0.006 {
                    self.noise.active = false;
                }
            }

            // 7. Extra-life fanfare
            if self.extra_life_ticks > 0 {
                let elapsed = (SAMPLE_RATE as f32 * 0.48) as u32 - self.extra_life_ticks;
                let note = match (elapsed * 4) / (SAMPLE_RATE as f32 * 0.48) as u32 {
                    0 => 523.25,
                    1 => 659.25,
                    2 => 783.99,
                    _ => 1046.50,
                };
                self.extra_life_phase = (self.extra_life_phase + note / sr) % 1.0;
                let sq = if self.extra_life_phase < 0.5 { 1.0 } else { -1.0 };
                mix += sq * 0.16;
                self.extra_life_ticks -= 1;
            }

            // 8. Coin tone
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
