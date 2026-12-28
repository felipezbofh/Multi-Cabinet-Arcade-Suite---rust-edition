//! Pure Rust 44,100 Hz streaming audio mixer for The Simpsons arcade edition.
//! Decodes the embedded 15,625 Hz 4-bit IMA ADPCM Konami YM2151 BGM and K053260 PCM SFX/voices.

use super::assets_audio::{AUDIO_ADPCM_DATA, AUDIO_CLIPS, AUDIO_SAMPLE_RATE, NUM_AUDIO_CLIPS};

pub const OUTPUT_SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735; // 44,100 / 60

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
    let bytes = &AUDIO_ADPCM_DATA[meta.offset..meta.offset + meta.byte_len];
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
    // Remove any ADPCM DC bias so clips mix cleanly without pops
    if !out.is_empty() {
        let mean = out.iter().sum::<f32>() / (out.len() as f32);
        for s in &mut out {
            *s -= mean;
        }
    }
    out
}

#[derive(Clone)]
struct Voice {
    clip_id: usize,
    pos: f64,
    gain: f32,
    looping: bool,
    active: bool,
    lp: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            clip_id: 0,
            pos: 0.0,
            gain: 0.5,
            looping: false,
            active: false,
            lp: 0.0,
        }
    }
}

pub struct SoundEngine {
    decoded: Vec<Vec<f32>>,
    music: Voice,
    sfx: [Voice; 8],
    next_sfx: usize,
    current_music_id: Option<usize>,
}

impl SoundEngine {
    pub fn new() -> Self {
        let mut decoded = Vec::with_capacity(NUM_AUDIO_CLIPS);
        for id in 0..NUM_AUDIO_CLIPS {
            decoded.push(decode_clip(id));
        }
        Self {
            decoded,
            music: Voice::default(),
            sfx: std::array::from_fn(|_| Voice::default()),
            next_sfx: 0,
            current_music_id: None,
        }
    }

    pub fn play_music(&mut self, clip_id: usize, looping: bool) {
        if clip_id >= NUM_AUDIO_CLIPS {
            return;
        }
        if self.music.active && self.current_music_id == Some(clip_id) && self.music.looping == looping {
            return;
        }
        self.current_music_id = Some(clip_id);
        self.music = Voice {
            clip_id,
            pos: 0.0,
            gain: 0.36,
            looping,
            active: true,
            lp: 0.0,
        };
    }

    pub fn play_sfx(&mut self, clip_id: usize) {
        if clip_id >= NUM_AUDIO_CLIPS {
            return;
        }
        let slot = self.next_sfx % self.sfx.len();
        self.next_sfx = self.next_sfx.wrapping_add(1);
        self.sfx[slot] = Voice {
            clip_id,
            pos: 0.0,
            gain: 0.62,
            looping: false,
            active: true,
            lp: 0.0,
        };
    }

    pub fn stop_all(&mut self) {
        self.music.active = false;
        self.current_music_id = None;
        for v in &mut self.sfx {
            v.active = false;
        }
    }

    pub fn render_frame(&mut self, out: &mut Vec<f32>) {
        out.clear();
        out.resize(SAMPLES_PER_FRAME, 0.0);
        // All 23 embedded clips (BGM + K053260 voices/SFX) are encoded at 15,625 Hz
        let step = AUDIO_SAMPLE_RATE as f64 / OUTPUT_SAMPLE_RATE as f64;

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
                // Gentle 1-pole reconstruction filter (~7 kHz) to remove 15.6 kHz upsampling harshness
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
            *s = s.clamp(-0.95, 0.95);
        }
    }
}

impl Default for SoundEngine {
    fn default() -> Self {
        Self::new()
    }
}
