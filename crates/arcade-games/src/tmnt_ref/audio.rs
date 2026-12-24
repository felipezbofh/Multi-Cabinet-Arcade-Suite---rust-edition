#![allow(dead_code, unused_imports, clippy::all)]
//! 44,100 Hz (735 samples/frame @ 60 Hz) arcade FM + percussion + voice-bark synthesizer.
//! Features driving upbeat TMNT-style stage action music, boss battle theme, weapon whooshes,
//! punch/kick thwacks, shell-shock hits, explosions, pizza fanfare, `"COWABUNGA"` chord sting,
//! and coin/start SFX.

use std::f32::consts::TAU;

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicTrack {
    None,
    CharacterSelect,
    StageAction,
    BossBattle,
}

fn midi_hz(midi: u8) -> f32 {
    if midi == 0 {
        0.0
    } else {
        440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
    }
}

/// Driving arcade beat-'em-up stage theme: `(lead_midi, bass_midi, drum_mask, frames)`
/// `drum_mask`: bit 0 = kick, bit 1 = snare, bit 2 = closed hat
const STAGE_ACTION_SEQ: &[(u8, u8, u8, u16)] = &[
    // Bar 1: Heroic E-minor / G power riff ("Heroes in a half-shell" energy, original composition)
    (64, 40, 0b101, 7),
    (64, 40, 0b100, 7),
    (67, 40, 0b110, 7),
    (69, 43, 0b100, 7),
    (71, 40, 0b101, 7),
    (0, 40, 0b100, 7),
    (74, 45, 0b110, 7),
    (71, 47, 0b100, 7),
    // Bar 2
    (72, 48, 0b101, 7),
    (71, 48, 0b100, 7),
    (69, 45, 0b110, 7),
    (67, 43, 0b100, 7),
    (69, 45, 0b101, 14),
    (67, 43, 0b110, 7),
    (64, 40, 0b100, 7),
    // Bar 3
    (64, 40, 0b101, 7),
    (67, 40, 0b100, 7),
    (71, 40, 0b110, 7),
    (74, 43, 0b100, 7),
    (76, 40, 0b101, 14),
    (74, 45, 0b110, 7),
    (71, 47, 0b100, 7),
    // Bar 4: Turnaround punch!
    (79, 48, 0b101, 7),
    (76, 48, 0b100, 7),
    (74, 47, 0b110, 7),
    (71, 45, 0b100, 7),
    (74, 50, 0b111, 7),
    (74, 50, 0b111, 7),
    (76, 52, 0b111, 14),
];

/// High-tension arcade Boss Battle theme!
const BOSS_BATTLE_SEQ: &[(u8, u8, u8, u16)] = &[
    (64, 40, 0b101, 6),
    (65, 40, 0b100, 6),
    (64, 41, 0b110, 6),
    (67, 40, 0b100, 6),
    (70, 46, 0b101, 6),
    (69, 45, 0b100, 6),
    (67, 43, 0b110, 6),
    (65, 41, 0b110, 6),
    (64, 40, 0b101, 6),
    (71, 40, 0b100, 6),
    (70, 46, 0b110, 6),
    (67, 43, 0b100, 6),
    (73, 49, 0b111, 6),
    (72, 48, 0b111, 6),
    (70, 46, 0b111, 12),
];

/// Character Select groove
const SELECT_SEQ: &[(u8, u8, u8, u16)] = &[
    (67, 43, 0b101, 8),
    (71, 43, 0b100, 8),
    (74, 47, 0b110, 8),
    (71, 45, 0b100, 8),
    (69, 45, 0b101, 8),
    (72, 48, 0b100, 8),
    (74, 50, 0b110, 16),
];

/// Pizza pickup celebratory triad arpeggio
const PIZZA_JINGLE: &[(u8, u16)] = &[
    (72, 4),
    (76, 4),
    (79, 4),
    (84, 9),
    (79, 4),
    (84, 12),
];

/// `"COWABUNGA!"` 4-syllable formant bark + chord sting: `(formant_hz, chord_root_midi, frames)`
const COWABUNGA_SEQ: &[(f32, u8, u16)] = &[
    (520.0, 64, 5), // "COW-"
    (720.0, 67, 4), // "-A-"
    (460.0, 71, 6), // "-BUN-"
    (640.0, 76, 11), // "-GA!"
];

#[derive(Clone, Copy, Debug, Default)]
struct FmVoice {
    carrier_phase: f32,
    mod_phase: f32,
    freq: f32,
    freq_slide: f32,
    mod_ratio: f32,
    mod_index: f32,
    vol: f32,
    decay: f32,
    timer: u16,
}

impl FmVoice {
    fn trigger(
        &mut self,
        freq: f32,
        freq_slide: f32,
        mod_ratio: f32,
        mod_index: f32,
        vol: f32,
        decay: f32,
        frames: u16,
    ) {
        self.freq = freq;
        self.freq_slide = freq_slide;
        self.mod_ratio = mod_ratio;
        self.mod_index = mod_index;
        self.vol = vol;
        self.decay = decay;
        self.timer = frames;
    }

    #[inline]
    fn next_sample(&mut self, dt: f32) -> f32 {
        if self.timer == 0 || self.freq <= 1.0 || self.vol <= 0.0005 {
            return 0.0;
        }
        self.mod_phase = (self.mod_phase + self.freq * self.mod_ratio * dt).fract();
        let mod_sig = (self.mod_phase * TAU).sin() * self.mod_index;
        self.carrier_phase = (self.carrier_phase + self.freq * dt).fract();
        let out = (self.carrier_phase * TAU + mod_sig).sin() * self.vol;
        self.freq = (self.freq + self.freq_slide).max(15.0);
        self.vol *= self.decay;
        out
    }

    fn end_frame(&mut self) {
        if self.timer > 0 {
            self.timer -= 1;
            if self.timer == 0 {
                self.vol = 0.0;
            }
        }
    }
}

pub struct TmntAudio {
    pub muted: bool,
    pub track: MusicTrack,
    seq_idx: usize,
    seq_timer: u16,

    // Music FM channels
    lead_voice: FmVoice,
    bass_voice: FmVoice,

    // SFX FM & chord channels
    sfx_voice_a: FmVoice,
    sfx_voice_b: FmVoice,
    bark_voice: FmVoice,
    bark_formant_phase: f32,
    bark_formant_hz: f32,

    // Jingle sequencers
    pizza_idx: usize,
    pizza_timer: u16,
    pizza_active: bool,

    cowa_idx: usize,
    cowa_timer: u16,
    cowa_active: bool,

    coin_timer: u16,

    // Percussion & Noise generator (kick, snare/whoosh/explosion)
    kick_phase: f32,
    kick_freq: f32,
    kick_vol: f32,

    noise_lfsr: u32,
    noise_vol: f32,
    noise_decay: f32,
    noise_hold: f32,
    noise_div: u8,
    noise_cnt: u8,
}

impl Default for TmntAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl TmntAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            track: MusicTrack::None,
            seq_idx: 0,
            seq_timer: 0,
            lead_voice: FmVoice::default(),
            bass_voice: FmVoice::default(),
            sfx_voice_a: FmVoice::default(),
            sfx_voice_b: FmVoice::default(),
            bark_voice: FmVoice::default(),
            bark_formant_phase: 0.0,
            bark_formant_hz: 520.0,
            pizza_idx: 0,
            pizza_timer: 0,
            pizza_active: false,
            cowa_idx: 0,
            cowa_timer: 0,
            cowa_active: false,
            coin_timer: 0,
            kick_phase: 0.0,
            kick_freq: 0.0,
            kick_vol: 0.0,
            noise_lfsr: 0xACE1_1989,
            noise_vol: 0.0,
            noise_decay: 0.998,
            noise_hold: 0.0,
            noise_div: 2,
            noise_cnt: 0,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn set_music(&mut self, track: MusicTrack) {
        if self.track != track {
            self.track = track;
            self.seq_idx = 0;
            self.seq_timer = 0;
            if track == MusicTrack::None {
                self.lead_voice.timer = 0;
                self.bass_voice.timer = 0;
            }
        }
    }

    pub fn play_coin(&mut self) {
        self.coin_timer = 14;
        self.sfx_voice_a
            .trigger(987.77, 0.0, 2.0, 0.9, 0.28, 0.9995, 6);
    }

    pub fn play_start(&mut self) {
        self.sfx_voice_a
            .trigger(523.25, 0.18, 2.0, 1.4, 0.26, 0.9993, 12);
        self.sfx_voice_b
            .trigger(659.25, 0.22, 1.0, 1.1, 0.20, 0.9993, 14);
    }

    pub fn play_cowabunga(&mut self) {
        self.cowa_active = true;
        self.cowa_idx = 0;
        self.cowa_timer = 0;
    }

    pub fn play_weapon_whoosh(&mut self) {
        self.sfx_voice_a
            .trigger(440.0, -0.35, 3.5, 2.4, 0.18, 0.9978, 7);
        self.trigger_noise(0.20, 0.9972, 3);
    }

    pub fn play_hit_thwack(&mut self) {
        self.kick_freq = 195.0;
        self.kick_vol = 0.36;
        self.sfx_voice_a
            .trigger(290.0, -0.55, 1.5, 3.2, 0.28, 0.9965, 6);
        self.trigger_noise(0.32, 0.9955, 2);
    }

    pub fn play_special_slash(&mut self) {
        self.sfx_voice_a
            .trigger(880.0, -0.25, 2.5, 3.5, 0.30, 0.9988, 16);
        self.sfx_voice_b
            .trigger(1318.5, -0.32, 1.5, 2.2, 0.22, 0.9988, 16);
        self.trigger_noise(0.28, 0.9982, 2);
    }

    pub fn play_shell_shock(&mut self) {
        self.sfx_voice_a
            .trigger(380.0, -0.28, 4.2, 4.0, 0.30, 0.9986, 15);
        self.trigger_noise(0.24, 0.9975, 5);
    }

    pub fn play_explosion(&mut self) {
        self.kick_freq = 130.0;
        self.kick_vol = 0.42;
        self.sfx_voice_b
            .trigger(110.0, -0.06, 2.3, 4.5, 0.30, 0.9991, 24);
        self.trigger_noise(0.38, 0.9990, 8);
    }

    pub fn play_pizza_pickup(&mut self) {
        self.pizza_active = true;
        self.pizza_idx = 0;
        self.pizza_timer = 0;
    }

    pub fn play_stage_clear(&mut self) {
        self.play_cowabunga();
        self.play_pizza_pickup();
    }

    fn trigger_noise(&mut self, vol: f32, decay: f32, div: u8) {
        if vol >= self.noise_vol {
            self.noise_vol = vol;
            self.noise_decay = decay;
            self.noise_div = div.max(1);
        }
    }

    fn advance_sequencers(&mut self) {
        // Coin two-step chime
        if self.coin_timer > 0 {
            self.coin_timer -= 1;
            if self.coin_timer == 8 {
                self.sfx_voice_a
                    .trigger(1318.51, 0.0, 2.0, 0.8, 0.28, 0.9995, 9);
            }
        }

        // Pizza pickup jingle
        if self.pizza_active {
            if self.pizza_timer == 0 {
                if let Some(&(midi, dur)) = PIZZA_JINGLE.get(self.pizza_idx) {
                    self.sfx_voice_b
                        .trigger(midi_hz(midi), 0.0, 2.0, 1.3, 0.25, 0.9993, dur);
                    self.pizza_timer = dur;
                    self.pizza_idx += 1;
                } else {
                    self.pizza_active = false;
                }
            }
            self.pizza_timer = self.pizza_timer.saturating_sub(1);
        }

        // "COWABUNGA!" voice-bark + chord sting
        if self.cowa_active {
            if self.cowa_timer == 0 {
                if let Some(&(formant, midi, dur)) = COWABUNGA_SEQ.get(self.cowa_idx) {
                    self.bark_formant_hz = formant;
                    self.bark_voice
                        .trigger(midi_hz(midi) * 0.5, 0.04, 3.0, 2.8, 0.28, 0.9992, dur);
                    self.sfx_voice_a
                        .trigger(midi_hz(midi), 0.0, 1.5, 1.6, 0.22, 0.9994, dur);
                    self.cowa_timer = dur;
                    self.cowa_idx += 1;
                } else {
                    self.cowa_active = false;
                }
            }
            self.cowa_timer = self.cowa_timer.saturating_sub(1);
        }

        // Background music sequencer
        let seq: &[(u8, u8, u8, u16)] = match self.track {
            MusicTrack::None => return,
            MusicTrack::CharacterSelect => SELECT_SEQ,
            MusicTrack::StageAction => STAGE_ACTION_SEQ,
            MusicTrack::BossBattle => BOSS_BATTLE_SEQ,
        };

        if self.seq_timer == 0 {
            if self.seq_idx >= seq.len() {
                self.seq_idx = 0;
            }
            let (lead_m, bass_m, drums, dur) = seq[self.seq_idx];
            self.seq_idx = (self.seq_idx + 1) % seq.len();
            self.seq_timer = dur;

            if lead_m > 0 {
                let mod_idx = if self.track == MusicTrack::BossBattle {
                    2.3
                } else {
                    1.6
                };
                self.lead_voice
                    .trigger(midi_hz(lead_m), 0.0, 2.0, mod_idx, 0.16, 0.9994, dur);
            }
            if bass_m > 0 {
                self.bass_voice
                    .trigger(midi_hz(bass_m), 0.0, 1.0, 2.2, 0.19, 0.9992, dur);
            }
            if (drums & 0b001) != 0 {
                self.kick_freq = 150.0;
                self.kick_vol = self.kick_vol.max(0.24);
            }
            if (drums & 0b010) != 0 {
                self.trigger_noise(0.16, 0.9965, 3);
            } else if (drums & 0b100) != 0 {
                self.trigger_noise(0.06, 0.9920, 1);
            }
        }
        self.seq_timer = self.seq_timer.saturating_sub(1);
    }

    pub fn render_frame(&mut self, out: &mut [f32; SAMPLES_PER_FRAME]) {
        self.advance_sequencers();

        if self.muted {
            out.fill(0.0);
            self.lead_voice.end_frame();
            self.bass_voice.end_frame();
            self.sfx_voice_a.end_frame();
            self.sfx_voice_b.end_frame();
            self.bark_voice.end_frame();
            return;
        }

        let dt = 1.0 / SAMPLE_RATE as f32;
        for sample in out.iter_mut() {
            let mut mix = 0.0f32;
            mix += self.lead_voice.next_sample(dt);
            mix += self.bass_voice.next_sample(dt);
            mix += self.sfx_voice_a.next_sample(dt);
            mix += self.sfx_voice_b.next_sample(dt);

            if self.bark_voice.timer > 0 {
                self.bark_formant_phase =
                    (self.bark_formant_phase + self.bark_formant_hz * dt).fract();
                let formant = 0.55 + 0.45 * (self.bark_formant_phase * TAU).sin();
                mix += self.bark_voice.next_sample(dt) * formant;
            }

            if self.kick_vol > 0.001 {
                self.kick_phase = (self.kick_phase + self.kick_freq * dt).fract();
                mix += (self.kick_phase * TAU).sin() * self.kick_vol;
                self.kick_freq = (self.kick_freq * 0.9965).max(42.0);
                self.kick_vol *= 0.9968;
            }

            if self.noise_vol > 0.001 {
                self.noise_cnt = self.noise_cnt.wrapping_add(1);
                if self.noise_cnt >= self.noise_div {
                    self.noise_cnt = 0;
                    let bit = ((self.noise_lfsr >> 0) ^ (self.noise_lfsr >> 2)
                        ^ (self.noise_lfsr >> 3)
                        ^ (self.noise_lfsr >> 5))
                        & 1;
                    self.noise_lfsr = (self.noise_lfsr >> 1) | (bit << 15);
                    self.noise_hold = if (self.noise_lfsr & 1) != 0 {
                        1.0
                    } else {
                        -1.0
                    };
                }
                mix += self.noise_hold * self.noise_vol;
                self.noise_vol *= self.noise_decay;
            }

            // Soft arcade master limiter
            *sample = mix.clamp(-0.92, 0.92);
        }

        self.lead_voice.end_frame();
        self.bass_voice.end_frame();
        self.sfx_voice_a.end_frame();
        self.sfx_voice_b.end_frame();
        self.bark_voice.end_frame();
    }

    pub fn step_frame(&mut self) -> [f32; SAMPLES_PER_FRAME] {
        let mut buf = [0.0f32; SAMPLES_PER_FRAME];
        self.render_frame(&mut buf);
        buf
    }
}
