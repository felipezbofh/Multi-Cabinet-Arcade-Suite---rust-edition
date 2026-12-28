#![allow(dead_code, unused_imports, clippy::all)]
pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

#[derive(Clone, Copy, Debug, Default)]
struct Tone {
    phase: f32,
    freq: f32,
    step: f32,
    vol: f32,
    timer: u16,
}

pub struct MissileAudio {
    pub muted: bool,
    launch_noise_timer: u16,
    launch_noise_vol: f32,
    blast_noise_timer: u16,
    blast_noise_vol: f32,
    blast_pitch: u8,
    rumble_osc: Tone,
    tally_osc: Tone,
    siren_phase: f32,
    siren_lfo: f32,
    smart_bomb_hum: bool,
    smart_phase: f32,
    smart_lfo: f32,
    noise_tick: u8,
    noise_lfsr: u32,
    noise_hold: f32,
    coin_timer: u16,
    bonus_city_timer: u16,
}

impl MissileAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            launch_noise_timer: 0,
            launch_noise_vol: 0.0,
            blast_noise_timer: 0,
            blast_noise_vol: 0.0,
            blast_pitch: 6,
            rumble_osc: Tone::default(),
            tally_osc: Tone::default(),
            siren_phase: 0.0,
            siren_lfo: 0.0,
            smart_bomb_hum: false,
            smart_phase: 0.0,
            smart_lfo: 0.0,
            noise_tick: 0,
            noise_lfsr: 0xFACE,
            noise_hold: 0.0,
            coin_timer: 0,
            bonus_city_timer: 0,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn play_launch(&mut self) {
        self.launch_noise_timer = 10;
        self.launch_noise_vol = 0.16;
        self.tally_osc = Tone {
            phase: 0.0,
            freq: 260.0,
            step: 36.0,
            vol: 0.12,
            timer: 8,
        };
    }

    pub fn play_explosion(&mut self) {
        self.blast_noise_timer = 22;
        self.blast_noise_vol = 0.25;
        self.blast_pitch = 9;
        self.rumble_osc = Tone {
            phase: 0.0,
            freq: 140.0,
            step: -4.0,
            vol: 0.20,
            timer: 20,
        };
    }

    pub fn set_smart_bomb_hum(&mut self, active: bool) {
        self.smart_bomb_hum = active;
    }

    pub fn play_the_end_blast(&mut self) {
        self.blast_noise_timer = 90;
        self.blast_noise_vol = 0.38;
        self.blast_pitch = 18;
        self.rumble_osc = Tone {
            phase: 0.0,
            freq: 92.0,
            step: -0.7,
            vol: 0.30,
            timer: 85,
        };
    }

    pub fn play_city_hit(&mut self) {
        self.blast_noise_timer = 44;
        self.blast_noise_vol = 0.32;
        self.blast_pitch = 14;
        self.rumble_osc = Tone {
            phase: 0.0,
            freq: 110.0,
            step: -1.5,
            vol: 0.26,
            timer: 42,
        };
    }

    pub fn play_tally_tick(&mut self, pitch_step: u32) {
        self.tally_osc = Tone {
            phase: 0.0,
            freq: 520.0 + (pitch_step.min(24) as f32) * 32.0,
            step: 0.0,
            vol: 0.18,
            timer: 3,
        };
    }

    pub fn play_low_ammo(&mut self) {
        self.tally_osc = Tone {
            phase: 0.0,
            freq: 440.0,
            step: -25.0,
            vol: 0.18,
            timer: 7,
        };
    }

    pub fn play_coin(&mut self) {
        self.coin_timer = 14;
    }

    pub fn play_bonus_city(&mut self) {
        self.bonus_city_timer = 32;
    }

    pub fn step_frame(&mut self, aircraft_active: bool) -> Vec<f32> {
        if self.launch_noise_timer > 0 {
            self.launch_noise_timer -= 1;
            if self.launch_noise_timer == 0 {
                self.launch_noise_vol = 0.0;
            }
        }
        if self.blast_noise_timer > 0 {
            self.blast_noise_timer -= 1;
            if self.blast_noise_timer == 0 {
                self.blast_noise_vol = 0.0;
            }
        }
        if self.coin_timer > 0 {
            self.coin_timer -= 1;
            self.tally_osc = Tone {
                phase: self.tally_osc.phase,
                freq: if self.coin_timer > 7 { 920.0 } else { 1240.0 },
                step: 0.0,
                vol: 0.20,
                timer: 2,
            };
        }
        if self.bonus_city_timer > 0 {
            self.bonus_city_timer -= 1;
            let notes = [523.2, 659.2, 784.0, 1046.5, 784.0, 1046.5];
            let idx = ((32 - self.bonus_city_timer) / 5) as usize;
            self.tally_osc = Tone {
                phase: self.tally_osc.phase,
                freq: notes[idx.min(notes.len() - 1)],
                step: 0.0,
                vol: 0.22,
                timer: 2,
            };
        }
        for t in [&mut self.rumble_osc, &mut self.tally_osc] {
            if t.timer > 0 {
                t.timer -= 1;
                t.freq = (t.freq + t.step).clamp(35.0, 2400.0);
                if t.timer == 0 {
                    t.vol = 0.0;
                }
            }
        }

        let mut out = vec![0.0_f32; SAMPLES_PER_FRAME];
        if self.muted {
            return out;
        }

        for s in &mut out {
            let mut val = 0.0_f32;

            if aircraft_active {
                self.siren_lfo = (self.siren_lfo + 3.4 / SAMPLE_RATE as f32) % 1.0;
                let hz = 310.0 + (self.siren_lfo * std::f32::consts::TAU).sin() * 90.0;
                self.siren_phase = (self.siren_phase + hz / SAMPLE_RATE as f32) % 1.0;
                let sq = if self.siren_phase < 0.35 { 1.0 } else { -1.0 };
                val += sq * 0.08;
            }

            if self.smart_bomb_hum {
                self.smart_lfo = (self.smart_lfo + 9.5 / SAMPLE_RATE as f32) % 1.0;
                let hz = 640.0 + (self.smart_lfo * std::f32::consts::TAU).sin() * 190.0;
                self.smart_phase = (self.smart_phase + hz / SAMPLE_RATE as f32) % 1.0;
                let sq = if self.smart_phase < 0.45 { 1.0 } else { -1.0 };
                val += sq * 0.075;
            }

            for t in [&mut self.rumble_osc, &mut self.tally_osc] {
                if t.vol > 0.001 {
                    let sq = if t.phase < 0.5 { 1.0 } else { -1.0 };
                    t.phase = (t.phase + t.freq / SAMPLE_RATE as f32) % 1.0;
                    val += sq * t.vol;
                }
            }

            let active_noise = self.blast_noise_vol.max(self.launch_noise_vol);
            if active_noise > 0.001 {
                let pitch = if self.blast_noise_vol > 0.001 {
                    self.blast_pitch
                } else {
                    2
                };
                self.noise_tick = self.noise_tick.wrapping_add(1);
                if self.noise_tick >= pitch {
                    self.noise_tick = 0;
                    let bit = ((self.noise_lfsr >> 0) ^ (self.noise_lfsr >> 2) ^ (self.noise_lfsr >> 4)) & 1;
                    self.noise_lfsr = (self.noise_lfsr >> 1) | (bit << 15);
                    self.noise_hold = if (self.noise_lfsr & 1) != 0 { 1.0 } else { -1.0 };
                }
                val += self.noise_hold * active_noise;
            }

            *s = val.clamp(-0.92, 0.92);
        }
        out
    }
}

impl Default for MissileAudio {
    fn default() -> Self {
        Self::new()
    }
}
