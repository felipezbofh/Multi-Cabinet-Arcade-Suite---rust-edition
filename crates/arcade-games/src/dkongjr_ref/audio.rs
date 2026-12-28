//! Synthesized Donkey Kong Jr. sound.
//!
//! Melodies, pitch contours and durations were transcribed by ear and spectrum from
//! recordings of the arcade machine; every sample is generated here at run time.

pub const SAMPLE_RATE: u32 = 44_100;
/// One video frame at the arcade's 60.606 Hz refresh.
pub const SAMPLES_PER_FRAME: usize = 728;
const DT: f32 = 1.0 / SAMPLE_RATE as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicKind {
    None,
    Vines,
    Spring,
    Hideout,
    Chains,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Coin,
    IntroCage,
    Step,
    VineClimb,
    Jump,
    SpringBounce,
    FruitDrop,
    FruitCrush,
    KeyLock,
    StageClear,
    VictoryRescue,
    Death,
    ExtraLife,
}

/// `(MIDI note or 0 for a rest, length in video frames)`.
type Tune = &'static [(u8, u16)];

const INTRO: Tune = &[
    (55, 6), (53, 6), (55, 71), (53, 6), (51, 5), (50, 7), (48, 5), (47, 25), (48, 48), (0, 22),
    (55, 7), (53, 6), (55, 71), (50, 8), (51, 8), (47, 8), (48, 70), (0, 26), (48, 9), (0, 26),
    (56, 12), (59, 12), (62, 8),
];
const CLEAR: Tune = &[
    (65, 20), (71, 4), (70, 7), (71, 5), (70, 8), (71, 3), (70, 8), (71, 5), (70, 7), (71, 24),
];
const RESCUE: Tune = &[
    (62, 12), (78, 12), (57, 11), (84, 13), (52, 11), (79, 14), (83, 10), (85, 14), (59, 6),
    (84, 5), (86, 7), (82, 5), (56, 6), (81, 6), (82, 6), (79, 6), (53, 6), (77, 6), (79, 6),
    (75, 6), (49, 6), (74, 5), (75, 7), (72, 6), (46, 12), (48, 12), (50, 12), (53, 24),
    (55, 11), (58, 11), (60, 13), (58, 13),
];
const EXTRA: Tune = &[(72, 5), (76, 5), (79, 5), (84, 10), (79, 5), (84, 16)];
const COIN: Tune = &[(83, 4), (88, 12)];
const KEY_LOCK: Tune = &[(70, 3), (58, 16), (74, 3), (63, 7), (74, 4), (63, 7), (74, 8), (65, 8)];

/// Looping stage music: loop length in frames, then `(start frame, note)`.
type Loop = (f32, &'static [(u16, u8)]);

const VINES: Loop = (253.5, &[
    (0, 51), (16, 48), (31, 46), (47, 48), (55, 51), (71, 51), (87, 48), (95, 46), (111, 48),
    (126, 53), (142, 50), (158, 48), (174, 50), (182, 53), (198, 53), (214, 50), (222, 48),
    (237, 50),
]);
const CHAINS: Loop = (338.0, &[
    (0, 51), (11, 51), (32, 46), (43, 51), (53, 51), (74, 46), (85, 51), (95, 51), (117, 46),
    (127, 51), (138, 50), (148, 51), (159, 52), (169, 53), (180, 53), (201, 48), (212, 53),
    (222, 53), (243, 48), (254, 53), (264, 53), (286, 48), (296, 53), (307, 52), (317, 53),
    (328, 54),
]);
/// Crackle of the live wires.
const HIDEOUT: Loop = (103.0, &[
    (0, 90), (11, 89), (19, 65), (23, 85), (31, 90), (44, 90), (55, 90), (67, 90), (75, 77),
    (79, 90),
]);
/// The springboard stage has only a slow mechanical pulse.
const SPRING: Loop = (120.0, &[(0, 58), (5, 67), (14, 74), (17, 63)]);

#[derive(Clone, Copy, PartialEq)]
enum Fx {
    Step,
    Jump,
    Spring,
    Drop,
    Crush,
    Death,
}

impl Fx {
    fn seconds(self) -> f32 {
        match self {
            Fx::Step => 0.08,
            Fx::Jump => 0.8,
            Fx::Spring => 0.85,
            Fx::Drop => 0.33,
            Fx::Crush => 0.65,
            Fx::Death => 2.1,
        }
    }
}

pub struct DkongJrAudio {
    music: MusicKind,
    music_frame: f32,
    jingle: Option<(Tune, usize, u16)>,
    fx: Option<(Fx, f32)>,
    music_phase: f32,
    music_note: (u8, f32),
    jingle_phase: f32,
    fx_phase: f32,
    lfsr: u32,
}

impl Default for DkongJrAudio {
    fn default() -> Self {
        Self::new()
    }
}

fn hz(note: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(note) - 69.0) / 12.0)
}

/// The arcade's tone: mostly square with a softened edge.
fn voice(phase: f32) -> f32 {
    let s = (phase.fract() * std::f32::consts::TAU).sin();
    (s * 2.5).clamp(-1.0, 1.0)
}

impl DkongJrAudio {
    pub fn new() -> Self {
        Self {
            music: MusicKind::None,
            music_frame: 0.0,
            jingle: None,
            fx: None,
            music_phase: 0.0,
            music_note: (0, 0.0),
            jingle_phase: 0.0,
            fx_phase: 0.0,
            lfsr: 0x1ACE1,
        }
    }

    pub fn stop_all(&mut self) {
        self.music = MusicKind::None;
        self.jingle = None;
        self.fx = None;
        self.music_note = (0, 0.0);
    }

    pub fn set_music(&mut self, kind: MusicKind) {
        if self.music != kind {
            self.music = kind;
            self.music_frame = 0.0;
            self.music_note = (0, 0.0);
        }
    }

    pub fn play_sfx(&mut self, kind: SfxKind) {
        let tune = |t: Tune| Some((t, 0, 0));
        match kind {
            SfxKind::Coin => self.jingle = tune(COIN),
            SfxKind::IntroCage => self.jingle = tune(INTRO),
            SfxKind::StageClear => self.jingle = tune(CLEAR),
            SfxKind::VictoryRescue => self.jingle = tune(RESCUE),
            SfxKind::ExtraLife => self.jingle = tune(EXTRA),
            SfxKind::KeyLock => self.jingle = tune(KEY_LOCK),
            SfxKind::Step | SfxKind::VineClimb => self.start(Fx::Step),
            SfxKind::Jump => self.start(Fx::Jump),
            SfxKind::SpringBounce => self.start(Fx::Spring),
            SfxKind::FruitDrop => self.start(Fx::Drop),
            SfxKind::FruitCrush => self.start(Fx::Crush),
            SfxKind::Death => self.start(Fx::Death),
        }
    }

    fn start(&mut self, fx: Fx) {
        // A footstep never cuts off a longer effect.
        if fx == Fx::Step && self.fx.is_some_and(|(cur, _)| cur != Fx::Step) {
            return;
        }
        self.fx = Some((fx, 0.0));
        self.fx_phase = 0.0;
    }

    fn noise(&mut self) -> f32 {
        let bit = (self.lfsr ^ (self.lfsr >> 3)) & 1;
        self.lfsr = (self.lfsr >> 1) | (bit << 16);
        if bit == 1 { 1.0 } else { -1.0 }
    }

    fn render_fx(&mut self) -> f32 {
        let Some((fx, t)) = self.fx else { return 0.0 };
        self.fx = (t + DT < fx.seconds()).then_some((fx, t + DT));
        let (freq, amp) = match fx {
            Fx::Step => (2330.0, 0.09),
            // A buzzy whoop that settles around 600 Hz.
            Fx::Jump => (550.0 + 90.0 * (t * 38.0).sin(), 0.32 * (-t * 3.5).exp()),
            // Exponential rise, about three and a half octaves.
            Fx::Spring => (128.0 * 2f32.powf(t / 0.83 * 3.5), 0.13),
            Fx::Drop => (1933.0 * 2f32.powf(-t / 0.33 * 1.66), 0.12),
            Fx::Crush => (250.0 - 200.0 * t, 0.5 * (-t * 5.0).exp()),
            // Four-note figure falling a little on every repeat.
            Fx::Death => {
                let step = (t / 0.033) as usize;
                let base = [820.0, 1195.0, 1042.0, 703.0][step % 4];
                (base * 0.954f32.powi((step / 4) as i32 * 2), if t < 1.9 { 0.17 } else { 0.08 })
            }
        };
        self.fx_phase += freq.max(20.0) * DT;
        let mut s = voice(self.fx_phase);
        if fx == Fx::Crush {
            s = 0.5 * s + 0.5 * self.noise();
        }
        s * amp * 0.55
    }

    pub fn step_frame_audio(&mut self, out: &mut [f32]) {
        // Jingle position.
        let mut jingle_note = 0;
        if let Some((tune, i, left)) = &mut self.jingle {
            if *left == 0 {
                if *i < tune.len() {
                    *left = tune[*i].1;
                    *i += 1;
                }
            }
            if *left == 0 {
                self.jingle = None;
            } else {
                jingle_note = tune[*i - 1].0;
                *left -= 1;
            }
        }
        // Music position: jingles mute the loop.
        let song = match self.music {
            MusicKind::None => None,
            MusicKind::Vines => Some(VINES),
            MusicKind::Spring => Some(SPRING),
            MusicKind::Hideout => Some(HIDEOUT),
            MusicKind::Chains => Some(CHAINS),
        };
        if let Some((len, notes)) = song {
            let at = self.music_frame;
            if let Some(&(_, n)) = notes.iter().find(|&&(f, _)| f32::from(f) >= at && f32::from(f) < at + 1.0) {
                self.music_note = (n, 0.0);
            }
            self.music_frame += 1.0;
            if self.music_frame >= len {
                self.music_frame -= len;
            }
        }

        for s in out.iter_mut() {
            let mut v = self.render_fx();
            if jingle_note != 0 {
                self.jingle_phase += hz(jingle_note) * DT;
                v += 0.085 * voice(self.jingle_phase);
            }
            let (note, age) = self.music_note;
            if note != 0 && age < 0.09 && self.jingle.is_none() {
                self.music_phase += hz(note) * DT;
                v += 0.095 * voice(self.music_phase) * (1.0 - age / 0.09);
                self.music_note.1 += DT;
            }
            *s = v.clamp(-1.0, 1.0);
        }
    }
}
