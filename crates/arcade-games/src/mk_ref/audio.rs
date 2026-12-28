#![allow(dead_code, unused_imports, clippy::all)]
//! Standalone Mortal Kombat II DCS-decoded IMA ADPCM audio mixer.
//! Renders 44,100 Hz PCM (735 samples per 60 Hz frame) from the embedded static
//! audio bank in `assets_audio.rs` with zero external files or ROMs at runtime.

use crate::mk_ref::assets_audio::{AUDIO_ADPCM_DATA, AUDIO_CLIPS, AUDIO_SAMPLE_RATE};

pub const OUTPUT_SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = 735;

const IMA_INDEX_TABLE: [i32; 16] = [
    -1, -1, -1, -1, 2, 4, 6, 8,
    -1, -1, -1, -1, 2, 4, 6, 8,
];

const IMA_STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45,
    50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230,
    253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327,
    3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442,
    11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

#[derive(Clone, Debug)]
struct AdpcmVoice {
    active: bool,
    clip_id: usize,
    looping: bool,
    gain: f32,
    sample_pos: usize,
    total_samples: usize,
    data_offset: usize,
    predictor: i32,
    step_index: i32,
    cur_sample: f32,
    next_sample: f32,
    frac: f32,
}

impl Default for AdpcmVoice {
    fn default() -> Self {
        Self {
            active: false,
            clip_id: 0,
            looping: false,
            gain: 1.0,
            sample_pos: 0,
            total_samples: 0,
            data_offset: 0,
            predictor: 0,
            step_index: 0,
            cur_sample: 0.0,
            next_sample: 0.0,
            frac: 0.0,
        }
    }
}

impl AdpcmVoice {
    fn start(&mut self, clip_id: usize, gain: f32, force_loop: Option<bool>) {
        if clip_id >= AUDIO_CLIPS.len() {
            return;
        }
        let meta = AUDIO_CLIPS[clip_id];
        self.active = true;
        self.clip_id = clip_id;
        self.looping = force_loop.unwrap_or(meta.looping);
        self.gain = gain;
        self.sample_pos = 0;
        self.total_samples = meta.num_samples;
        self.data_offset = meta.offset;
        self.predictor = 0;
        self.step_index = 0;
        self.frac = 0.0;
        self.cur_sample = self.decode_next_raw();
        self.next_sample = self.decode_next_raw();
    }

    fn decode_next_raw(&mut self) -> f32 {
        if self.sample_pos >= self.total_samples {
            if self.looping && self.total_samples > 0 {
                self.sample_pos = 0;
                self.predictor = 0;
                self.step_index = 0;
            } else {
                self.active = false;
                return 0.0;
            }
        }
        let byte_idx = self.data_offset + (self.sample_pos >> 1);
        let nibble = if byte_idx < AUDIO_ADPCM_DATA.len() {
            let b = AUDIO_ADPCM_DATA[byte_idx];
            if (self.sample_pos & 1) == 0 {
                b & 0x0f
            } else {
                (b >> 4) & 0x0f
            }
        } else {
            0
        };
        self.sample_pos += 1;

        let step = IMA_STEP_TABLE[self.step_index as usize];
        let mut vpdiff = step >> 3;
        if (nibble & 4) != 0 {
            vpdiff += step;
        }
        if (nibble & 2) != 0 {
            vpdiff += step >> 1;
        }
        if (nibble & 1) != 0 {
            vpdiff += step >> 2;
        }
        if (nibble & 8) != 0 {
            self.predictor -= vpdiff;
        } else {
            self.predictor += vpdiff;
        }
        self.predictor = self.predictor.clamp(-32768, 32767);
        self.step_index = (self.step_index + IMA_INDEX_TABLE[nibble as usize]).clamp(0, 88);
        self.predictor as f32 / 32768.0
    }

    fn next_44k(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let out = self.cur_sample + (self.next_sample - self.cur_sample) * self.frac;
        let step_ratio = AUDIO_SAMPLE_RATE as f32 / OUTPUT_SAMPLE_RATE as f32;
        self.frac += step_ratio;
        while self.frac >= 1.0 {
            self.frac -= 1.0;
            self.cur_sample = self.next_sample;
            self.next_sample = self.decode_next_raw();
            if !self.active {
                break;
            }
        }
        out * self.gain
    }
}

pub struct SoundEngine {
    music: AdpcmVoice,
    announcer: AdpcmVoice,
    sfx: [AdpcmVoice; 6],
    next_sfx: usize,
    pub current_music_clip: Option<usize>,
}

impl SoundEngine {
    pub fn new() -> Self {
        Self {
            music: AdpcmVoice::default(),
            announcer: AdpcmVoice::default(),
            sfx: std::array::from_fn(|_| AdpcmVoice::default()),
            next_sfx: 0,
            current_music_clip: None,
        }
    }

    pub fn stop_all(&mut self) {
        self.music.active = false;
        self.announcer.active = false;
        for v in &mut self.sfx {
            v.active = false;
        }
        self.current_music_clip = None;
    }

    pub fn play_music(&mut self, clip_id: usize, looping: bool) {
        if self.current_music_clip == Some(clip_id) && self.music.active {
            return;
        }
        self.music.start(clip_id, 0.36, Some(looping));
        self.current_music_clip = Some(clip_id);
    }

    pub fn stop_music(&mut self) {
        self.music.active = false;
        self.current_music_clip = None;
    }

    pub fn play_announcer(&mut self, clip_id: usize) {
        self.announcer.start(clip_id, 0.85, Some(false));
    }

    pub fn play_sfx(&mut self, clip_id: usize) {
        self.play_sfx_gain(clip_id, 0.72);
    }

    pub fn play_sfx_gain(&mut self, clip_id: usize, gain: f32) {
        // Prefer an idle slot first
        for v in &mut self.sfx {
            if !v.active {
                v.start(clip_id, gain, Some(false));
                return;
            }
        }
        let idx = self.next_sfx % self.sfx.len();
        self.next_sfx = (self.next_sfx + 1) % self.sfx.len();
        self.sfx[idx].start(clip_id, gain, Some(false));
    }

    pub fn render_frame(&mut self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(SAMPLES_PER_FRAME);
        for _ in 0..SAMPLES_PER_FRAME {
            let mut mix = self.music.next_44k() + self.announcer.next_44k();
            for v in &mut self.sfx {
                mix += v.next_44k();
            }
            // Soft tanh limiter for punchy arcade headroom without digital clipping
            let limited = (mix * 0.85).tanh();
            out.push(limited);
        }
    }
}

impl Default for SoundEngine {
    fn default() -> Self {
        Self::new()
    }
}
