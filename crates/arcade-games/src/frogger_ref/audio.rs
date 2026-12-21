#![allow(dead_code, unused_imports, clippy::all)]
pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

fn midi_hz(midi: u8) -> f32 {
    if midi == 0 {
        0.0
    } else {
        440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
    }
}

/// Classic Frogger round start theme (`(lead_midi, bass_midi, frames)`).
const INTRO_JINGLE: &[(u8, u8, u16)] = &[
    (72, 48, 7), (76, 52, 7), (79, 55, 7), (76, 52, 7),
    (72, 48, 7), (79, 55, 7), (84, 60, 14), (0, 0, 3),
    (83, 59, 6), (84, 60, 6), (81, 57, 6), (79, 55, 10),
    (76, 52, 6), (79, 55, 6), (72, 48, 16),
];

/// Playful bouncy Frogger arcade main loop (`(lead_midi, bass_midi, frames)`).
const BGM_LOOP: &[(u8, u8, u16)] = &[
    (72, 48, 8), (76, 55, 8), (79, 48, 8), (76, 55, 8),
    (74, 50, 8), (77, 55, 8), (81, 50, 8), (77, 55, 8),
    (76, 48, 8), (79, 55, 8), (84, 48, 8), (79, 55, 8),
    (77, 50, 8), (74, 55, 8), (72, 48, 12), (0, 0, 4),
    (79, 55, 8), (76, 48, 8), (77, 53, 8), (74, 50, 8),
    (76, 48, 8), (72, 48, 8), (74, 55, 8), (71, 55, 8),
    (72, 48, 8), (74, 50, 8), (76, 52, 8), (79, 55, 8),
    (84, 48, 10), (0, 0, 6), (79, 55, 8), (72, 48, 8),
];

const HOME_JINGLE: &[(u8, u16)] = &[
    (72, 5), (76, 5), (79, 5), (84, 12),
];

const LEVEL_CLEAR_JINGLE: &[(u8, u16)] = &[
    (72, 6), (76, 6), (79, 6), (84, 6),
    (88, 8), (84, 6), (88, 18),
];

#[derive(Clone, Copy, Debug, Default)]
struct SquareVoice {
    phase: f32,
    freq: f32,
    step: f32,
    vol: f32,
    duty: f32,
    timer: u16,
}

pub struct FroggerAudio {
    pub muted: bool,
    intro_active: bool,
    intro_idx: usize,
    intro_timer: u16,
    home_active: bool,
    home_idx: usize,
    home_timer: u16,
    clear_active: bool,
    clear_idx: usize,
    clear_timer: u16,
    bgm_idx: usize,
    bgm_timer: u16,

    music_lead: SquareVoice,
    music_bass: SquareVoice,
    sfx_main: SquareVoice,
    sfx_sub: SquareVoice,
    noise_timer: u16,
    noise_vol: f32,
    noise_pitch: u8,
    noise_tick: u8,
    noise_lfsr: u32,
    noise_hold: f32,
    coin_timer: u16,
    extra_life_timer: u16,
}

impl FroggerAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            intro_active: false,
            intro_idx: 0,
            intro_timer: 0,
            home_active: false,
            home_idx: 0,
            home_timer: 0,
            clear_active: false,
            clear_idx: 0,
            clear_timer: 0,
            bgm_idx: 0,
            bgm_timer: 0,
            music_lead: SquareVoice { duty: 0.5, ..Default::default() },
            music_bass: SquareVoice { duty: 0.25, ..Default::default() },
            sfx_main: SquareVoice { duty: 0.5, ..Default::default() },
            sfx_sub: SquareVoice { duty: 0.25, ..Default::default() },
            noise_timer: 0,
            noise_vol: 0.0,
            noise_pitch: 6,
            noise_tick: 0,
            noise_lfsr: 0xBEEF,
            noise_hold: 0.0,
            coin_timer: 0,
            extra_life_timer: 0,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn stop_all(&mut self) {
        self.intro_active = false;
        self.home_active = false;
        self.clear_active = false;
        self.music_lead.vol = 0.0;
        self.music_bass.vol = 0.0;
        self.sfx_main.vol = 0.0;
        self.sfx_sub.vol = 0.0;
        self.noise_timer = 0;
        self.noise_vol = 0.0;
    }

    pub fn play_intro(&mut self) {
        self.stop_all();
        self.intro_active = true;
        self.intro_idx = 0;
        self.intro_timer = 0;
        self.bgm_idx = 0;
        self.bgm_timer = 0;
    }

    pub fn play_hop(&mut self) {
        self.sfx_main = SquareVoice {
            phase: 0.0,
            freq: 280.0,
            step: 58.0,
            vol: 0.20,
            duty: 0.5,
            timer: 7,
        };
    }

    pub fn play_home(&mut self) {
        self.home_active = true;
        self.home_idx = 0;
        self.home_timer = 0;
    }

    pub fn play_stage_clear(&mut self) {
        self.clear_active = true;
        self.clear_idx = 0;
        self.clear_timer = 0;
    }

    pub fn play_bonus(&mut self) {
        self.sfx_sub = SquareVoice {
            phase: 0.0,
            freq: 880.0,
            step: 48.0,
            vol: 0.20,
            duty: 0.5,
            timer: 12,
        };
    }

    pub fn play_squash(&mut self) {
        self.sfx_main = SquareVoice {
            phase: 0.0,
            freq: 310.0,
            step: -16.0,
            vol: 0.24,
            duty: 0.25,
            timer: 16,
        };
        self.noise_timer = 14;
        self.noise_vol = 0.22;
        self.noise_pitch = 7;
    }

    pub fn play_splash(&mut self) {
        self.sfx_main = SquareVoice {
            phase: 0.0,
            freq: 620.0,
            step: -22.0,
            vol: 0.22,
            duty: 0.5,
            timer: 18,
        };
        self.noise_timer = 18;
        self.noise_vol = 0.20;
        self.noise_pitch = 4;
    }

    pub fn play_time_warning(&mut self) {
        if self.sfx_sub.timer == 0 {
            self.sfx_sub = SquareVoice {
                phase: 0.0,
                freq: 1046.0,
                step: 0.0,
                vol: 0.14,
                duty: 0.5,
                timer: 5,
            };
        }
    }

    pub fn play_coin(&mut self) {
        self.coin_timer = 14;
    }

    pub fn play_extra_life(&mut self) {
        self.extra_life_timer = 32;
    }

    fn step_sequencers(&mut self, bgm_playing: bool, hurry: bool) {
        if self.intro_active {
            if self.intro_timer == 0 {
                if self.intro_idx < INTRO_JINGLE.len() {
                    let (l, b, d) = INTRO_JINGLE[self.intro_idx];
                    self.intro_idx += 1;
                    self.intro_timer = d;
                    self.music_lead.freq = midi_hz(l);
                    self.music_lead.vol = if l > 0 { 0.17 } else { 0.0 };
                    self.music_bass.freq = midi_hz(b);
                    self.music_bass.vol = if b > 0 { 0.11 } else { 0.0 };
                } else {
                    self.intro_active = false;
                    self.music_lead.vol = 0.0;
                    self.music_bass.vol = 0.0;
                }
            }
            if self.intro_timer > 0 {
                self.intro_timer -= 1;
            }
        } else if self.clear_active {
            if self.clear_timer == 0 {
                if self.clear_idx < LEVEL_CLEAR_JINGLE.len() {
                    let (l, d) = LEVEL_CLEAR_JINGLE[self.clear_idx];
                    self.clear_idx += 1;
                    self.clear_timer = d;
                    self.music_lead.freq = midi_hz(l);
                    self.music_lead.vol = 0.18;
                    self.music_bass.vol = 0.0;
                } else {
                    self.clear_active = false;
                    self.music_lead.vol = 0.0;
                }
            }
            if self.clear_timer > 0 {
                self.clear_timer -= 1;
            }
        } else if bgm_playing {
            if self.bgm_timer == 0 {
                let (l, b, mut d) = BGM_LOOP[self.bgm_idx];
                self.bgm_idx = (self.bgm_idx + 1) % BGM_LOOP.len();
                if hurry {
                    d = (d * 2 / 3).max(2);
                }
                self.bgm_timer = d;
                let shift = if hurry { 2 } else { 0 };
                self.music_lead.freq = midi_hz(if l > 0 { l + shift } else { 0 });
                self.music_lead.vol = if l > 0 { 0.10 } else { 0.0 };
                self.music_bass.freq = midi_hz(if b > 0 { b + shift } else { 0 });
                self.music_bass.vol = if b > 0 { 0.07 } else { 0.0 };
            }
            if self.bgm_timer > 0 {
                self.bgm_timer -= 1;
            }
        } else {
            self.music_lead.vol = 0.0;
            self.music_bass.vol = 0.0;
        }

        if self.home_active {
            if self.home_timer == 0 {
                if self.home_idx < HOME_JINGLE.len() {
                    let (n, d) = HOME_JINGLE[self.home_idx];
                    self.home_idx += 1;
                    self.home_timer = d;
                    self.sfx_sub.freq = midi_hz(n);
                    self.sfx_sub.step = 0.0;
                    self.sfx_sub.vol = 0.19;
                    self.sfx_sub.timer = d;
                } else {
                    self.home_active = false;
                }
            }
            if self.home_timer > 0 {
                self.home_timer -= 1;
            }
        }

        if self.coin_timer > 0 {
            self.coin_timer -= 1;
            self.sfx_main.freq = if self.coin_timer > 7 { 988.0 } else { 1318.5 };
            self.sfx_main.step = 0.0;
            self.sfx_main.vol = 0.22;
            self.sfx_main.timer = 1;
        }
        if self.extra_life_timer > 0 {
            self.extra_life_timer -= 1;
            let notes = [72, 76, 79, 84, 88, 91];
            let idx = ((32 - self.extra_life_timer) / 5) as usize;
            self.sfx_sub.freq = midi_hz(notes[idx.min(notes.len() - 1)]);
            self.sfx_sub.step = 0.0;
            self.sfx_sub.vol = 0.20;
            self.sfx_sub.timer = 2;
        }

        for v in [&mut self.sfx_main, &mut self.sfx_sub] {
            if v.timer > 0 {
                v.timer -= 1;
                v.freq = (v.freq + v.step).clamp(40.0, 2600.0);
                if v.timer == 0 {
                    v.vol = 0.0;
                }
            }
        }
        if self.noise_timer > 0 {
            self.noise_timer -= 1;
            if self.noise_timer == 0 {
                self.noise_vol = 0.0;
            }
        }
    }

    fn sample_square(v: &mut SquareVoice) -> f32 {
        if v.vol <= 0.001 || v.freq <= 1.0 {
            return 0.0;
        }
        let s = if v.phase < v.duty { 1.0 } else { -1.0 };
        v.phase += v.freq / SAMPLE_RATE as f32;
        if v.phase >= 1.0 {
            v.phase -= v.phase.floor();
        }
        s * v.vol
    }

    pub fn step_frame(&mut self, bgm_playing: bool, hurry: bool) -> Vec<f32> {
        self.step_sequencers(bgm_playing, hurry);
        let mut out = vec![0.0_f32; SAMPLES_PER_FRAME];
        if self.muted {
            return out;
        }
        for sample in &mut out {
            let mut val = Self::sample_square(&mut self.music_lead)
                + Self::sample_square(&mut self.music_bass)
                + Self::sample_square(&mut self.sfx_main)
                + Self::sample_square(&mut self.sfx_sub);

            if self.noise_vol > 0.001 {
                self.noise_tick = self.noise_tick.wrapping_add(1);
                if self.noise_tick >= self.noise_pitch.max(1) {
                    self.noise_tick = 0;
                    let bit = ((self.noise_lfsr >> 0) ^ (self.noise_lfsr >> 2) ^ (self.noise_lfsr >> 3)) & 1;
                    self.noise_lfsr = (self.noise_lfsr >> 1) | (bit << 15);
                    self.noise_hold = if (self.noise_lfsr & 1) != 0 { 1.0 } else { -1.0 };
                }
                val += self.noise_hold * self.noise_vol;
            }
            *sample = val.clamp(-0.90, 0.90);
        }
        out
    }
}

impl Default for FroggerAudio {
    fn default() -> Self {
        Self::new()
    }
}
