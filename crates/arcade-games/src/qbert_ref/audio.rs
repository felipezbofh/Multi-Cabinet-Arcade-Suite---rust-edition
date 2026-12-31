#![allow(dead_code, unused_imports, clippy::all)]
//! 44,100 Hz Q*bert arcade audio & Votrax SC-01 style speech-formant synthesizer.
//! Generates 735 mono samples per 60 Hz frame.

use crate::qbert_ref::assets::SYNTH_WAVEFORMS;

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

fn midi_hz(midi: u8) -> f32 {
    if midi == 0 {
        0.0
    } else {
        440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
    }
}

/// Round start fanfare (`(midi_lead, midi_bass, frames)`).
const START_FANFARE: &[(u8, u8, u16)] = &[
    (72, 48, 5), // C5
    (76, 52, 5), // E5
    (79, 55, 5), // G5
    (84, 60, 10), // C6
    (0, 0, 2),
    (79, 55, 5), // G5
    (84, 60, 16), // C6
];

/// Level / Round Clear celebration fanfare (`(midi_lead, midi_bass, frames)`).
const LEVEL_CLEAR_FANFARE: &[(u8, u8, u16)] = &[
    (72, 48, 5),
    (76, 52, 5),
    (79, 55, 5),
    (84, 60, 8),
    (79, 55, 5),
    (84, 60, 8),
    (88, 64, 8),
    (91, 67, 20),
];

/// Extra life 1-UP fanfare.
const EXTRA_LIFE_TUNE: &[(u8, u16)] = &[
    (76, 5),
    (79, 5),
    (88, 5),
    (84, 5),
    (86, 5),
    (91, 14),
];

/// Votrax SC-01 style phoneme descriptor `(f1_hz, f2_hz, f3_hz, pitch_hz, noise_mix, frames)`.
#[derive(Clone, Copy, Debug)]
struct SpeechPhoneme {
    f1: f32,
    f2: f32,
    f3: f32,
    pitch: f32,
    noise_mix: f32,
    frames: u16,
}

/// Table of Votrax-inspired vowel & fricative phonemes combined pseudo-randomly for `@!#?@!`.
const VOTRAX_PHONEME_BANK: &[SpeechPhoneme] = &[
    SpeechPhoneme { f1: 680.0, f2: 1720.0, f3: 2450.0, pitch: 165.0, noise_mix: 0.08, frames: 5 }, // AE "@"
    SpeechPhoneme { f1: 450.0, f2: 920.0,  f3: 2250.0, pitch: 215.0, noise_mix: 0.05, frames: 5 }, // OW
    SpeechPhoneme { f1: 310.0, f2: 2280.0, f3: 2950.0, pitch: 248.0, noise_mix: 0.10, frames: 4 }, // EE "!"
    SpeechPhoneme { f1: 520.0, f2: 1850.0, f3: 2700.0, pitch: 140.0, noise_mix: 0.72, frames: 3 }, // SH "#"
    SpeechPhoneme { f1: 590.0, f2: 1220.0, f3: 2380.0, pitch: 188.0, noise_mix: 0.06, frames: 5 }, // UH
    SpeechPhoneme { f1: 380.0, f2: 1980.0, f3: 2800.0, pitch: 262.0, noise_mix: 0.45, frames: 4 }, // ZZ "?"
    SpeechPhoneme { f1: 740.0, f2: 1150.0, f3: 2420.0, pitch: 152.0, noise_mix: 0.07, frames: 6 }, // AW "@"
    SpeechPhoneme { f1: 480.0, f2: 1380.0, f3: 1720.0, pitch: 205.0, noise_mix: 0.12, frames: 5 }, // ER "!"
    SpeechPhoneme { f1: 340.0, f2: 860.0,  f3: 2200.0, pitch: 176.0, noise_mix: 0.05, frames: 5 }, // OO
    SpeechPhoneme { f1: 620.0, f2: 2050.0, f3: 2880.0, pitch: 235.0, noise_mix: 0.65, frames: 3 }, // CH/K
];

#[derive(Clone, Copy, Debug, Default)]
struct ToneVoice {
    phase: f32,
    freq: f32,
    freq_step: f32,
    vibrato_depth: f32,
    vibrato_rate: f32,
    vibrato_phase: f32,
    wave: usize,
    vol: f32,
    decay: f32,
    timer: u16,
}

impl ToneVoice {
    fn sample(&mut self, inv_sr: f32) -> f32 {
        if self.timer == 0 || self.vol <= 0.0005 || self.freq <= 1.0 {
            return 0.0;
        }
        let vib = if self.vibrato_depth > 0.0 {
            self.vibrato_phase = (self.vibrato_phase + self.vibrato_rate * inv_sr).fract();
            (self.vibrato_phase * std::f32::consts::TAU).sin() * self.vibrato_depth
        } else {
            0.0
        };
        let inst_freq = (self.freq + vib).max(20.0);
        self.phase = (self.phase + inst_freq * inv_sr).fract();
        let idx = ((self.phase * 32.0) as usize) & 31;
        let raw = SYNTH_WAVEFORMS[self.wave & 7][idx] as f32 / 127.0;
        raw * self.vol
    }

    fn tick_frame(&mut self) {
        if self.timer > 0 {
            self.timer -= 1;
            self.freq = (self.freq + self.freq_step).clamp(24.0, 4_800.0);
            self.vol *= self.decay;
            if self.timer == 0 {
                self.vol = 0.0;
            }
        }
    }
}

pub struct QbertAudio {
    pub muted: bool,
    // Sequencers
    start_active: bool,
    start_idx: usize,
    start_timer: u16,

    clear_active: bool,
    clear_idx: usize,
    clear_timer: u16,

    extra_active: bool,
    extra_idx: usize,
    extra_timer: u16,

    // Multi-note SFX queues
    chime_queue: [(f32, u16, usize, f32); 4],
    chime_len: usize,
    chime_timer: u16,

    // Coily spring boing envelope
    boing_timer: u16,
    boing_phase: f32,

    // Disc elevator state
    disc_active: bool,
    disc_freq: f32,
    disc_phase: f32,
    disc_lfo: f32,

    // Votrax speech swear sequencer (`@!#?@!`)
    speech_queue: [SpeechPhoneme; 8],
    speech_len: usize,
    speech_idx: usize,
    speech_timer: u16,
    glottal_phase: f32,
    f1_phase: f32,
    f2_phase: f32,
    f3_phase: f32,
    cur_f1: f32,
    cur_f2: f32,
    cur_f3: f32,
    cur_pitch: f32,

    // Voices
    music_lead: ToneVoice,
    music_bass: ToneVoice,
    sfx_hop: ToneVoice,
    sfx_chime: ToneVoice,
    sfx_whistle: ToneVoice,

    // Crash / fricative LFSR noise
    noise_lfsr: u32,
    noise_timer: u16,
    noise_vol: f32,
    noise_hold: f32,
    noise_div: u8,
    noise_tick: u8,
    pending_crash_delay: u16,
}

impl QbertAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            start_active: false,
            start_idx: 0,
            start_timer: 0,
            clear_active: false,
            clear_idx: 0,
            clear_timer: 0,
            extra_active: false,
            extra_idx: 0,
            extra_timer: 0,
            chime_queue: [(0.0, 0, 0, 0.0); 4],
            chime_len: 0,
            chime_timer: 0,
            boing_timer: 0,
            boing_phase: 0.0,
            disc_active: false,
            disc_freq: 260.0,
            disc_phase: 0.0,
            disc_lfo: 0.0,
            speech_queue: [VOTRAX_PHONEME_BANK[0]; 8],
            speech_len: 0,
            speech_idx: 0,
            speech_timer: 0,
            glottal_phase: 0.0,
            f1_phase: 0.0,
            f2_phase: 0.0,
            f3_phase: 0.0,
            cur_f1: 600.0,
            cur_f2: 1500.0,
            cur_f3: 2400.0,
            cur_pitch: 170.0,
            music_lead: ToneVoice::default(),
            music_bass: ToneVoice::default(),
            sfx_hop: ToneVoice::default(),
            sfx_chime: ToneVoice::default(),
            sfx_whistle: ToneVoice::default(),
            noise_lfsr: 0xACE1_1982,
            noise_timer: 0,
            noise_vol: 0.0,
            noise_hold: 0.0,
            noise_div: 4,
            noise_tick: 0,
            pending_crash_delay: 0,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn play_coin(&mut self) {
        self.queue_chimes(&[
            (987.77, 4, 4, 0.24),  // B5
            (1318.51, 9, 4, 0.24), // E6
        ]);
    }

    pub fn play_round_start(&mut self) {
        self.start_active = true;
        self.start_idx = 0;
        self.start_timer = 0;
    }

    pub fn play_level_clear(&mut self) {
        self.disc_active = false;
        self.clear_active = true;
        self.clear_idx = 0;
        self.clear_timer = 0;
    }

    pub fn play_extra_life(&mut self) {
        self.extra_active = true;
        self.extra_idx = 0;
        self.extra_timer = 0;
    }

    /// Q*bert's bouncy hollow thud hop.
    pub fn play_qbert_hop(&mut self) {
        self.sfx_hop = ToneVoice {
            phase: 0.0,
            freq: 210.0,
            freq_step: -16.0,
            vibrato_depth: 0.0,
            vibrato_rate: 0.0,
            vibrato_phase: 0.0,
            wave: 1,
            vol: 0.26,
            decay: 0.88,
            timer: 8,
        };
    }

    /// Lighter bounce for Red/Green balls and Coily egg.
    pub fn play_ball_hop(&mut self) {
        if self.sfx_hop.timer == 0 {
            self.sfx_hop = ToneVoice {
                phase: 0.0,
                freq: 330.0,
                freq_step: -24.0,
                vibrato_depth: 0.0,
                vibrato_rate: 0.0,
                vibrato_phase: 0.0,
                wave: 0,
                vol: 0.14,
                decay: 0.84,
                timer: 5,
            };
        }
    }

    /// Ugg / Wrongway low sideways grumble-hop.
    pub fn play_ugg_hop(&mut self) {
        if self.sfx_hop.timer == 0 {
            self.sfx_hop = ToneVoice {
                phase: 0.0,
                freq: 145.0,
                freq_step: -7.0,
                vibrato_depth: 12.0,
                vibrato_rate: 38.0,
                vibrato_phase: 0.0,
                wave: 3,
                vol: 0.16,
                decay: 0.88,
                timer: 6,
            };
        }
    }

    /// Coily spring-snake metallic boing!
    pub fn play_coily_boing(&mut self) {
        self.boing_timer = 15;
        self.boing_phase = 0.0;
    }

    /// Cube color-change bell (or downward blip if reverted).
    pub fn play_color_change(&mut self, step: u8, reverted: bool) {
        if reverted {
            self.queue_chimes(&[
                (523.25, 3, 1, 0.20), // C5
                (392.00, 5, 1, 0.18), // G4
            ]);
        } else if step >= 2 {
            self.queue_chimes(&[
                (659.25, 3, 4, 0.22), // E5
                (987.77, 6, 4, 0.22), // B5
            ]);
        } else {
            self.queue_chimes(&[
                (587.33, 3, 4, 0.20), // D5
                (880.00, 5, 4, 0.20), // A5
            ]);
        }
    }

    /// Slick/Sam caught (+300 pts) reward arpeggio.
    pub fn play_slick_sam_catch(&mut self) {
        self.queue_chimes(&[
            (523.25, 3, 4, 0.24),
            (659.25, 3, 4, 0.24),
            (783.99, 3, 4, 0.24),
            (1046.50, 8, 4, 0.25),
        ]);
    }

    /// Green ball freeze (+100 pts) crystalline shimmer.
    pub fn play_green_freeze(&mut self) {
        self.queue_chimes(&[
            (880.0, 4, 4, 0.23),
            (1174.66, 4, 4, 0.23),
            (1318.51, 4, 4, 0.23),
            (1760.0, 10, 4, 0.24),
        ]);
    }

    /// Start or stop the Flying Disc elevator ascending whir.
    pub fn set_disc_ride(&mut self, active: bool) {
        if active && !self.disc_active {
            self.disc_active = true;
            self.disc_freq = 250.0;
            self.disc_phase = 0.0;
            self.disc_lfo = 0.0;
        } else if !active {
            self.disc_active = false;
        }
    }

    /// Q*bert Votrax SC-01 gibberish swear (`@!#?@!`).
    pub fn play_swear(&mut self, seed: u32) {
        self.disc_active = false;
        let mut s = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) | 1;
        for i in 0..7 {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let mut ph = VOTRAX_PHONEME_BANK[((s >> 16) as usize) % VOTRAX_PHONEME_BANK.len()];
            // Add lively vocal pitch jitter so every swear utterance sounds uniquely expressive
            let jitter = (((s >> 8) & 0x3F) as f32) - 32.0;
            ph.pitch = (ph.pitch + jitter).clamp(120.0, 290.0);
            self.speech_queue[i] = ph;
        }
        self.speech_len = 7;
        self.speech_idx = 0;
        self.speech_timer = self.speech_queue[0].frames;
        self.cur_f1 = self.speech_queue[0].f1;
        self.cur_f2 = self.speech_queue[0].f2;
        self.cur_f3 = self.speech_queue[0].f3;
        self.cur_pitch = self.speech_queue[0].pitch;
    }

    /// Q*bert falls off the pyramid: descending whistle + delayed crash thud!
    pub fn play_fall_off(&mut self) {
        self.disc_active = false;
        self.sfx_whistle = ToneVoice {
            phase: 0.0,
            freq: 780.0,
            freq_step: -17.5,
            vibrato_depth: 8.0,
            vibrato_rate: 16.0,
            vibrato_phase: 0.0,
            wave: 0,
            vol: 0.24,
            decay: 0.992,
            timer: 36,
        };
        self.pending_crash_delay = 34;
    }

    /// Coily lured off the pyramid (+500 pts): comic high fall whistle + reward chime!
    pub fn play_coily_fall(&mut self) {
        self.sfx_whistle = ToneVoice {
            phase: 0.0,
            freq: 960.0,
            freq_step: -21.0,
            vibrato_depth: 18.0,
            vibrato_rate: 24.0,
            vibrato_phase: 0.0,
            wave: 6,
            vol: 0.25,
            decay: 0.992,
            timer: 38,
        };
        self.queue_chimes(&[
            (783.99, 4, 3, 0.22),
            (987.77, 4, 3, 0.22),
            (1174.66, 4, 3, 0.22),
            (1567.98, 10, 3, 0.24),
        ]);
    }

    fn queue_chimes(&mut self, notes: &[(f32, u16, usize, f32)]) {
        self.chime_len = notes.len().min(4);
        for (i, &n) in notes.iter().take(4).enumerate() {
            self.chime_queue[i] = n;
        }
        self.chime_timer = 0;
    }

    fn advance_sequencers(&mut self) {
        // Delayed fall crash thud
        if self.pending_crash_delay > 0 {
            self.pending_crash_delay -= 1;
            if self.pending_crash_delay == 0 {
                self.noise_timer = 16;
                self.noise_vol = 0.34;
                self.noise_div = 5;
            }
        }

        // Round Start fanfare
        if self.start_active {
            if self.start_timer == 0 {
                if self.start_idx >= START_FANFARE.len() {
                    self.start_active = false;
                } else {
                    let (lead, bass, dur) = START_FANFARE[self.start_idx];
                    self.start_idx += 1;
                    self.start_timer = dur;
                    self.music_lead = ToneVoice {
                        phase: self.music_lead.phase,
                        freq: midi_hz(lead),
                        freq_step: 0.0,
                        vibrato_depth: 0.0,
                        vibrato_rate: 0.0,
                        vibrato_phase: 0.0,
                        wave: 3,
                        vol: if lead > 0 { 0.20 } else { 0.0 },
                        decay: 0.96,
                        timer: dur,
                    };
                    self.music_bass = ToneVoice {
                        phase: self.music_bass.phase,
                        freq: midi_hz(bass),
                        freq_step: 0.0,
                        vibrato_depth: 0.0,
                        vibrato_rate: 0.0,
                        vibrato_phase: 0.0,
                        wave: 7,
                        vol: if bass > 0 { 0.15 } else { 0.0 },
                        decay: 0.97,
                        timer: dur,
                    };
                }
            }
            if self.start_timer > 0 {
                self.start_timer -= 1;
            }
        }

        // Level Clear fanfare
        if self.clear_active {
            if self.clear_timer == 0 {
                if self.clear_idx >= LEVEL_CLEAR_FANFARE.len() {
                    self.clear_active = false;
                } else {
                    let (lead, bass, dur) = LEVEL_CLEAR_FANFARE[self.clear_idx];
                    self.clear_idx += 1;
                    self.clear_timer = dur;
                    self.music_lead = ToneVoice {
                        phase: self.music_lead.phase,
                        freq: midi_hz(lead),
                        freq_step: 0.0,
                        vibrato_depth: 4.0,
                        vibrato_rate: 12.0,
                        vibrato_phase: 0.0,
                        wave: 3,
                        vol: if lead > 0 { 0.22 } else { 0.0 },
                        decay: 0.97,
                        timer: dur,
                    };
                    self.music_bass = ToneVoice {
                        phase: self.music_bass.phase,
                        freq: midi_hz(bass),
                        freq_step: 0.0,
                        vibrato_depth: 0.0,
                        vibrato_rate: 0.0,
                        vibrato_phase: 0.0,
                        wave: 7,
                        vol: if bass > 0 { 0.16 } else { 0.0 },
                        decay: 0.98,
                        timer: dur,
                    };
                }
            }
            if self.clear_timer > 0 {
                self.clear_timer -= 1;
            }
        }

        // Extra life jingle
        if self.extra_active {
            if self.extra_timer == 0 {
                if self.extra_idx >= EXTRA_LIFE_TUNE.len() {
                    self.extra_active = false;
                } else {
                    let (note, dur) = EXTRA_LIFE_TUNE[self.extra_idx];
                    self.extra_idx += 1;
                    self.extra_timer = dur;
                    self.sfx_chime = ToneVoice {
                        phase: self.sfx_chime.phase,
                        freq: midi_hz(note),
                        freq_step: 0.0,
                        vibrato_depth: 0.0,
                        vibrato_rate: 0.0,
                        vibrato_phase: 0.0,
                        wave: 4,
                        vol: 0.24,
                        decay: 0.96,
                        timer: dur,
                    };
                }
            }
            if self.extra_timer > 0 {
                self.extra_timer -= 1;
            }
        } else if self.chime_len > 0 {
            if self.chime_timer == 0 {
                let (freq, dur, wave, vol) = self.chime_queue[0];
                for i in 0..(self.chime_len - 1) {
                    self.chime_queue[i] = self.chime_queue[i + 1];
                }
                self.chime_len -= 1;
                self.chime_timer = dur;
                self.sfx_chime = ToneVoice {
                    phase: 0.0,
                    freq,
                    freq_step: 0.0,
                    vibrato_depth: 0.0,
                    vibrato_rate: 0.0,
                    vibrato_phase: 0.0,
                    wave,
                    vol,
                    decay: 0.94,
                    timer: dur,
                };
            }
            if self.chime_timer > 0 {
                self.chime_timer -= 1;
            }
        }

        // Speech phoneme advance
        if self.speech_idx < self.speech_len {
            if self.speech_timer == 0 {
                self.speech_idx += 1;
                if self.speech_idx < self.speech_len {
                    self.speech_timer = self.speech_queue[self.speech_idx].frames;
                }
            } else {
                self.speech_timer -= 1;
            }
        }

        // Disc elevator climb
        if self.disc_active {
            self.disc_freq = (self.disc_freq + 6.5).min(980.0);
        }

        if self.boing_timer > 0 {
            self.boing_timer -= 1;
        }

        if self.noise_timer > 0 {
            self.noise_timer -= 1;
            self.noise_vol *= 0.89;
        }

        self.music_lead.tick_frame();
        self.music_bass.tick_frame();
        self.sfx_hop.tick_frame();
        self.sfx_chime.tick_frame();
        self.sfx_whistle.tick_frame();
    }

    #[inline]
    fn next_lfsr_noise(&mut self) -> f32 {
        let bit = ((self.noise_lfsr >> 0) ^ (self.noise_lfsr >> 1) ^ (self.noise_lfsr >> 21) ^ (self.noise_lfsr >> 31)) & 1;
        self.noise_lfsr = (self.noise_lfsr >> 1) | (bit << 31);
        if (self.noise_lfsr & 1) != 0 {
            1.0
        } else {
            -1.0
        }
    }

    /// Synthesizes one 60 Hz frame (`735` samples at `44,100` Hz).
    pub fn step_frame(&mut self) -> [f32; SAMPLES_PER_FRAME] {
        let mut out = [0.0f32; SAMPLES_PER_FRAME];
        let inv_sr = 1.0 / (SAMPLE_RATE as f32);

        let speech_active = self.speech_idx < self.speech_len;
        let target_ph = if speech_active {
            self.speech_queue[self.speech_idx]
        } else {
            VOTRAX_PHONEME_BANK[0]
        };

        let boing_t = self.boing_timer;
        let disc_on = self.disc_active;
        let disc_base_f = self.disc_freq;
        let crash_on = self.noise_timer > 0;
        let crash_vol = self.noise_vol;

        for s in &mut out {
            let mut mix = 0.0f32;

            mix += self.music_lead.sample(inv_sr);
            mix += self.music_bass.sample(inv_sr);
            mix += self.sfx_hop.sample(inv_sr);
            mix += self.sfx_chime.sample(inv_sr);
            mix += self.sfx_whistle.sample(inv_sr);

            // Coily spring boing voice
            if boing_t > 0 {
                let progress = 1.0 - (boing_t as f32 / 15.0);
                let spring_mod = (progress * 20.0).sin() * 95.0 * (1.0 - progress * 0.5);
                let freq = 185.0 + progress * 170.0 + spring_mod;
                self.boing_phase = (self.boing_phase + freq.max(40.0) * inv_sr).fract();
                let idx = ((self.boing_phase * 32.0) as usize) & 31;
                let wave = SYNTH_WAVEFORMS[5][idx] as f32 / 127.0;
                mix += wave * 0.24 * (1.0 - progress * 0.45);
            }

            // Flying disc warbling whir
            if disc_on {
                self.disc_lfo = (self.disc_lfo + 19.0 * inv_sr).fract();
                let warble = (self.disc_lfo * std::f32::consts::TAU).sin() * 65.0;
                let f = (disc_base_f + warble).max(80.0);
                self.disc_phase = (self.disc_phase + f * inv_sr).fract();
                let idx = ((self.disc_phase * 32.0) as usize) & 31;
                mix += (SYNTH_WAVEFORMS[6][idx] as f32 / 127.0) * 0.20;
            }

            // Votrax SC-01 3-formant speech synthesizer (`@!#?@!`)
            if speech_active {
                // Smoothly interpolate formant targets like analog switched-capacitor filters
                self.cur_f1 += (target_ph.f1 - self.cur_f1) * 0.008;
                self.cur_f2 += (target_ph.f2 - self.cur_f2) * 0.008;
                self.cur_f3 += (target_ph.f3 - self.cur_f3) * 0.008;
                self.cur_pitch += (target_ph.pitch - self.cur_pitch) * 0.010;

                let prev_g = self.glottal_phase;
                self.glottal_phase = (self.glottal_phase + self.cur_pitch * inv_sr).fract();
                // Phase-reset formant carriers at each glottal pulse for authentic vocal resonance
                if self.glottal_phase < prev_g {
                    self.f1_phase = 0.0;
                    self.f2_phase = 0.0;
                    self.f3_phase = 0.0;
                }
                self.f1_phase = (self.f1_phase + self.cur_f1 * inv_sr).fract();
                self.f2_phase = (self.f2_phase + self.cur_f2 * inv_sr).fract();
                self.f3_phase = (self.f3_phase + self.cur_f3 * inv_sr).fract();

                let env = 1.0 - self.glottal_phase * 0.65;
                let g_idx = ((self.glottal_phase * 32.0) as usize) & 31;
                let glottal = SYNTH_WAVEFORMS[2][g_idx] as f32 / 127.0;
                let f1 = (self.f1_phase * std::f32::consts::TAU).sin() * 0.52;
                let f2 = (self.f2_phase * std::f32::consts::TAU).sin() * 0.34;
                let f3 = (self.f3_phase * std::f32::consts::TAU).sin() * 0.16;
                let voiced = (glottal * 0.30 + (f1 + f2 + f3) * env) * (1.0 - target_ph.noise_mix * 0.65);
                let fric = self.next_lfsr_noise() * target_ph.noise_mix * 0.42;
                mix += (voiced + fric) * 0.34;
            }

            // Crash thud LFSR noise
            if crash_on {
                self.noise_tick = self.noise_tick.wrapping_add(1);
                if self.noise_tick >= self.noise_div {
                    self.noise_tick = 0;
                    self.noise_hold = self.next_lfsr_noise();
                }
                mix += self.noise_hold * crash_vol;
            }

            *s = if self.muted {
                0.0
            } else {
                mix.clamp(-0.85, 0.85)
            };
        }

        self.advance_sequencers();
        out
    }
}

impl Default for QbertAudio {
    fn default() -> Self {
        Self::new()
    }
}
