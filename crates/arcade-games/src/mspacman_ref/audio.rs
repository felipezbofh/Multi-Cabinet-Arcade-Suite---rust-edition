#![allow(dead_code, unused_imports, clippy::all)]
use crate::mspacman_ref::assets::WSG_WAVEFORMS;

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

fn midi_hz(midi: u8) -> f32 {
    if midi == 0 {
        0.0
    } else {
        440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
    }
}

/// Iconic jazzy Ms. Pac-Man Start Jingle (`(lead_midi, bass_midi, frames)`).
const MSPAC_START_JINGLE: &[(u8, u8, u16)] = &[
    (71, 47, 5), (72, 48, 5), (74, 50, 5), (76, 52, 8),
    (79, 55, 6), (76, 52, 6), (74, 50, 6), (72, 48, 8),
    (76, 52, 5), (77, 53, 5), (79, 55, 5), (81, 57, 8),
    (83, 59, 6), (81, 57, 6), (79, 55, 6), (76, 52, 8),
    (79, 55, 6), (83, 59, 6), (86, 62, 10), (84, 60, 6),
    (83, 59, 6), (81, 57, 6), (79, 55, 10), (84, 60, 18),
];

const DEATH_NOTES: &[(u8, u16)] = &[
    (81, 5), (79, 5), (77, 5), (76, 5),
    (74, 5), (72, 5), (71, 5), (69, 6),
    (67, 6), (64, 7), (60, 14),
];

#[derive(Clone, Copy, Debug, Default)]
struct WsgVoice {
    phase: f32,
    freq: f32,
    step: f32,
    wave: usize,
    vol: f32,
    timer: u16,
}

pub struct MsPacAudio {
    pub muted: bool,
    start_active: bool,
    start_idx: usize,
    start_timer: u16,
    death_active: bool,
    death_idx: usize,
    death_timer: u16,
    waka_toggle: bool,

    lead: WsgVoice,
    bass: WsgVoice,
    sfx: WsgVoice,
    siren_phase: f32,
    siren_lfo: f32,
    coin_timer: u16,
    extra_life_timer: u16,
}

impl MsPacAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            start_active: false,
            start_idx: 0,
            start_timer: 0,
            death_active: false,
            death_idx: 0,
            death_timer: 0,
            waka_toggle: false,
            lead: WsgVoice { wave: 0, ..Default::default() },
            bass: WsgVoice { wave: 2, ..Default::default() },
            sfx: WsgVoice { wave: 1, ..Default::default() },
            siren_phase: 0.0,
            siren_lfo: 0.0,
            coin_timer: 0,
            extra_life_timer: 0,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn stop_all(&mut self) {
        self.start_active = false;
        self.death_active = false;
        self.lead.vol = 0.0;
        self.bass.vol = 0.0;
        self.sfx.vol = 0.0;
    }

    pub fn play_start_jingle(&mut self) {
        self.stop_all();
        self.start_active = true;
        self.start_idx = 0;
        self.start_timer = 0;
    }

    pub fn play_death(&mut self) {
        self.start_active = false;
        self.death_active = true;
        self.death_idx = 0;
        self.death_timer = 0;
        self.bass.vol = 0.0;
    }

    pub fn play_eat_dot(&mut self) {
        self.waka_toggle = !self.waka_toggle;
        self.sfx = WsgVoice {
            phase: 0.0,
            freq: if self.waka_toggle { 320.0 } else { 490.0 },
            step: if self.waka_toggle { 32.0 } else { -36.0 },
            wave: 3,
            vol: 0.20,
            timer: 6,
        };
    }

    pub fn play_eat_ghost(&mut self) {
        self.sfx = WsgVoice {
            phase: 0.0,
            freq: 260.0,
            step: 58.0,
            wave: 1,
            vol: 0.25,
            timer: 16,
        };
    }

    pub fn play_eat_fruit(&mut self) {
        self.sfx = WsgVoice {
            phase: 0.0,
            freq: 660.0,
            step: 42.0,
            wave: 0,
            vol: 0.24,
            timer: 14,
        };
    }

    pub fn play_fruit_bounce(&mut self) {
        if self.sfx.timer == 0 {
            self.sfx = WsgVoice {
                phase: 0.0,
                freq: 210.0,
                step: 22.0,
                wave: 2,
                vol: 0.12,
                timer: 5,
            };
        }
    }

    pub fn play_coin(&mut self) {
        self.coin_timer = 14;
    }

    pub fn play_extra_life(&mut self) {
        self.extra_life_timer = 34;
    }

    fn sample_wsg(v: &mut WsgVoice) -> f32 {
        if v.vol <= 0.001 || v.freq <= 1.0 {
            return 0.0;
        }
        let table = &WSG_WAVEFORMS[v.wave & 7];
        let idx = ((v.phase * 32.0) as usize) & 31;
        let s = (table[idx] as f32 / 7.5) - 1.0;
        v.phase = (v.phase + v.freq / SAMPLE_RATE as f32) % 1.0;
        s * v.vol
    }

    pub fn step_frame(
        &mut self,
        playing: bool,
        frightened: bool,
        eyes_retreating: bool,
        dots_remaining_ratio: f32,
    ) -> Vec<f32> {
        if self.start_active {
            if self.start_timer == 0 {
                if self.start_idx < MSPAC_START_JINGLE.len() {
                    let (l, b, d) = MSPAC_START_JINGLE[self.start_idx];
                    self.start_idx += 1;
                    self.start_timer = d;
                    self.lead.freq = midi_hz(l);
                    self.lead.vol = 0.20;
                    self.lead.wave = 0;
                    self.bass.freq = midi_hz(b);
                    self.bass.vol = 0.14;
                    self.bass.wave = 2;
                } else {
                    self.start_active = false;
                    self.lead.vol = 0.0;
                    self.bass.vol = 0.0;
                }
            }
            if self.start_timer > 0 {
                self.start_timer -= 1;
            }
        } else if self.death_active {
            if self.death_timer == 0 {
                if self.death_idx < DEATH_NOTES.len() {
                    let (n, d) = DEATH_NOTES[self.death_idx];
                    self.death_idx += 1;
                    self.death_timer = d;
                    self.lead.freq = midi_hz(n);
                    self.lead.vol = 0.22;
                    self.lead.wave = 4;
                } else {
                    self.death_active = false;
                    self.lead.vol = 0.0;
                }
            }
            if self.death_timer > 0 {
                self.death_timer -= 1;
            }
        } else {
            self.lead.vol = 0.0;
            self.bass.vol = 0.0;
        }

        if self.coin_timer > 0 {
            self.coin_timer -= 1;
            self.sfx.wave = 0;
            self.sfx.freq = if self.coin_timer > 7 { 988.0 } else { 1318.5 };
            self.sfx.step = 0.0;
            self.sfx.vol = 0.22;
            self.sfx.timer = 1;
        }
        if self.extra_life_timer > 0 {
            self.extra_life_timer -= 1;
            let notes = [72, 76, 79, 84, 79, 84];
            let idx = ((34 - self.extra_life_timer) / 6) as usize;
            self.sfx.wave = 0;
            self.sfx.freq = midi_hz(notes[idx.min(notes.len() - 1)]);
            self.sfx.step = 0.0;
            self.sfx.vol = 0.22;
            self.sfx.timer = 2;
        }

        if self.sfx.timer > 0 {
            self.sfx.timer -= 1;
            self.sfx.freq = (self.sfx.freq + self.sfx.step).clamp(60.0, 2600.0);
            if self.sfx.timer == 0 {
                self.sfx.vol = 0.0;
            }
        }

        let mut out = vec![0.0_f32; SAMPLES_PER_FRAME];
        if self.muted {
            return out;
        }

        let urgency = 1.0 - dots_remaining_ratio.clamp(0.0, 1.0);
        let (siren_lfo_hz, siren_base, siren_span, siren_vol) = if eyes_retreating {
            (9.0, 740.0, 180.0, 0.13)
        } else if frightened {
            (6.0, 240.0, 95.0, 0.12)
        } else if playing && !self.start_active && !self.death_active {
            (2.2 + urgency * 2.8, 220.0 + urgency * 140.0, 55.0, 0.10)
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };

        for s in &mut out {
            let mut val = Self::sample_wsg(&mut self.lead)
                + Self::sample_wsg(&mut self.bass)
                + Self::sample_wsg(&mut self.sfx);

            if siren_vol > 0.001 {
                self.siren_lfo = (self.siren_lfo + siren_lfo_hz / SAMPLE_RATE as f32) % 1.0;
                let hz = siren_base + (self.siren_lfo * std::f32::consts::TAU).sin() * siren_span;
                self.siren_phase = (self.siren_phase + hz / SAMPLE_RATE as f32) % 1.0;
                let idx = ((self.siren_phase * 32.0) as usize) & 31;
                let w = (WSG_WAVEFORMS[0][idx] as f32 / 7.5) - 1.0;
                val += w * siren_vol;
            }

            *s = val.clamp(-0.92, 0.92);
        }
        out
    }
}

impl Default for MsPacAudio {
    fn default() -> Self {
        Self::new()
    }
}
