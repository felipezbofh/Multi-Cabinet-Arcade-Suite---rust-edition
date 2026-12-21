#![allow(dead_code, unused_imports, clippy::all)]
use crate::digdug_ref::assets::WSG_WAVEFORMS;

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

/// MIDI-like note frequency helper (`hz = 440 * 2^((midi - 69)/12)`).
fn midi_hz(midi: u8) -> f32 {
    if midi == 0 {
        0.0
    } else {
        440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
    }
}

/// Dig Dug Round Start Fanfare (`(midi_lead, midi_bass, frames)`).
const START_JINGLE: &[(u8, u8, u16)] = &[
    (74, 50, 7),  // D5
    (0, 0, 2),
    (74, 50, 7),  // D5
    (0, 0, 2),
    (74, 50, 7),  // D5
    (0, 0, 2),
    (79, 55, 10), // G5
    (78, 54, 7),  // F#5
    (76, 52, 7),  // E5
    (74, 50, 14), // D5
    (78, 54, 8),  // F#5
    (79, 55, 20), // G5
];

/// Iconic Dig Dug walking melody (plays strictly while Dig Dug is moving!).
/// Alternating bouncy arcade phrase in D major / A7.
const WALK_THEME: &[(u8, u8, u16)] = &[
    // Bar 1
    (74, 50, 6), (0, 0, 2), (74, 57, 6), (0, 0, 2),
    (74, 50, 6), (0, 0, 2), (76, 57, 6), (0, 0, 2),
    // Bar 2
    (78, 50, 6), (0, 0, 2), (78, 57, 6), (0, 0, 2),
    (76, 50, 6), (0, 0, 2), (74, 57, 6), (0, 0, 2),
    // Bar 3
    (72, 48, 6), (0, 0, 2), (72, 55, 6), (0, 0, 2),
    (72, 48, 6), (0, 0, 2), (74, 55, 6), (0, 0, 2),
    // Bar 4
    (76, 48, 6), (0, 0, 2), (74, 55, 6), (0, 0, 2),
    (72, 48, 6), (0, 0, 2), (71, 55, 6), (0, 0, 2),
    // Bar 5
    (74, 50, 6), (0, 0, 2), (76, 57, 6), (0, 0, 2),
    (78, 50, 6), (0, 0, 2), (79, 57, 6), (0, 0, 2),
    // Bar 6
    (81, 50, 8), (0, 0, 2), (79, 57, 6), (0, 0, 2),
    (78, 50, 6), (0, 0, 2), (76, 57, 6), (0, 0, 2),
];

/// Death tune descending slide.
const DEATH_JINGLE: &[(u8, u16)] = &[
    (76, 6), (75, 6), (74, 6), (73, 6),
    (72, 6), (71, 6), (70, 6), (69, 8),
    (0, 6),
    (67, 7), (64, 7), (60, 18),
];

/// Stage clear celebratory fanfare.
const CLEAR_JINGLE: &[(u8, u16)] = &[
    (74, 6), (78, 6), (81, 6), (86, 14),
    (81, 6), (86, 22),
];

#[derive(Clone, Copy, Debug)]
struct ToneChannel {
    phase: f32,
    freq: f32,
    target_freq: f32,
    freq_step: f32,
    wave: usize,
    vol: f32,
    timer: u16,
}

impl Default for ToneChannel {
    fn default() -> Self {
        Self {
            phase: 0.0,
            freq: 0.0,
            target_freq: 0.0,
            freq_step: 0.0,
            wave: 0,
            vol: 0.0,
            timer: 0,
        }
    }
}

pub struct DigDugAudio {
    pub muted: bool,
    // Music sequencers
    start_seq_idx: usize,
    start_seq_timer: u16,
    start_active: bool,
    clear_seq_idx: usize,
    clear_seq_timer: u16,
    clear_active: bool,
    death_seq_idx: usize,
    death_seq_timer: u16,
    death_active: bool,
    walk_idx: usize,
    walk_timer: u16,
    walk_sub: u8,
    // SFX voices
    music_lead: ToneChannel,
    music_bass: ToneChannel,
    sfx_main: ToneChannel,
    sfx_sub: ToneChannel,
    noise_timer: u16,
    noise_vol: f32,
    noise_pitch: u8,
    noise_lfsr: u32,
    noise_tick: u8,
    noise_hold: f32,
    extra_life_timer: u16,
    coin_timer: u16,
}

impl DigDugAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            start_seq_idx: 0,
            start_seq_timer: 0,
            start_active: false,
            clear_seq_idx: 0,
            clear_seq_timer: 0,
            clear_active: false,
            death_seq_idx: 0,
            death_seq_timer: 0,
            death_active: false,
            walk_idx: 0,
            walk_timer: 0,
            walk_sub: 0,
            music_lead: ToneChannel { wave: 0, ..Default::default() },
            music_bass: ToneChannel { wave: 2, ..Default::default() },
            sfx_main: ToneChannel { wave: 1, ..Default::default() },
            sfx_sub: ToneChannel { wave: 3, ..Default::default() },
            noise_timer: 0,
            noise_vol: 0.0,
            noise_pitch: 6,
            noise_lfsr: 0xACE1,
            noise_tick: 0,
            noise_hold: 0.0,
            extra_life_timer: 0,
            coin_timer: 0,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn stop_all(&mut self) {
        self.start_active = false;
        self.clear_active = false;
        self.death_active = false;
        self.music_lead.vol = 0.0;
        self.music_bass.vol = 0.0;
        self.sfx_main.vol = 0.0;
        self.sfx_sub.vol = 0.0;
        self.noise_timer = 0;
        self.noise_vol = 0.0;
    }

    pub fn play_start_jingle(&mut self) {
        self.stop_all();
        self.start_active = true;
        self.start_seq_idx = 0;
        self.start_seq_timer = 0;
        self.walk_idx = 0;
        self.walk_timer = 0;
    }

    pub fn play_stage_clear(&mut self) {
        self.clear_active = true;
        self.clear_seq_idx = 0;
        self.clear_seq_timer = 0;
        self.music_bass.vol = 0.0;
    }

    pub fn play_death(&mut self) {
        self.start_active = false;
        self.clear_active = false;
        self.death_active = true;
        self.death_seq_idx = 0;
        self.death_seq_timer = 0;
        self.music_bass.vol = 0.0;
    }

    pub fn play_coin(&mut self) {
        self.coin_timer = 14;
    }

    pub fn play_extra_life(&mut self) {
        self.extra_life_timer = 36;
    }

    pub fn play_pump_throw(&mut self) {
        self.sfx_main = ToneChannel {
            phase: self.sfx_main.phase,
            freq: 760.0,
            target_freq: 420.0,
            freq_step: -45.0,
            wave: 4,
            vol: 0.20,
            timer: 8,
        };
    }

    pub fn play_pump_inflate(&mut self, stage: u8) {
        let base = match stage {
            1 => 320.0,
            2 => 440.0,
            _ => 580.0,
        };
        self.sfx_main = ToneChannel {
            phase: self.sfx_main.phase,
            freq: base,
            target_freq: base + 180.0,
            freq_step: 24.0,
            wave: 1,
            vol: 0.24,
            timer: 8,
        };
    }

    pub fn play_enemy_pop(&mut self) {
        self.sfx_main = ToneChannel {
            phase: 0.0,
            freq: 920.0,
            target_freq: 180.0,
            freq_step: -62.0,
            wave: 5,
            vol: 0.28,
            timer: 14,
        };
        self.noise_timer = 10;
        self.noise_vol = 0.22;
        self.noise_pitch = 4;
    }

    pub fn play_rock_fall(&mut self) {
        self.sfx_sub = ToneChannel {
            phase: 0.0,
            freq: 220.0,
            target_freq: 95.0,
            freq_step: -4.0,
            wave: 3,
            vol: 0.20,
            timer: 16,
        };
    }

    pub fn play_rock_crush(&mut self) {
        self.sfx_sub = ToneChannel {
            phase: 0.0,
            freq: 150.0,
            target_freq: 52.0,
            freq_step: -6.0,
            wave: 6,
            vol: 0.28,
            timer: 18,
        };
        self.noise_timer = 14;
        self.noise_vol = 0.26;
        self.noise_pitch = 9;
    }

    pub fn play_fire(&mut self) {
        self.noise_timer = 18;
        self.noise_vol = 0.22;
        self.noise_pitch = 5;
        self.sfx_sub = ToneChannel {
            phase: 0.0,
            freq: 360.0,
            target_freq: 140.0,
            freq_step: -13.0,
            wave: 5,
            vol: 0.16,
            timer: 16,
        };
    }

    pub fn play_veggie(&mut self) {
        self.sfx_main = ToneChannel {
            phase: 0.0,
            freq: 660.0,
            target_freq: 1320.0,
            freq_step: 48.0,
            wave: 0,
            vol: 0.24,
            timer: 16,
        };
    }

    pub fn play_flee_beep(&mut self) {
        if self.sfx_sub.timer == 0 {
            self.sfx_sub = ToneChannel {
                phase: 0.0,
                freq: 988.0,
                target_freq: 880.0,
                freq_step: -16.0,
                wave: 2,
                vol: 0.14,
                timer: 6,
            };
        }
    }

    fn step_sequencers(&mut self, digdug_moving: bool, hurry_up: bool) {
        if self.start_active {
            if self.start_seq_timer == 0 {
                if self.start_seq_idx < START_JINGLE.len() {
                    let (lead, bass, dur) = START_JINGLE[self.start_seq_idx];
                    self.start_seq_idx += 1;
                    self.start_seq_timer = dur;
                    self.music_lead.freq = midi_hz(lead);
                    self.music_lead.target_freq = self.music_lead.freq;
                    self.music_lead.vol = if lead > 0 { 0.20 } else { 0.0 };
                    self.music_lead.wave = 0;
                    self.music_bass.freq = midi_hz(bass);
                    self.music_bass.target_freq = self.music_bass.freq;
                    self.music_bass.vol = if bass > 0 { 0.14 } else { 0.0 };
                    self.music_bass.wave = 2;
                } else {
                    self.start_active = false;
                    self.music_lead.vol = 0.0;
                    self.music_bass.vol = 0.0;
                }
            }
            if self.start_seq_timer > 0 {
                self.start_seq_timer -= 1;
            }
        } else if self.clear_active {
            if self.clear_seq_timer == 0 {
                if self.clear_seq_idx < CLEAR_JINGLE.len() {
                    let (lead, dur) = CLEAR_JINGLE[self.clear_seq_idx];
                    self.clear_seq_idx += 1;
                    self.clear_seq_timer = dur;
                    self.music_lead.freq = midi_hz(lead);
                    self.music_lead.target_freq = self.music_lead.freq;
                    self.music_lead.vol = 0.22;
                    self.music_lead.wave = 0;
                } else {
                    self.clear_active = false;
                    self.music_lead.vol = 0.0;
                }
            }
            if self.clear_seq_timer > 0 {
                self.clear_seq_timer -= 1;
            }
        } else if self.death_active {
            if self.death_seq_timer == 0 {
                if self.death_seq_idx < DEATH_JINGLE.len() {
                    let (lead, dur) = DEATH_JINGLE[self.death_seq_idx];
                    self.death_seq_idx += 1;
                    self.death_seq_timer = dur;
                    self.music_lead.freq = midi_hz(lead);
                    self.music_lead.target_freq = self.music_lead.freq;
                    self.music_lead.vol = if lead > 0 { 0.22 } else { 0.0 };
                    self.music_lead.wave = 4;
                } else {
                    self.death_active = false;
                    self.music_lead.vol = 0.0;
                }
            }
            if self.death_seq_timer > 0 {
                self.death_seq_timer -= 1;
            }
        } else if digdug_moving {
            if self.walk_timer == 0 {
                let (lead, bass, mut dur) = WALK_THEME[self.walk_idx];
                self.walk_idx = (self.walk_idx + 1) % WALK_THEME.len();
                if hurry_up {
                    dur = (dur * 2 / 3).max(1);
                }
                self.walk_timer = dur;
                let shift = if hurry_up { 2 } else { 0 };
                self.music_lead.freq = midi_hz(if lead > 0 { lead + shift } else { 0 });
                self.music_lead.target_freq = self.music_lead.freq;
                self.music_lead.vol = if lead > 0 { 0.16 } else { 0.0 };
                self.music_lead.wave = 0;
                self.music_bass.freq = midi_hz(if bass > 0 { bass + shift } else { 0 });
                self.music_bass.target_freq = self.music_bass.freq;
                self.music_bass.vol = if bass > 0 { 0.11 } else { 0.0 };
                self.music_bass.wave = 2;
            }
            if self.walk_timer > 0 {
                self.walk_timer -= 1;
            }
        } else {
            // Iconic Dig Dug signature: walking theme halts instantly when player stops!
            self.music_lead.vol = 0.0;
            self.music_bass.vol = 0.0;
        }

        if self.coin_timer > 0 {
            self.coin_timer -= 1;
            self.sfx_main.wave = 0;
            self.sfx_main.freq = if self.coin_timer > 7 { 988.0 } else { 1318.5 };
            self.sfx_main.vol = 0.22;
            self.sfx_main.timer = 1;
        }
        if self.extra_life_timer > 0 {
            self.extra_life_timer -= 1;
            let step = (36 - self.extra_life_timer) / 6;
            let notes = [72, 76, 79, 84, 79, 84];
            self.sfx_sub.wave = 0;
            self.sfx_sub.freq = midi_hz(notes[(step as usize).min(notes.len() - 1)]);
            self.sfx_sub.vol = 0.20;
            self.sfx_sub.timer = 2;
        }

        for ch in [&mut self.sfx_main, &mut self.sfx_sub] {
            if ch.timer > 0 {
                ch.timer -= 1;
                ch.freq = (ch.freq + ch.freq_step).clamp(40.0, 2400.0);
                if ch.timer == 0 {
                    ch.vol = 0.0;
                }
            }
        }

        if self.noise_timer > 0 {
            self.noise_timer -= 1;
            if self.noise_timer == 0 {
                self.noise_vol = 0.0;
            }
        }
        self.walk_sub = self.walk_sub.wrapping_add(1);
    }

    fn sample_wsg(ch: &mut ToneChannel) -> f32 {
        if ch.vol <= 0.001 || ch.freq <= 1.0 {
            return 0.0;
        }
        let table = &WSG_WAVEFORMS[ch.wave & 7];
        let idx = ((ch.phase * 32.0) as usize) & 31;
        let sample = (table[idx] as f32 / 7.5) - 1.0;
        ch.phase += ch.freq / SAMPLE_RATE as f32;
        if ch.phase >= 1.0 {
            ch.phase -= ch.phase.floor();
        }
        sample * ch.vol
    }

    /// Generate 1 arcade frame (`735` mono `f32` samples @ 44,100 Hz).
    pub fn step_frame(&mut self, digdug_moving: bool, hurry_up: bool) -> Vec<f32> {
        self.step_sequencers(digdug_moving, hurry_up);
        let mut out = vec![0.0_f32; SAMPLES_PER_FRAME];
        if self.muted {
            return out;
        }
        for s in &mut out {
            let mut v = Self::sample_wsg(&mut self.music_lead)
                + Self::sample_wsg(&mut self.music_bass)
                + Self::sample_wsg(&mut self.sfx_main)
                + Self::sample_wsg(&mut self.sfx_sub);

            if self.noise_vol > 0.001 {
                self.noise_tick = self.noise_tick.wrapping_add(1);
                if self.noise_tick >= self.noise_pitch.max(1) {
                    self.noise_tick = 0;
                    let bit = ((self.noise_lfsr >> 0) ^ (self.noise_lfsr >> 2) ^ (self.noise_lfsr >> 3) ^ (self.noise_lfsr >> 5)) & 1;
                    self.noise_lfsr = (self.noise_lfsr >> 1) | (bit << 15);
                    self.noise_hold = if (self.noise_lfsr & 1) != 0 { 1.0 } else { -1.0 };
                }
                v += self.noise_hold * self.noise_vol;
            }
            *s = v.clamp(-0.92, 0.92);
        }
        out
    }
}

impl Default for DigDugAudio {
    fn default() -> Self {
        Self::new()
    }
}
