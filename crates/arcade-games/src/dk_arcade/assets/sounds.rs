use crate::dk_arcade::backend::Audio;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum SoundId {
    Boot = 0,
    Countdown,
    Death,
    Fall,
    HowHigh,
    Intro,
    Jump,
    Music1,
    Music2,
    MusicHammer,
    OilLight,
    Run,
    Score,
    Smash,
    SpringBounce,
    SpringFall,
    Win1,
    Win2,
    LevelWin,
    Count,
}

impl SoundId {
    pub const COUNT: usize = Self::Count as usize;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Boot,
        Self::Countdown,
        Self::Death,
        Self::Fall,
        Self::HowHigh,
        Self::Intro,
        Self::Jump,
        Self::Music1,
        Self::Music2,
        Self::MusicHammer,
        Self::OilLight,
        Self::Run,
        Self::Score,
        Self::Smash,
        Self::SpringBounce,
        Self::SpringFall,
        Self::Win1,
        Self::Win2,
        Self::LevelWin,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SoundPlayId(pub u64);

struct DecodedWav {
    sample_rate: u32,
    samples: Vec<f32>,
}

fn wav_bytes(id: SoundId) -> &'static [u8] {
    match id {
        SoundId::Boot => include_bytes!("../sounds/boot.wav"),
        SoundId::Countdown => include_bytes!("../sounds/countdown.wav"),
        SoundId::Death => include_bytes!("../sounds/death.wav"),
        SoundId::Fall => include_bytes!("../sounds/fall.wav"),
        SoundId::HowHigh => include_bytes!("../sounds/how_high.wav"),
        SoundId::Intro => include_bytes!("../sounds/intro.wav"),
        SoundId::Jump => include_bytes!("../sounds/jump.wav"),
        SoundId::Music1 => include_bytes!("../sounds/music_1.wav"),
        SoundId::Music2 => include_bytes!("../sounds/music_2.wav"),
        SoundId::MusicHammer => include_bytes!("../sounds/music_hammer.wav"),
        SoundId::OilLight => include_bytes!("../sounds/oil_light.wav"),
        SoundId::Run => include_bytes!("../sounds/run.wav"),
        SoundId::Score => include_bytes!("../sounds/score.wav"),
        SoundId::Smash => include_bytes!("../sounds/smash.wav"),
        SoundId::SpringBounce => include_bytes!("../sounds/spring_bounce.wav"),
        SoundId::SpringFall => include_bytes!("../sounds/spring_fall.wav"),
        SoundId::Win1 => include_bytes!("../sounds/win_1.wav"),
        SoundId::Win2 => include_bytes!("../sounds/win_2.wav"),
        SoundId::LevelWin => include_bytes!("../sounds/win_level.wav"),
        SoundId::Count => &[],
    }
}

fn decode_pcm_wav(raw: &[u8]) -> DecodedWav {
    if raw.len() < 44 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
        return DecodedWav {
            sample_rate: 44_100,
            samples: Vec::new(),
        };
    }

    let mut pos = 12usize;
    let mut sample_rate = 44_100u32;
    let mut channels = 1u16;
    let mut bits_per_sample = 16u16;
    let mut samples = Vec::new();

    while pos + 8 <= raw.len() {
        let cid = &raw[pos..pos + 4];
        let clen = u32::from_le_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]])
            as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(clen).min(raw.len());
        let payload = &raw[payload_start..payload_end];

        if cid == b"fmt " && payload.len() >= 16 {
            channels = u16::from_le_bytes([payload[2], payload[3]]).max(1);
            sample_rate = u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]])
                .max(8_000);
            bits_per_sample = u16::from_le_bytes([payload[14], payload[15]]);
        } else if cid == b"data" && bits_per_sample == 16 {
            let stride = (channels as usize) * 2;
            let frame_count = payload.len() / stride;
            samples.reserve(frame_count);
            for frame in payload.chunks_exact(stride) {
                let mut sum = 0.0f32;
                for ch in 0..channels as usize {
                    let s = i16::from_le_bytes([frame[ch * 2], frame[ch * 2 + 1]]) as f32;
                    sum += s / 32_768.0;
                }
                samples.push(sum / (channels as f32));
            }
        }

        pos = payload_start.saturating_add(clen + (clen & 1));
    }

    DecodedWav {
        sample_rate,
        samples,
    }
}

struct ActiveVoice {
    id: SoundPlayId,
    snd: SoundId,
    phase: f64,
    speed: f32,
    looped: bool,
    gain: f32,
}

pub struct PcmAudioMixer {
    bank: Vec<DecodedWav>,
    voices: Vec<ActiveVoice>,
    next_id: u64,
    frac_acc: f64,
}

impl Default for PcmAudioMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl PcmAudioMixer {
    pub fn new() -> Self {
        let bank = SoundId::ALL
            .iter()
            .map(|&id| decode_pcm_wav(wav_bytes(id)))
            .collect();
        Self {
            bank,
            voices: Vec::with_capacity(16),
            next_id: 1,
            frac_acc: 0.0,
        }
    }

    pub fn stop_all(&mut self) {
        self.voices.clear();
        self.frac_acc = 0.0;
    }

    pub fn mix_frame(&mut self, sample_rate: u32, out: &mut Vec<f32>) {
        let sr = sample_rate.max(8_000);
        self.frac_acc += (sr as f64) / 60.0;
        let out_frames = self.frac_acc.floor() as usize;
        self.frac_acc -= out_frames as f64;
        if out_frames == 0 {
            return;
        }

        let start = out.len();
        out.resize(start + out_frames, 0.0);
        let slice = &mut out[start..];

        let mut i = 0;
        while i < self.voices.len() {
            let v = &mut self.voices[i];
            let wav = &self.bank[v.snd as usize];
            let n = wav.samples.len();
            if n == 0 {
                self.voices.swap_remove(i);
                continue;
            }
            let step = (wav.sample_rate as f64 / sr as f64) * (v.speed.max(0.05) as f64);
            let gain = v.gain * 0.55;
            let mut finished = false;

            for dst in slice.iter_mut() {
                if v.phase >= n as f64 {
                    if v.looped {
                        v.phase %= n as f64;
                    } else {
                        finished = true;
                        break;
                    }
                }
                let idx0 = v.phase as usize;
                let idx1 = if idx0 + 1 < n {
                    idx0 + 1
                } else if v.looped {
                    0
                } else {
                    idx0
                };
                let frac = (v.phase - idx0 as f64) as f32;
                let s0 = wav.samples[idx0];
                let s1 = wav.samples[idx1];
                *dst += (s0 + (s1 - s0) * frac) * gain;
                v.phase += step;
            }

            if finished {
                self.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }

        for s in slice.iter_mut() {
            *s = s.tanh();
        }
    }
}

impl Audio for PcmAudioMixer {
    fn play_sound(
        &mut self,
        snd: SoundId,
        speed: f32,
        looped: bool,
        gain: f32,
    ) -> Option<SoundPlayId> {
        if snd == SoundId::Count {
            return None;
        }
        let id = SoundPlayId(self.next_id);
        self.next_id += 1;
        if self.voices.len() >= 24 {
            if let Some(pos) = self.voices.iter().position(|v| !v.looped) {
                self.voices.remove(pos);
            } else {
                self.voices.remove(0);
            }
        }
        self.voices.push(ActiveVoice {
            id,
            snd,
            phase: 0.0,
            speed,
            looped,
            gain,
        });
        Some(id)
    }

    fn stop_sound(&mut self, id: Option<SoundPlayId>) {
        if let Some(pid) = id {
            self.voices.retain(|v| v.id != pid);
        }
    }
}
