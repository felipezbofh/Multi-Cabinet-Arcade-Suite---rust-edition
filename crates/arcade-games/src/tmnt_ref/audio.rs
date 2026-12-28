#![allow(dead_code)]
//! Pure Rust 44,100 Hz streaming audio mixer for Teenage Mutant Ninja Turtles (1989).
//! Decodes the embedded 15,625 Hz 4-bit IMA ADPCM Konami YM2151 + K007232 + uPD7759
//! BGM, SFX, and voice clips with zero external ROM files at build or runtime.

use super::assets_audio::{
    AUDIO_CLIPS, AUDIO_DATA, AUDIO_SAMPLE_RATE, NUM_AUDIO_CLIPS, SFX_COIN, SFX_EXPLOSION,
    SFX_HIT_HEAVY, SFX_HIT_LIGHT, SFX_HURT, SFX_JUMP, SFX_MUS_BOSS, SFX_MUS_CLEAR, SFX_MUS_STAGE1,
    SFX_MUS_STAGE2, SFX_MUS_STAGE3, SFX_MUS_THEME, SFX_PIZZA, SFX_START, SFX_SWING, SFX_VOX_ATTACK,
    SFX_VOX_COWABUNGA, SFX_VOX_FIRE,
};

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicTrack {
    None,
    CharacterSelect,
    StageAction,
    Stage2Action,
    Stage3Action,
    BossBattle,
}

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

pub struct TmntAudio {
    pub muted: bool,
    decoded: Vec<Vec<f32>>,
    music: Voice,
    sfx: [Voice; 8],
    next_sfx: usize,
    track: MusicTrack,
}

impl Default for TmntAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl TmntAudio {
    pub fn new() -> Self {
        let mut decoded = Vec::with_capacity(NUM_AUDIO_CLIPS);
        for id in 0..NUM_AUDIO_CLIPS {
            decoded.push(decode_clip(id));
        }
        Self {
            muted: false,
            decoded,
            music: Voice::default(),
            sfx: std::array::from_fn(|_| Voice::default()),
            next_sfx: 0,
            track: MusicTrack::None,
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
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

    pub fn set_music(&mut self, track: MusicTrack) {
        if self.track == track && (track == MusicTrack::None || self.music.active) {
            return;
        }
        self.track = track;
        let clip = match track {
            MusicTrack::None => {
                self.music.active = false;
                return;
            }
            MusicTrack::CharacterSelect => SFX_MUS_THEME,
            MusicTrack::StageAction => SFX_MUS_STAGE1,
            MusicTrack::Stage2Action => SFX_MUS_STAGE2,
            MusicTrack::Stage3Action => SFX_MUS_STAGE3,
            MusicTrack::BossBattle => SFX_MUS_BOSS,
        };
        self.music = Voice {
            clip_id: clip,
            pos: 0.0,
            gain: 0.42,
            looping: true,
            active: true,
            lp: 0.0,
        };
    }

    pub fn play_coin(&mut self) {
        self.trigger_sfx(SFX_COIN, 0.65);
    }

    pub fn play_start(&mut self) {
        self.trigger_sfx(SFX_START, 0.65);
    }

    pub fn play_cowabunga(&mut self) {
        self.trigger_sfx(SFX_VOX_COWABUNGA, 0.72);
    }

    pub fn play_attack_voice(&mut self) {
        self.trigger_sfx(SFX_VOX_ATTACK, 0.68);
    }

    pub fn play_fire_voice(&mut self) {
        self.trigger_sfx(SFX_VOX_FIRE, 0.68);
    }

    pub fn play_weapon_whoosh(&mut self) {
        self.trigger_sfx(SFX_SWING, 0.55);
    }

    pub fn play_jump(&mut self) {
        self.trigger_sfx(SFX_JUMP, 0.55);
    }

    pub fn play_hit_thwack(&mut self) {
        self.trigger_sfx(SFX_HIT_LIGHT, 0.68);
    }

    pub fn play_special_slash(&mut self) {
        self.trigger_sfx(SFX_HIT_HEAVY, 0.72);
    }

    pub fn play_shell_shock(&mut self) {
        self.trigger_sfx(SFX_HURT, 0.68);
    }

    pub fn play_explosion(&mut self) {
        self.trigger_sfx(SFX_EXPLOSION, 0.72);
    }

    pub fn play_pizza_pickup(&mut self) {
        self.trigger_sfx(SFX_PIZZA, 0.68);
    }

    pub fn play_stage_clear(&mut self) {
        self.music.active = false;
        self.track = MusicTrack::None;
        self.trigger_sfx(SFX_MUS_CLEAR, 0.65);
    }

    pub fn render_frame(&mut self, out: &mut [f32; SAMPLES_PER_FRAME]) {
        out.fill(0.0);
        if self.muted {
            return;
        }
        let step = AUDIO_SAMPLE_RATE as f64 / SAMPLE_RATE as f64;

        let mix_voice = |v: &mut Voice, decoded: &[Vec<f32>], buf: &mut [f32]| {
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

        mix_voice(&mut self.music, &self.decoded, out);
        for v in &mut self.sfx {
            mix_voice(v, &self.decoded, out);
        }
        for s in out.iter_mut() {
            *s = s.clamp(-0.92, 0.92);
        }
    }

    pub fn step_frame(&mut self) -> [f32; SAMPLES_PER_FRAME] {
        let mut buf = [0.0f32; SAMPLES_PER_FRAME];
        self.render_frame(&mut buf);
        buf
    }
}
