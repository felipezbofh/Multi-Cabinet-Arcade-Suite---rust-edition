#![allow(dead_code)]
//! Pure Rust 44,100 Hz streaming audio mixer for Konami Frogger (1981).
//! Decodes the embedded 15,625 Hz 4-bit IMA ADPCM AY-3-8910 BGM and SFX clips
//! with zero external ROM files required at build or runtime.

use super::assets_audio::{
    AUDIO_CLIPS, AUDIO_DATA, AUDIO_SAMPLE_RATE, NUM_AUDIO_CLIPS, SFX_CLEAR, SFX_COIN,
    SFX_EXTRA_LIFE, SFX_HOME, SFX_HOP, SFX_MUS_BGM1, SFX_MUS_BGM2, SFX_MUS_BGM3, SFX_MUS_INTRO,
    SFX_SPLASH, SFX_SQUASH, SFX_TIME_LOW,
};

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

const INDEX_TABLE: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

fn decode_clip(clip_id: usize) -> Vec<f32> {
    if clip_id >= NUM_AUDIO_CLIPS {
        return Vec::new();
    }
    let meta = AUDIO_CLIPS[clip_id];
    let bytes = &AUDIO_DATA[meta.offset..meta.offset + meta.byte_len];
    let mut out = Vec::with_capacity(meta.sample_count);
    let mut pred: i32 = 0;
    let mut idx: i32 = 0;

    for &b in bytes {
        for shift in [0u8, 4u8] {
            if out.len() >= meta.sample_count {
                break;
            }
            let code = ((b >> shift) & 0x0f) as usize;
            let step = STEP_TABLE[idx as usize];
            let mut diff = step >> 3;
            if (code & 4) != 0 {
                diff += step;
            }
            if (code & 2) != 0 {
                diff += step >> 1;
            }
            if (code & 1) != 0 {
                diff += step >> 2;
            }
            if (code & 8) != 0 {
                pred = (pred - diff).max(-32768);
            } else {
                pred = (pred + diff).min(32767);
            }
            idx = (idx + INDEX_TABLE[code]).clamp(0, 88);
            out.push(pred as f32 / 32768.0);
        }
    }
    if !out.is_empty() {
        let mean = out.iter().sum::<f32>() / (out.len() as f32);
        for s in &mut out {
            *s -= mean;
        }
    }
    out
}

#[derive(Clone, Default)]
struct Voice {
    clip_id: usize,
    pos: f64,
    gain: f32,
    looping: bool,
    active: bool,
    lp: f32,
}

pub struct FroggerAudio {
    pub muted: bool,
    decoded: Vec<Vec<f32>>,
    bgm: Voice,
    jingle: Voice,
    sfx: [Voice; 6],
    next_sfx: usize,
    bgm_variant: usize,
}

impl FroggerAudio {
    pub fn new() -> Self {
        let mut decoded = Vec::with_capacity(NUM_AUDIO_CLIPS);
        for id in 0..NUM_AUDIO_CLIPS {
            decoded.push(decode_clip(id));
        }
        Self {
            muted: false,
            decoded,
            bgm: Voice::default(),
            jingle: Voice::default(),
            sfx: std::array::from_fn(|_| Voice::default()),
            next_sfx: 0,
            bgm_variant: 0,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn stop_all(&mut self) {
        self.bgm.active = false;
        self.jingle.active = false;
        for v in &mut self.sfx {
            v.active = false;
        }
    }

    fn trigger_sfx(&mut self, clip_id: usize, gain: f32) {
        if clip_id >= NUM_AUDIO_CLIPS {
            return;
        }
        let slot = self.next_sfx % self.sfx.len();
        self.next_sfx = self.next_sfx.wrapping_add(1);
        self.sfx[slot] = Voice {
            clip_id,
            pos: 0.0,
            gain,
            looping: false,
            active: true,
            lp: 0.0,
        };
    }

    fn trigger_jingle(&mut self, clip_id: usize, gain: f32) {
        if clip_id >= NUM_AUDIO_CLIPS {
            return;
        }
        self.bgm.active = false;
        self.jingle = Voice {
            clip_id,
            pos: 0.0,
            gain,
            looping: false,
            active: true,
            lp: 0.0,
        };
    }

    pub fn cycle_bgm(&mut self) {
        self.bgm_variant = (self.bgm_variant + 1) % 3;
        self.bgm.active = false;
    }

    pub fn play_intro(&mut self) {
        self.trigger_jingle(SFX_MUS_INTRO, 0.50);
    }

    pub fn play_hop(&mut self) {
        self.trigger_sfx(SFX_HOP, 0.65);
    }

    pub fn play_home(&mut self) {
        self.cycle_bgm();
        self.trigger_jingle(SFX_HOME, 0.58);
    }

    pub fn play_stage_clear(&mut self) {
        self.cycle_bgm();
        self.trigger_jingle(SFX_CLEAR, 0.62);
    }

    pub fn play_bonus(&mut self) {
        self.trigger_sfx(SFX_EXTRA_LIFE, 0.65);
    }

    pub fn play_squash(&mut self) {
        self.bgm.active = false;
        self.jingle.active = false;
        self.trigger_sfx(SFX_SQUASH, 0.72);
    }

    pub fn play_splash(&mut self) {
        self.bgm.active = false;
        self.jingle.active = false;
        self.trigger_sfx(SFX_SPLASH, 0.72);
    }

    pub fn play_time_warning(&mut self) {
        self.trigger_sfx(SFX_TIME_LOW, 0.55);
    }

    pub fn play_coin(&mut self) {
        self.trigger_sfx(SFX_COIN, 0.62);
    }

    pub fn play_extra_life(&mut self) {
        self.trigger_sfx(SFX_EXTRA_LIFE, 0.68);
    }

    pub fn step_frame(&mut self, bgm_playing: bool, hurry: bool) -> Vec<f32> {
        let mut out = vec![0.0f32; SAMPLES_PER_FRAME];
        if self.muted {
            return out;
        }

        if bgm_playing && !self.jingle.active {
            let target_clip = match self.bgm_variant % 3 {
                0 => SFX_MUS_BGM1,
                1 => SFX_MUS_BGM2,
                _ => SFX_MUS_BGM3,
            };
            if !self.bgm.active || self.bgm.clip_id != target_clip {
                self.bgm = Voice {
                    clip_id: target_clip,
                    pos: 0.0,
                    gain: 0.36,
                    looping: true,
                    active: true,
                    lp: 0.0,
                };
            }
        } else if !bgm_playing {
            self.bgm.active = false;
        }

        let base_step = AUDIO_SAMPLE_RATE as f64 / SAMPLE_RATE as f64;
        let bgm_step = if hurry { base_step * 1.16 } else { base_step };

        let mix_voice = |v: &mut Voice, step: f64, decoded: &[Vec<f32>], buf: &mut [f32]| {
            if !v.active {
                return;
            }
            let src = &decoded[v.clip_id];
            if src.is_empty() {
                v.active = false;
                return;
            }
            let len = src.len();
            for sample in buf.iter_mut() {
                let idx = v.pos as usize;
                if idx >= len {
                    if v.looping {
                        v.pos %= len as f64;
                    } else {
                        v.active = false;
                        break;
                    }
                }
                let i0 = (v.pos as usize) % len;
                let i1 = (i0 + 1) % len;
                let frac = (v.pos - (v.pos as usize) as f64) as f32;
                let raw = src[i0] + (src[i1] - src[i0]) * frac;
                v.lp += 0.45 * (raw - v.lp);
                *sample += v.lp * v.gain;
                v.pos += step;
            }
        };

        mix_voice(&mut self.jingle, base_step, &self.decoded, &mut out);
        mix_voice(&mut self.bgm, bgm_step, &self.decoded, &mut out);
        for v in &mut self.sfx {
            mix_voice(v, base_step, &self.decoded, &mut out);
        }
        for s in out.iter_mut() {
            *s = s.clamp(-0.92, 0.92);
        }
        out
    }
}

impl Default for FroggerAudio {
    fn default() -> Self {
        Self::new()
    }
}
