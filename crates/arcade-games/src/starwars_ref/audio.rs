#![allow(dead_code, unused_imports, clippy::all)]
//! Native 44.1 kHz Quad-POKEY + TMS5220-inspired Star Wars arcade synthesizer.
//!
//! Synthesizes heroic dual-voice brass fanfares, converging X-Wing quad-laser blasts,
//! twin-ion TIE Fighter screams, plasma fireballs, R2-D2 astromech trills, cockpit
//! deflector shield alarms, proton torpedo warbles, and the cataclysmic Death Star explosion
//! with zero external audio files or ROMs.

use std::f32::consts::TAU;

use crate::starwars_ref::assets::{FORCE_MOTIF_NOTES, MAIN_FANFARE_NOTES, VICTORY_FANFARE_NOTES};

pub const SAMPLE_RATE: f32 = 44_100.0;
pub const SAMPLES_PER_FRAME: usize = 735; // 44,100 Hz / 60 FPS

#[derive(Clone, Copy, Debug)]
struct ToneSweep {
    active: bool,
    freq: f32,
    end_freq: f32,
    phase: f32,
    phase2: f32,
    detune: f32,
    vibrato_hz: f32,
    vibrato_depth: f32,
    vibrato_phase: f32,
    amp: f32,
    elapsed: u32,
    duration: u32,
    square_mix: f32,
}

impl Default for ToneSweep {
    fn default() -> Self {
        Self {
            active: false,
            freq: 440.0,
            end_freq: 440.0,
            phase: 0.0,
            phase2: 0.0,
            detune: 1.006,
            vibrato_hz: 0.0,
            vibrato_depth: 0.0,
            vibrato_phase: 0.0,
            amp: 0.0,
            elapsed: 0,
            duration: 1,
            square_mix: 0.7,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct NoiseBurst {
    active: bool,
    amp: f32,
    lp_state: f32,
    cutoff: f32,
    rumble_phase: f32,
    rumble_freq: f32,
    elapsed: u32,
    duration: u32,
}

pub struct StarWarsAudio {
    pub muted: bool,
    // Dual-voice Quad-POKEY melody sequencer
    melody: &'static [(f32, f32, u16)],
    melody_idx: usize,
    melody_sample_rem: u32,
    melody_total_samples: u32,
    lead_phase: f32,
    harm_phase: f32,

    // R2-D2 astromech sequence
    r2_notes: [(f32, u32); 7],
    r2_len: usize,
    r2_idx: usize,
    r2_rem: u32,
    r2_phase: f32,

    // Polyphonic SFX channels
    laser_voice: ToneSweep,
    tie_voice: ToneSweep,
    torpedo_voice: ToneSweep,
    alarm_voice: ToneSweep,
    noise_voice: NoiseBurst,

    // 17-bit POKEY polynomial LFSR
    lfsr: u32,
}

impl Default for StarWarsAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl StarWarsAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            melody: &[],
            melody_idx: 0,
            melody_sample_rem: 0,
            melody_total_samples: 1,
            lead_phase: 0.0,
            harm_phase: 0.0,
            r2_notes: [(0.0, 0); 7],
            r2_len: 0,
            r2_idx: 0,
            r2_rem: 0,
            r2_phase: 0.0,
            laser_voice: ToneSweep::default(),
            tie_voice: ToneSweep::default(),
            torpedo_voice: ToneSweep::default(),
            alarm_voice: ToneSweep::default(),
            noise_voice: NoiseBurst::default(),
            lfsr: 0x1_ACE1,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    fn start_melody(&mut self, notes: &'static [(f32, f32, u16)]) {
        self.melody = notes;
        self.melody_idx = 0;
        if let Some(&(_, _, ms)) = notes.first() {
            let samples = ((ms as f32 * 0.001) * SAMPLE_RATE).max(1.0) as u32;
            self.melody_sample_rem = samples;
            self.melody_total_samples = samples;
        } else {
            self.melody_sample_rem = 0;
        }
    }

    pub fn play_main_fanfare(&mut self) {
        self.start_melody(MAIN_FANFARE_NOTES);
    }

    pub fn play_force_motif(&mut self) {
        self.start_melody(FORCE_MOTIF_NOTES);
    }

    pub fn play_victory_fanfare(&mut self) {
        self.start_melody(VICTORY_FANFARE_NOTES);
    }

    pub fn play_coin(&mut self) {
        self.alarm_voice = ToneSweep {
            active: true,
            freq: 987.77,
            end_freq: 1318.51,
            phase: 0.0,
            phase2: 0.0,
            detune: 1.003,
            vibrato_hz: 0.0,
            vibrato_depth: 0.0,
            vibrato_phase: 0.0,
            amp: 0.24,
            elapsed: 0,
            duration: (SAMPLE_RATE * 0.14) as u32,
            square_mix: 0.85,
        };
    }

    pub fn play_quad_laser(&mut self) {
        self.laser_voice = ToneSweep {
            active: true,
            freq: 1480.0,
            end_freq: 215.0,
            phase: 0.0,
            phase2: 0.25,
            detune: 1.018,
            vibrato_hz: 38.0,
            vibrato_depth: 0.03,
            vibrato_phase: 0.0,
            amp: 0.26,
            elapsed: 0,
            duration: (SAMPLE_RATE * 0.115) as u32,
            square_mix: 0.65,
        };
    }

    pub fn play_tie_scream(&mut self) {
        self.tie_voice = ToneSweep {
            active: true,
            freq: 960.0,
            end_freq: 540.0,
            phase: 0.0,
            phase2: 0.13,
            detune: 1.075, // Iconic dissonant twin-ion howl
            vibrato_hz: 26.0,
            vibrato_depth: 0.045,
            vibrato_phase: 0.0,
            amp: 0.17,
            elapsed: 0,
            duration: (SAMPLE_RATE * 0.34) as u32,
            square_mix: 0.80,
        };
    }

    pub fn play_fireball_shot(&mut self) {
        self.tie_voice = ToneSweep {
            active: true,
            freq: 620.0,
            end_freq: 185.0,
            phase: 0.0,
            phase2: 0.0,
            detune: 1.04,
            vibrato_hz: 45.0,
            vibrato_depth: 0.08,
            vibrato_phase: 0.0,
            amp: 0.18,
            elapsed: 0,
            duration: (SAMPLE_RATE * 0.13) as u32,
            square_mix: 0.75,
        };
    }

    pub fn play_torpedo_fire(&mut self) {
        self.torpedo_voice = ToneSweep {
            active: true,
            freq: 360.0,
            end_freq: 1180.0,
            phase: 0.0,
            phase2: 0.2,
            detune: 1.022,
            vibrato_hz: 32.0,
            vibrato_depth: 0.09,
            vibrato_phase: 0.0,
            amp: 0.28,
            elapsed: 0,
            duration: (SAMPLE_RATE * 0.42) as u32,
            square_mix: 0.55,
        };
    }

    pub fn play_trench_lock_beep(&mut self) {
        if self.alarm_voice.active {
            return;
        }
        self.alarm_voice = ToneSweep {
            active: true,
            freq: 1174.66,
            end_freq: 1174.66,
            phase: 0.0,
            phase2: 0.0,
            detune: 1.002,
            vibrato_hz: 0.0,
            vibrato_depth: 0.0,
            vibrato_phase: 0.0,
            amp: 0.14,
            elapsed: 0,
            duration: (SAMPLE_RATE * 0.055) as u32,
            square_mix: 0.9,
        };
    }

    pub fn play_shield_hit(&mut self) {
        self.alarm_voice = ToneSweep {
            active: true,
            freq: 240.0,
            end_freq: 110.0,
            phase: 0.0,
            phase2: 0.5,
            detune: 1.12,
            vibrato_hz: 52.0,
            vibrato_depth: 0.12,
            vibrato_phase: 0.0,
            amp: 0.30,
            elapsed: 0,
            duration: (SAMPLE_RATE * 0.28) as u32,
            square_mix: 0.9,
        };
        self.noise_voice = NoiseBurst {
            active: true,
            amp: 0.30,
            lp_state: 0.0,
            cutoff: 0.22,
            rumble_phase: 0.0,
            rumble_freq: 78.0,
            elapsed: 0,
            duration: (SAMPLE_RATE * 0.26) as u32,
        };
    }

    pub fn play_explosion(&mut self, big: bool) {
        self.noise_voice = NoiseBurst {
            active: true,
            amp: if big { 0.34 } else { 0.22 },
            lp_state: 0.0,
            cutoff: if big { 0.16 } else { 0.30 },
            rumble_phase: 0.0,
            rumble_freq: if big { 64.0 } else { 105.0 },
            elapsed: 0,
            duration: (SAMPLE_RATE * if big { 0.42 } else { 0.18 }) as u32,
        };
    }

    pub fn play_death_star_explosion(&mut self) {
        self.noise_voice = NoiseBurst {
            active: true,
            amp: 0.42,
            lp_state: 0.0,
            cutoff: 0.12,
            rumble_phase: 0.0,
            rumble_freq: 46.0,
            elapsed: 0,
            duration: (SAMPLE_RATE * 1.65) as u32,
        };
        self.play_victory_fanfare();
    }

    pub fn play_r2d2_chirp(&mut self) {
        let d = (SAMPLE_RATE * 0.042) as u32;
        self.r2_notes = [
            (1320.0, d),
            (1760.0, d),
            (1180.0, d),
            (2093.0, d + d / 2),
            (1568.0, d),
            (2349.0, d),
            (1975.0, d + d / 2),
        ];
        self.r2_len = 7;
        self.r2_idx = 0;
        self.r2_rem = self.r2_notes[0].1;
    }

    #[inline]
    fn next_noise(&mut self) -> f32 {
        let bit = ((self.lfsr >> 0) ^ (self.lfsr >> 5)) & 1;
        self.lfsr = (self.lfsr >> 1) | (bit << 16);
        if (self.lfsr & 1) != 0 {
            1.0
        } else {
            -1.0
        }
    }

    #[inline]
    fn step_sweep(v: &mut ToneSweep) -> f32 {
        if !v.active {
            return 0.0;
        }
        let t = v.elapsed as f32 / v.duration.max(1) as f32;
        let base_f = v.freq + (v.end_freq - v.freq) * t;
        v.vibrato_phase = (v.vibrato_phase + v.vibrato_hz / SAMPLE_RATE).fract();
        let vib = 1.0 + (v.vibrato_phase * TAU).sin() * v.vibrato_depth;
        let f1 = (base_f * vib).max(30.0);
        let f2 = (f1 * v.detune).max(30.0);

        v.phase = (v.phase + f1 / SAMPLE_RATE).fract();
        v.phase2 = (v.phase2 + f2 / SAMPLE_RATE).fract();

        let sq = if v.phase < 0.5 { 1.0 } else { -1.0 };
        let saw2 = v.phase2 * 2.0 - 1.0;
        let wave = sq * v.square_mix + saw2 * (1.0 - v.square_mix);
        let env = (1.0 - t).powf(1.35);

        v.elapsed += 1;
        if v.elapsed >= v.duration {
            v.active = false;
        }
        wave * v.amp * env
    }

    /// Synthesizes one 60 Hz frame (`735` mono `f32` samples at `44,100 Hz`).
    pub fn generate_frame(&mut self) -> Vec<f32> {
        let mut out = vec![0.0_f32; SAMPLES_PER_FRAME];
        if self.muted {
            return out;
        }

        for sample in &mut out {
            let mut mix = 0.0_f32;

            // 1. Quad-POKEY Dual-Voice Brass Melody
            if self.melody_idx < self.melody.len() && self.melody_sample_rem > 0 {
                let (f_lead, f_harm, _) = self.melody[self.melody_idx];
                let progress =
                    1.0 - (self.melody_sample_rem as f32 / self.melody_total_samples.max(1) as f32);
                let gate = if progress < 0.88 { 1.0 } else { 0.25 };
                let attack = (progress * 18.0).min(1.0);

                if f_lead > 20.0 {
                    self.lead_phase = (self.lead_phase + f_lead / SAMPLE_RATE).fract();
                    // Brass-like 37.5% pulse wave
                    let p1 = if self.lead_phase < 0.375 { 1.0 } else { -1.0 };
                    mix += p1 * 0.14 * gate * attack;
                }
                if f_harm > 20.0 {
                    self.harm_phase = (self.harm_phase + f_harm / SAMPLE_RATE).fract();
                    let p2 = if self.harm_phase < 0.5 { 1.0 } else { -1.0 };
                    mix += p2 * 0.09 * gate * attack;
                }

                self.melody_sample_rem -= 1;
                if self.melody_sample_rem == 0 {
                    self.melody_idx += 1;
                    if let Some(&(_, _, ms)) = self.melody.get(self.melody_idx) {
                        let samples = ((ms as f32 * 0.001) * SAMPLE_RATE).max(1.0) as u32;
                        self.melody_sample_rem = samples;
                        self.melody_total_samples = samples;
                    }
                }
            }

            // 2. R2-D2 Astromech Frequency-Hopping Whistle
            if self.r2_idx < self.r2_len && self.r2_rem > 0 {
                let (rf, total) = self.r2_notes[self.r2_idx];
                let slide = 1.0 + 0.08 * ((self.r2_rem as f32 / total.max(1) as f32) * TAU).sin();
                self.r2_phase = (self.r2_phase + (rf * slide) / SAMPLE_RATE).fract();
                mix += (self.r2_phase * TAU).sin() * 0.17;
                self.r2_rem -= 1;
                if self.r2_rem == 0 {
                    self.r2_idx += 1;
                    if self.r2_idx < self.r2_len {
                        self.r2_rem = self.r2_notes[self.r2_idx].1;
                    }
                }
            }

            // 3. Swept laser / TIE / torpedo / alarm channels
            mix += Self::step_sweep(&mut self.laser_voice);
            mix += Self::step_sweep(&mut self.tie_voice);
            mix += Self::step_sweep(&mut self.torpedo_voice);
            mix += Self::step_sweep(&mut self.alarm_voice);

            // 4. 17-bit LFSR POKEY Explosion + Low-Frequency Sub-Rumble
            if self.noise_voice.active {
                let raw = self.next_noise();
                let t =
                    self.noise_voice.elapsed as f32 / self.noise_voice.duration.max(1) as f32;
                self.noise_voice.lp_state +=
                    self.noise_voice.cutoff * (raw - self.noise_voice.lp_state);
                self.noise_voice.rumble_phase = (self.noise_voice.rumble_phase
                    + (self.noise_voice.rumble_freq * (1.0 - 0.35 * t)) / SAMPLE_RATE)
                    .fract();
                let rumble = (self.noise_voice.rumble_phase * TAU).sin() * 0.45;
                let env = (1.0 - t).powf(1.25);
                mix += (self.noise_voice.lp_state * 0.85 + rumble) * self.noise_voice.amp * env;

                self.noise_voice.elapsed += 1;
                if self.noise_voice.elapsed >= self.noise_voice.duration {
                    self.noise_voice.active = false;
                }
            }

            *sample = mix.clamp(-0.92, 0.92);
        }

        out
    }
}

