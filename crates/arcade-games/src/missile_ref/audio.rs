//! Sound, synthesized as it plays. Pitches, noise rates, loudness and timing
//! follow what the arcade machine puts out; nothing is recorded from it.

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

const RATE: f32 = SAMPLE_RATE as f32;
/// The arcade counts in frames of its 61 Hz screen.
const TICK: f32 = RATE / 61.035_156;

/// The eight-step falling run that opens a wave, played six times: (Hz, level).
const START: [(f32, f32); 8] = [
    (1248.0, 0.058), (1020.0, 0.052), (861.0, 0.061), (744.0, 0.070),
    (656.0, 0.078), (592.0, 0.086), (533.0, 0.094), (486.0, 0.101),
];
/// The bomber's warble, three arcade frames a step.
const BOMBER: [f32; 11] = [275.0, 393.0, 217.0, 305.0, 193.0, 240.0, 316.0, 205.0, 258.0, 357.0, 188.0];
/// The satellite's falling chords, two arcade frames a note.
const SATELLITE: [[f32; 3]; 8] = [
    [574.0, 979.0, 1945.0], [551.0, 820.0, 2355.0], [521.0, 803.0, 2080.0], [504.0, 762.0, 1688.0],
    [486.0, 738.0, 1412.0], [475.0, 662.0, 1400.0], [463.0, 639.0, 1090.0], [445.0, 580.0, 1072.0],
];

/// Random levels held for a while: the lower the rate, the deeper the noise.
#[derive(Clone, Copy)]
struct Noise {
    seed: u32,
    clock: f32,
    held: f32,
}

impl Noise {
    fn new(seed: u32) -> Self {
        Self { seed, clock: 1.0, held: 1.0 }
    }

    fn next(&mut self, rate: f32) -> f32 {
        self.clock += rate / RATE;
        if self.clock >= 1.0 {
            self.clock -= 1.0;
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            self.held = if self.seed & 1 == 0 { 1.0 } else { -1.0 };
        }
        self.held
    }
}

fn square(phase: &mut f32, hz: f32) -> f32 {
    *phase = (*phase + hz / RATE).fract();
    if *phase < 0.5 { 1.0 } else { -1.0 }
}

/// Linear interpolation through evenly spaced points, `x` in `0..1`.
fn curve(points: &[f32], x: f32) -> f32 {
    let p = x.clamp(0.0, 1.0) * (points.len() - 1) as f32;
    let i = (p as usize).min(points.len() - 2);
    points[i] + (points[i + 1] - points[i]) * (p - i as f32)
}

#[derive(Clone, Copy, PartialEq)]
enum Cue {
    WaveStart,
    Launch,
    Blast,
    TheEnd,
    LowAmmo,
    Empty,
    Tally,
    Coin,
    BonusCity,
}

impl Cue {
    /// Length in arcade frames.
    fn frames(self) -> f32 {
        match self {
            Self::WaveStart => 96.0,
            Self::Launch => 80.0,
            Self::Blast => 48.0,
            Self::TheEnd => 510.0,
            Self::LowAmmo => 80.0,
            Self::Empty => 16.0,
            Self::Tally => 2.0,
            Self::Coin => 14.0,
            Self::BonusCity => 32.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Voice {
    cue: Cue,
    sample: u32,
    phase: f32,
    noise: Noise,
}

impl Voice {
    fn next(&mut self) -> Option<f32> {
        let at = self.sample as f32 / TICK;
        let x = at / self.cue.frames();
        if x >= 1.0 {
            return None;
        }
        self.sample += 1;
        Some(match self.cue {
            Cue::WaveStart => {
                let (hz, level) = START[(at / 2.0) as usize % START.len()];
                square(&mut self.phase, hz) * level
            }
            Cue::Launch => {
                let level = curve(&[0.065, 0.06, 0.06, 0.04, 0.035, 0.014], x);
                self.noise.next(1800.0 - 1400.0 * x) * level
            }
            Cue::Blast => self.noise.next(420.0) * 0.09,
            Cue::TheEnd => {
                let level = curve(&[0.23, 0.23, 0.23, 0.23, 0.23, 0.23, 0.2, 0.13, 0.12, 0.05, 0.05], x);
                self.noise.next(420.0) * level
            }
            // Three short beeps.
            Cue::LowAmmo => {
                let tone = square(&mut self.phase, 675.0) * 0.04;
                if (at % 32.0) < 16.0 { tone } else { 0.0 }
            }
            Cue::Empty => square(&mut self.phase, 2600.0 - 1600.0 * x) * 0.09,
            Cue::Tally => square(&mut self.phase, 80.0) * 0.25,
            Cue::Coin => square(&mut self.phase, if x < 0.5 { 920.0 } else { 1240.0 }) * 0.1,
            Cue::BonusCity => {
                let notes = [523.2, 659.2, 784.0, 1046.5, 784.0, 1046.5];
                square(&mut self.phase, notes[((x * 6.0) as usize).min(5)]) * 0.1
            }
        })
    }
}

pub struct MissileAudio {
    pub muted: bool,
    /// Which of the two aircraft sounds to use while one is on screen.
    pub satellite: bool,
    voices: Vec<Voice>,
    flyer_sample: u32,
    flyer_phase: f32,
    smart_bomb_hum: bool,
    smart_phase: f32,
    smart_lfo: f32,
}

impl MissileAudio {
    pub fn new() -> Self {
        Self {
            muted: false,
            satellite: false,
            voices: Vec::new(),
            flyer_sample: 0,
            flyer_phase: 0.0,
            smart_bomb_hum: false,
            smart_phase: 0.0,
            smart_lfo: 0.0,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    /// Each sound has one voice; asking again restarts it, as on the arcade.
    fn start(&mut self, cue: Cue) {
        self.voices.retain(|v| v.cue != cue);
        self.voices.push(Voice { cue, sample: 0, phase: 0.0, noise: Noise::new(0x2_F6E1 + cue as u32) });
    }

    pub fn play_wave_start(&mut self) {
        self.start(Cue::WaveStart);
    }

    pub fn play_launch(&mut self) {
        self.start(Cue::Launch);
    }

    pub fn play_explosion(&mut self) {
        self.start(Cue::Blast);
    }

    pub fn play_city_hit(&mut self) {
        self.start(Cue::Blast);
    }

    pub fn play_the_end_blast(&mut self) {
        self.start(Cue::TheEnd);
    }

    pub fn play_low_ammo(&mut self) {
        self.start(Cue::LowAmmo);
    }

    pub fn play_empty(&mut self) {
        self.start(Cue::Empty);
    }

    pub fn play_tally_tick(&mut self) {
        self.start(Cue::Tally);
    }

    pub fn play_coin(&mut self) {
        self.start(Cue::Coin);
    }

    pub fn play_bonus_city(&mut self) {
        self.start(Cue::BonusCity);
    }

    pub fn set_smart_bomb_hum(&mut self, active: bool) {
        self.smart_bomb_hum = active;
    }

    fn flyer(&mut self) -> f32 {
        let at = self.flyer_sample as f32 / TICK;
        self.flyer_sample = self.flyer_sample.wrapping_add(1);
        if self.satellite {
            let note = (at / 2.0) as usize % (SATELLITE.len() * 3);
            let level = [0.09, 0.065, 0.035][note % 3];
            square(&mut self.flyer_phase, SATELLITE[note / 3][note % 3]) * level
        } else {
            square(&mut self.flyer_phase, BOMBER[(at / 3.0) as usize % BOMBER.len()]) * 0.12
        }
    }

    pub fn step_frame(&mut self, aircraft_active: bool) -> Vec<f32> {
        let mut out = vec![0.0_f32; SAMPLES_PER_FRAME];
        if !aircraft_active {
            self.flyer_sample = 0;
        }
        for s in &mut out {
            let mut val = 0.0;
            if aircraft_active {
                val += self.flyer();
            }
            if self.smart_bomb_hum {
                self.smart_lfo = (self.smart_lfo + 9.5 / RATE).fract();
                let hz = 640.0 + (self.smart_lfo * std::f32::consts::TAU).sin() * 190.0;
                val += square(&mut self.smart_phase, hz) * 0.06;
            }
            self.voices.retain_mut(|v| match v.next() {
                Some(x) => {
                    val += x;
                    true
                }
                None => false,
            });
            *s = val.clamp(-0.92, 0.92);
        }
        if self.muted {
            out.fill(0.0);
        }
        out
    }
}

impl Default for MissileAudio {
    fn default() -> Self {
        Self::new()
    }
}
