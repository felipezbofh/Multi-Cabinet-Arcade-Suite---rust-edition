#![allow(dead_code, unused_imports, clippy::all)]
pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

#[derive(Clone, Copy, Debug, Default)]
struct Osc {
    phase: f32,
    freq: f32,
    step: f32,
    vol: f32,
    timer: u16,
}

pub struct GalaxianAudio {
    pub muted: bool,
    drone_phase: f32,
    drone_lfo_phase: f32,
    dive_phase: f32,
    dive_lfo_phase: f32,
    dive_timer: u16,

    fire_osc: Osc,
    hit_osc: Osc,
    chime_osc: Osc,
    noise_timer: u16,
    noise_vol: f32,
    noise_pitch: u8,
    noise_tick: u8,
    noise_lfsr: u32,
    noise_hold: f32,

    coin_timer: u16,
    extra_life_timer: u16,
}

impl GalaxianAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            drone_phase: 0.0,
            drone_lfo_phase: 0.0,
            dive_phase: 0.0,
            dive_lfo_phase: 0.0,
            dive_timer: 0,
            fire_osc: Osc::default(),
            hit_osc: Osc::default(),
            chime_osc: Osc::default(),
            noise_timer: 0,
            noise_vol: 0.0,
            noise_pitch: 6,
            noise_tick: 0,
            noise_lfsr: 0xCAFE,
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
        self.dive_timer = 0;
        self.fire_osc = Osc::default();
        self.hit_osc = Osc::default();
        self.chime_osc = Osc::default();
        self.noise_timer = 0;
        self.noise_vol = 0.0;
        self.coin_timer = 0;
        self.extra_life_timer = 0;
    }

    pub fn play_fire(&mut self) {
        self.fire_osc = Osc {
            phase: 0.0,
            freq: 1450.0,
            step: -110.0,
            vol: 0.22,
            timer: 10,
        };
    }

    pub fn play_dive(&mut self) {
        if self.dive_timer < 12 {
            self.dive_timer = 55;
            self.dive_lfo_phase = 0.0;
        }
    }

    pub fn play_alien_hit(&mut self) {
        self.hit_osc = Osc {
            phase: 0.0,
            freq: 460.0,
            step: -24.0,
            vol: 0.22,
            timer: 12,
        };
        self.noise_timer = 11;
        self.noise_vol = 0.22;
        self.noise_pitch = 6;
    }

    pub fn play_flagship_bonus(&mut self) {
        self.chime_osc = Osc {
            phase: 0.0,
            freq: 880.0,
            step: 32.0,
            vol: 0.24,
            timer: 18,
        };
    }

    pub fn play_player_death(&mut self) {
        self.hit_osc = Osc {
            phase: 0.0,
            freq: 220.0,
            step: -4.0,
            vol: 0.24,
            timer: 38,
        };
        self.noise_timer = 46;
        self.noise_vol = 0.30;
        self.noise_pitch = 12;
    }

    pub fn play_coin(&mut self) {
        self.coin_timer = 14;
    }

    pub fn play_extra_life(&mut self) {
        self.extra_life_timer = 34;
    }

    pub fn step_frame(&mut self, active_play: bool, alive_ratio: f32) -> Vec<f32> {
        // Step frame timers
        if self.dive_timer > 0 {
            self.dive_timer -= 1;
        }
        if self.coin_timer > 0 {
            self.coin_timer -= 1;
            self.chime_osc = Osc {
                phase: self.chime_osc.phase,
                freq: if self.coin_timer > 7 { 988.0 } else { 1318.5 },
                step: 0.0,
                vol: 0.22,
                timer: 2,
            };
        }
        if self.extra_life_timer > 0 {
            self.extra_life_timer -= 1;
            let notes = [659.2, 784.0, 987.8, 1318.5, 987.8, 1318.5];
            let idx = ((34 - self.extra_life_timer) / 6) as usize;
            self.chime_osc = Osc {
                phase: self.chime_osc.phase,
                freq: notes[idx.min(notes.len() - 1)],
                step: 0.0,
                vol: 0.22,
                timer: 2,
            };
        }

        for osc in [&mut self.fire_osc, &mut self.hit_osc, &mut self.chime_osc] {
            if osc.timer > 0 {
                osc.timer -= 1;
                osc.freq = (osc.freq + osc.step).clamp(45.0, 2600.0);
                if osc.timer == 0 {
                    osc.vol = 0.0;
                }
            }
        }
        if self.noise_timer > 0 {
            self.noise_timer -= 1;
            if self.noise_timer == 0 {
                self.noise_vol = 0.0;
            }
        }

        let mut out = vec![0.0_f32; SAMPLES_PER_FRAME];
        if self.muted {
            return out;
        }

        // Authentic Galaxian swarming background pulse rate increases as enemies are cleared
        let urgency = 1.0 - alive_ratio.clamp(0.0, 1.0);
        let lfo_rate = 1.8 + urgency * 3.8;
        let base_drone_hz = 78.0 + urgency * 36.0;

        for s in &mut out {
            let mut val = 0.0_f32;

            if active_play {
                self.drone_lfo_phase = (self.drone_lfo_phase + lfo_rate / SAMPLE_RATE as f32) % 1.0;
                let mod_hz = base_drone_hz + (self.drone_lfo_phase * std::f32::consts::TAU).sin() * 14.0;
                self.drone_phase = (self.drone_phase + mod_hz / SAMPLE_RATE as f32) % 1.0;
                let tri = 1.0 - 4.0 * (self.drone_phase - 0.5).abs();
                val += tri * 0.11;
            }

            if self.dive_timer > 0 {
                self.dive_lfo_phase = (self.dive_lfo_phase + 7.5 / SAMPLE_RATE as f32) % 1.0;
                let dive_hz = 620.0 + (self.dive_lfo_phase * std::f32::consts::TAU).sin() * 240.0;
                self.dive_phase = (self.dive_phase + dive_hz / SAMPLE_RATE as f32) % 1.0;
                let sq = if self.dive_phase < 0.5 { 1.0 } else { -1.0 };
                val += sq * 0.09;
            }

            for osc in [&mut self.fire_osc, &mut self.hit_osc, &mut self.chime_osc] {
                if osc.vol > 0.001 {
                    let sq = if osc.phase < 0.5 { 1.0 } else { -1.0 };
                    osc.phase = (osc.phase + osc.freq / SAMPLE_RATE as f32) % 1.0;
                    val += sq * osc.vol;
                }
            }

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

            *s = val.clamp(-0.90, 0.90);
        }
        out
    }
}

impl Default for GalaxianAudio {
    fn default() -> Self {
        Self::new()
    }
}
