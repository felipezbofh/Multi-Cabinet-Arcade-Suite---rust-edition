//! Native 44,100 Hz (735 samples/frame @ 60 Hz) Donkey Kong Jr. arcade audio engine.
//! Combines real 4-bit IMA ADPCM clips (11,025 Hz -> 44,100 Hz, 4:1 linear interpolation)
//! captured offline from dkongjr.zip with low-latency arcade synth SFX.
//! Zero external files are read at runtime.

use super::audio_clips::{CLIP_INTRO, CLIP_STAGE_BGM, CLIP_START_FANFARE};

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735

const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX_TABLE: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

fn decode_ima_adpcm(data: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(data.len() * 2);
    let mut pred: i32 = 0;
    let mut idx: i32 = 0;
    for &byte in data {
        for shift in [0u8, 4u8] {
            let code = ((byte >> shift) & 0x0F) as usize;
            let step = STEP_TABLE[idx as usize];
            let mut delta = step >> 3;
            if (code & 4) != 0 {
                delta += step;
            }
            if (code & 2) != 0 {
                delta += step >> 1;
            }
            if (code & 1) != 0 {
                delta += step >> 2;
            }
            if (code & 8) != 0 {
                pred = (pred - delta).max(-32768);
            } else {
                pred = (pred + delta).min(32767);
            }
            idx = (idx + INDEX_TABLE[code]).clamp(0, 88);
            out.push(pred as f32 / 32768.0);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicKind {
    None,
    StageBgm,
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

struct ClipPlayer {
    active: bool,
    looping: bool,
    clip_id: u8, // 0=intro, 1=fanfare, 2=bgm, 3=jump, 4=walk
    pos: usize,  // position in 44.1kHz output samples (4x upsampled from 11.025kHz)
    gain: f32,
}

impl Default for ClipPlayer {
    fn default() -> Self {
        Self {
            active: false,
            looping: false,
            clip_id: 0,
            pos: 0,
            gain: 0.0,
        }
    }
}

struct ToneVoice {
    active: bool,
    phase: f32,
    freq: f32,
    end_freq: f32,
    env: f32,
    decay: f32,
    gain: f32,
}

impl Default for ToneVoice {
    fn default() -> Self {
        Self {
            active: false,
            phase: 0.0,
            freq: 0.0,
            end_freq: 0.0,
            env: 0.0,
            decay: 0.999,
            gain: 0.0,
        }
    }
}

struct MelSeq {
    active: bool,
    notes: [(f32, u32); 16],
    count: usize,
    idx: usize,
    timer: u32,
    phase: f32,
    gain: f32,
}

impl Default for MelSeq {
    fn default() -> Self {
        Self {
            active: false,
            notes: [(0.0, 0); 16],
            count: 0,
            idx: 0,
            timer: 0,
            phase: 0.0,
            gain: 0.0,
        }
    }
}

pub struct DkongJrAudio {
    clips: [Vec<f32>; 3],
    music: MusicKind,
    bgm_player: ClipPlayer,
    sfx_player: ClipPlayer,
    sfx: ToneVoice,
    step: ToneVoice,
    mel: MelSeq,
    step_toggle: bool,
}

impl Default for DkongJrAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl DkongJrAudio {
    pub fn new() -> Self {
        Self {
            clips: [
                decode_ima_adpcm(CLIP_INTRO),
                decode_ima_adpcm(CLIP_START_FANFARE),
                decode_ima_adpcm(CLIP_STAGE_BGM),
            ],
            music: MusicKind::None,
            bgm_player: ClipPlayer::default(),
            sfx_player: ClipPlayer::default(),
            sfx: ToneVoice::default(),
            step: ToneVoice::default(),
            mel: MelSeq::default(),
            step_toggle: false,
        }
    }

    pub fn stop_all(&mut self) {
        self.music = MusicKind::None;
        self.bgm_player.active = false;
        self.sfx_player.active = false;
        self.sfx.active = false;
        self.step.active = false;
        self.mel.active = false;
    }

    pub fn set_music(&mut self, kind: MusicKind) {
        if self.music != kind {
            self.music = kind;
            if kind == MusicKind::StageBgm {
                self.bgm_player = ClipPlayer {
                    active: true,
                    looping: true,
                    clip_id: 2,
                    pos: 0,
                    gain: 0.55,
                };
            } else {
                self.bgm_player.active = false;
            }
        }
    }

    fn start_melody(&mut self, seq: &[(f32, u32)], gain: f32) {
        let mut notes = [(0.0, 0); 16];
        let count = seq.len().min(16);
        notes[..count].copy_from_slice(&seq[..count]);
        self.mel = MelSeq {
            active: count > 0,
            notes,
            count,
            idx: 0,
            timer: if count > 0 { notes[0].1 } else { 0 },
            phase: 0.0,
            gain,
        };
    }

    pub fn play_sfx(&mut self, kind: SfxKind) {
        let ms = |m: u32| (SAMPLE_RATE * m) / 1000;
        match kind {
            SfxKind::IntroCage => {
                self.sfx_player = ClipPlayer {
                    active: true,
                    looping: false,
                    clip_id: 0,
                    pos: 0,
                    gain: 0.78,
                };
            }
            SfxKind::Jump => {
                // Iconic Donkey Kong Jr. rising springy jump sweep (clean, no BGM doubling)
                self.sfx = ToneVoice {
                    active: true,
                    phase: 0.0,
                    freq: 290.0,
                    end_freq: 760.0,
                    env: 1.0,
                    decay: 0.99945,
                    gain: 0.24,
                };
            }
            SfxKind::Step => {
                // Authentic alternating crisp wooden/jungle footstep tick
                self.step_toggle = !self.step_toggle;
                let f0 = if self.step_toggle { 185.0 } else { 225.0 };
                self.step = ToneVoice {
                    active: true,
                    phase: 0.0,
                    freq: f0,
                    end_freq: 95.0,
                    env: 1.0,
                    decay: 0.9978,
                    gain: 0.16,
                };
            }
            SfxKind::StageClear => {
                self.sfx_player = ClipPlayer {
                    active: true,
                    looping: false,
                    clip_id: 1,
                    pos: 0,
                    gain: 0.78,
                };
            }
            SfxKind::Coin => self.start_melody(&[(987.77, ms(70)), (1318.51, ms(170))], 0.24),
            SfxKind::VineClimb => {
                self.sfx = ToneVoice {
                    active: true,
                    phase: 0.0,
                    freq: 360.0,
                    end_freq: 220.0,
                    env: 1.0,
                    decay: 0.9986,
                    gain: 0.16,
                };
            }
            SfxKind::SpringBounce => {
                self.sfx = ToneVoice {
                    active: true,
                    phase: 0.0,
                    freq: 190.0,
                    end_freq: 860.0,
                    env: 1.0,
                    decay: 0.9993,
                    gain: 0.28,
                };
            }
            SfxKind::FruitDrop => {
                self.sfx = ToneVoice {
                    active: true,
                    phase: 0.0,
                    freq: 780.0,
                    end_freq: 260.0,
                    env: 1.0,
                    decay: 0.9991,
                    gain: 0.25,
                };
            }
            SfxKind::FruitCrush => self.start_melody(
                &[
                    (523.25, ms(55)),
                    (659.25, ms(55)),
                    (783.99, ms(55)),
                    (1046.50, ms(110)),
                ],
                0.24,
            ),
            SfxKind::KeyLock => self.start_melody(
                &[(659.25, ms(70)), (880.00, ms(70)), (1046.50, ms(130))],
                0.24,
            ),
            SfxKind::VictoryRescue => self.start_melody(
                &[
                    (523.25, ms(100)),
                    (659.25, ms(100)),
                    (783.99, ms(100)),
                    (1046.50, ms(180)),
                    (783.99, ms(100)),
                    (1046.50, ms(280)),
                ],
                0.25,
            ),
            SfxKind::Death => self.start_melody(
                &[
                    (523.25, ms(90)),
                    (466.16, ms(90)),
                    (415.30, ms(90)),
                    (349.23, ms(110)),
                    (293.66, ms(120)),
                    (220.00, ms(240)),
                ],
                0.26,
            ),
            SfxKind::ExtraLife => self.start_melody(
                &[
                    (659.25, ms(80)),
                    (783.99, ms(80)),
                    (1318.51, ms(80)),
                    (1046.50, ms(80)),
                    (1174.66, ms(80)),
                    (1567.98, ms(180)),
                ],
                0.25,
            ),
        }
    }

    #[inline]
    fn sample_clip(clips: &[Vec<f32>; 3], p: &mut ClipPlayer) -> f32 {
        if !p.active {
            return 0.0;
        }
        let data = &clips[p.clip_id as usize];
        if data.is_empty() {
            p.active = false;
            return 0.0;
        }
        // Exact 2:1 upsampling from 22,050 Hz -> 44,100 Hz
        let max_pos = data.len() * 2;
        if p.pos >= max_pos {
            if p.looping {
                p.pos = 0;
            } else {
                p.active = false;
                return 0.0;
            }
        }
        let i0 = p.pos >> 1;
        let frac = (p.pos & 1) as f32 * 0.5;
        let a = data[i0];
        let b = if i0 + 1 < data.len() {
            data[i0 + 1]
        } else if p.looping {
            data[0]
        } else {
            a
        };
        p.pos += 1;
        (a + (b - a) * frac) * p.gain
    }

    #[inline]
    fn step_voice(v: &mut ToneVoice, sr: f32) -> f32 {
        if !v.active {
            return 0.0;
        }
        let cur = v.end_freq + (v.freq - v.end_freq) * v.env;
        v.phase = (v.phase + cur / sr) % 1.0;
        // Authentic Nintendo 25% pulse duty (warmer, punchier arcade timbre)
        let sq = if v.phase < 0.25 { 1.0 } else { -0.45 };
        let out = sq * v.env * v.gain;
        v.env *= v.decay;
        if v.env < 0.006 {
            v.active = false;
        }
        out
    }

    pub fn step_frame_audio(&mut self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(SAMPLES_PER_FRAME);
        let sr = SAMPLE_RATE as f32;

        for _ in 0..SAMPLES_PER_FRAME {
            let mut mix = 0.0f32;
            mix += Self::sample_clip(&self.clips, &mut self.bgm_player);
            mix += Self::sample_clip(&self.clips, &mut self.sfx_player);
            if self.mel.active {
                let (freq, _) = self.mel.notes[self.mel.idx];
                if freq > 0.0 {
                    self.mel.phase = (self.mel.phase + freq / sr) % 1.0;
                    let sq = if self.mel.phase < 0.25 { 1.0 } else { -0.45 };
                    let gate = if self.mel.timer > 220 { 1.0 } else { 0.25 };
                    mix += sq * self.mel.gain * gate;
                }
                if self.mel.timer > 1 {
                    self.mel.timer -= 1;
                } else {
                    self.mel.idx += 1;
                    if self.mel.idx >= self.mel.count {
                        self.mel.active = false;
                    } else {
                        self.mel.timer = self.mel.notes[self.mel.idx].1;
                    }
                }
            }
            mix += Self::step_voice(&mut self.sfx, sr);
            mix += Self::step_voice(&mut self.step, sr);
            out.push((mix * 0.90).tanh().clamp(-1.0, 1.0));
        }
    }
}
