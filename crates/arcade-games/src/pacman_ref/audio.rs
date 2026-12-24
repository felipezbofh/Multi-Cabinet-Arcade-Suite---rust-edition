#![allow(dead_code, unused_imports, clippy::all)]
//! Native Pac-Man 3-voice Namco Waveform Sound Generator (WSG)
//! using the exact 8x32 4-bit waveforms decoded from 82s126.1m and
//! chiptune note tables / SFX sequencers.

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735

/// Eight 32-sample 4-bit waveforms decoded from Namco Pac-Man PROM 82s126.1m.
const WAVEFORMS: [[u8; 32]; 8] = [
    [7, 9, 10, 11, 12, 13, 13, 14, 14, 14, 13, 13, 12, 11, 10, 9, 7, 5, 4, 3, 2, 1, 1, 0, 0, 0, 1, 1, 2, 3, 4, 5],
    [7, 12, 14, 14, 13, 11, 9, 10, 11, 11, 10, 9, 6, 4, 3, 5, 7, 9, 11, 10, 8, 5, 4, 3, 3, 4, 5, 3, 1, 0, 0, 2],
    [7, 10, 12, 13, 14, 13, 12, 10, 7, 4, 2, 1, 0, 1, 2, 4, 7, 11, 13, 14, 13, 11, 7, 3, 1, 0, 1, 3, 7, 14, 7, 0],
    [7, 13, 11, 8, 11, 13, 9, 6, 11, 14, 12, 7, 9, 10, 6, 2, 7, 12, 8, 4, 5, 7, 2, 0, 3, 8, 5, 1, 3, 6, 3, 1],
    [0, 8, 15, 7, 1, 8, 14, 7, 2, 8, 13, 7, 3, 8, 12, 7, 4, 8, 11, 7, 5, 8, 10, 7, 6, 8, 9, 7, 7, 8, 8, 7],
    [7, 8, 6, 9, 5, 10, 4, 11, 3, 12, 2, 13, 1, 14, 0, 15, 0, 15, 1, 14, 2, 13, 3, 12, 4, 11, 5, 10, 6, 9, 7, 8],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
];

/// Music sequences triggerable by the Pac-Man engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicKind {
    IntroTheme,
    Intermission,
}

/// Sound effects triggerable by the Pac-Man engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Coin,
    WakaA,
    WakaB,
    EatFruit,
    EatGhost,
    Death,
    ExtraLife,
}

/// Continuous background siren state during gameplay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SirenMode {
    Off,
    Normal(u8), // 0..=4 (increasing speed/pitch as dots decrease)
    Frightened,
    Retreating,
}

#[derive(Clone, Copy)]
struct NoteStep {
    midi: f32,
    frames: u16,
}

const REST: f32 = 0.0;

#[inline]
fn note_to_hz(midi: f32) -> f32 {
    if midi <= 0.0 {
        0.0
    } else {
        440.0 * 2.0f32.powf((midi - 69.0) / 12.0)
    }
}

// Intro Theme — Melody (Voice 1) decoded from ROM 0x3C58..0x3C94
const INTRO_MELODY: &[NoteStep] = &[
    NoteStep { midi: 71.0, frames: 4 }, // B4
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 83.0, frames: 4 }, // B5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 78.0, frames: 4 }, // F#5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 75.0, frames: 4 }, // D#5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 83.0, frames: 4 }, // B5
    NoteStep { midi: 78.0, frames: 4 }, // F#5
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 75.0, frames: 8 }, // D#5
    NoteStep { midi: REST, frames: 8 },

    NoteStep { midi: 72.0, frames: 4 }, // C5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 84.0, frames: 4 }, // C6
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 79.0, frames: 4 }, // G5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 84.0, frames: 4 }, // C6
    NoteStep { midi: 79.0, frames: 4 }, // G5
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 76.0, frames: 8 }, // E5
    NoteStep { midi: REST, frames: 8 },

    NoteStep { midi: 71.0, frames: 4 }, // B4
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 83.0, frames: 4 }, // B5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 78.0, frames: 4 }, // F#5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 75.0, frames: 4 }, // D#5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 83.0, frames: 4 }, // B5
    NoteStep { midi: 78.0, frames: 4 }, // F#5
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 75.0, frames: 8 }, // D#5
    NoteStep { midi: REST, frames: 8 },

    NoteStep { midi: 74.0, frames: 4 }, // D5
    NoteStep { midi: 75.0, frames: 4 }, // D#5
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: 77.0, frames: 4 }, // F5
    NoteStep { midi: 78.0, frames: 4 }, // F#5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 78.0, frames: 4 }, // F#5
    NoteStep { midi: 79.0, frames: 4 }, // G5
    NoteStep { midi: 80.0, frames: 4 }, // G#5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 83.0, frames: 8 }, // B5
];

// Intro Theme — Bass (Voice 2) decoded from ROM 0x3BD4..0x3BF2
const INTRO_BASS: &[NoteStep] = &[
    NoteStep { midi: 47.0, frames: 16 }, // B2
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 54.0, frames: 8 },  // F#3
    NoteStep { midi: 47.0, frames: 16 }, // B2
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 54.0, frames: 8 },  // F#3

    NoteStep { midi: 48.0, frames: 16 }, // C3
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 55.0, frames: 8 },  // G3
    NoteStep { midi: 48.0, frames: 16 }, // C3
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 55.0, frames: 8 },  // G3

    NoteStep { midi: 47.0, frames: 16 }, // B2
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 54.0, frames: 8 },  // F#3
    NoteStep { midi: 47.0, frames: 16 }, // B2
    NoteStep { midi: REST, frames: 8 },
    NoteStep { midi: 54.0, frames: 8 },  // F#3

    NoteStep { midi: 54.0, frames: 16 }, // F#3
    NoteStep { midi: 56.0, frames: 16 }, // G#3
    NoteStep { midi: 58.0, frames: 16 }, // A#3
    NoteStep { midi: 59.0, frames: 16 }, // B3
];

// Intermission / Coffee Break Theme — Melody (Voice 1) decoded from ROM 0x3BF3..0x3C57
const INTERMISSION_MELODY: &[NoteStep] = &[
    NoteStep { midi: 76.0, frames: 8 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 8 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 8 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 80.0, frames: 2 }, // G#5
    NoteStep { midi: 81.0, frames: 2 }, // A5
    NoteStep { midi: 82.0, frames: 2 }, // A#5
    NoteStep { midi: 83.0, frames: 2 }, // B5

    NoteStep { midi: 76.0, frames: 8 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 8 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 8 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 76.0, frames: 4 }, // E5
    NoteStep { midi: REST, frames: 4 },
    NoteStep { midi: 80.0, frames: 2 }, // G#5
    NoteStep { midi: 81.0, frames: 2 }, // A5
    NoteStep { midi: 82.0, frames: 2 }, // A#5
    NoteStep { midi: 83.0, frames: 2 }, // B5

    NoteStep { midi: 83.0, frames: 12 }, // B5
    NoteStep { midi: 81.0, frames: 4 },  // A5
    NoteStep { midi: 80.0, frames: 4 },  // G#5
    NoteStep { midi: 79.0, frames: 4 },  // G5
    NoteStep { midi: 78.0, frames: 4 },  // F#5
    NoteStep { midi: 76.0, frames: 4 },  // E5
    NoteStep { midi: 75.0, frames: 4 },  // D#5
    NoteStep { midi: 74.0, frames: 8 },  // D5
    NoteStep { midi: 75.0, frames: 8 },  // D#5
    NoteStep { midi: 76.0, frames: 12 }, // E5
    NoteStep { midi: REST, frames: 16 },
];

// Intermission / Coffee Break Theme — Bass (Voice 2) decoded from ROM 0x3C95..0x3CD9
const INTERMISSION_BASS: &[NoteStep] = &[
    NoteStep { midi: 51.0, frames: 2 }, // D#3
    NoteStep { midi: 52.0, frames: 8 }, // E3
    NoteStep { midi: 51.0, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 51.0, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 48.0, frames: 2 }, // C3
    NoteStep { midi: 49.0, frames: 4 }, // C#3
    NoteStep { midi: 47.0, frames: 4 }, // B2
    NoteStep { midi: 52.0, frames: 4 }, // E3
    NoteStep { midi: REST, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 }, // E3
    NoteStep { midi: 55.0, frames: 2 }, // G3
    NoteStep { midi: 56.0, frames: 12 }, // G#3
    NoteStep { midi: REST, frames: 8 },

    NoteStep { midi: 51.0, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 51.0, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 51.0, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 48.0, frames: 2 },
    NoteStep { midi: 49.0, frames: 4 },
    NoteStep { midi: 47.0, frames: 4 },
    NoteStep { midi: 52.0, frames: 4 },
    NoteStep { midi: REST, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 48.0, frames: 2 },
    NoteStep { midi: 49.0, frames: 12 },
    NoteStep { midi: REST, frames: 8 },

    NoteStep { midi: 51.0, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 51.0, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 51.0, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 48.0, frames: 2 },
    NoteStep { midi: 49.0, frames: 4 },
    NoteStep { midi: 47.0, frames: 4 },
    NoteStep { midi: 52.0, frames: 4 },
    NoteStep { midi: REST, frames: 2 },
    NoteStep { midi: 52.0, frames: 8 },
    NoteStep { midi: 54.0, frames: 2 }, // F#3
    NoteStep { midi: 55.0, frames: 2 }, // G3
    NoteStep { midi: 56.0, frames: 2 }, // G#3
    NoteStep { midi: 57.0, frames: 4 }, // A3
    NoteStep { midi: 58.0, frames: 4 }, // A#3
    NoteStep { midi: 59.0, frames: 6 }, // B3
    NoteStep { midi: 58.0, frames: 4 }, // A#3
    NoteStep { midi: 56.0, frames: 4 }, // G#3
    NoteStep { midi: 54.0, frames: 4 }, // F#3
    NoteStep { midi: 52.0, frames: 8 }, // E3
];

struct MusicVoice {
    seq: &'static [NoteStep],
    idx: usize,
    ticks_left: u16,
    phase: f32,
    wave: usize,
    vol: f32,
    looping: bool,
}

impl MusicVoice {
    fn new(seq: &'static [NoteStep], wave: usize, vol: f32, looping: bool) -> Self {
        let ticks_left = seq.first().map(|s| s.frames).unwrap_or(0);
        Self {
            seq,
            idx: 0,
            ticks_left,
            phase: 0.0,
            wave,
            vol,
            looping,
        }
    }

    fn current_hz(&self) -> f32 {
        self.seq.get(self.idx).map(|s| note_to_hz(s.midi)).unwrap_or(0.0)
    }

    fn advance_frame(&mut self) -> bool {
        if self.idx >= self.seq.len() {
            return false;
        }
        if self.ticks_left > 0 {
            self.ticks_left -= 1;
        }
        if self.ticks_left == 0 {
            self.idx += 1;
            if self.idx >= self.seq.len() {
                if self.looping && !self.seq.is_empty() {
                    self.idx = 0;
                    self.ticks_left = self.seq[0].frames;
                    return true;
                }
                return false;
            }
            self.ticks_left = self.seq[self.idx].frames;
        }
        true
    }
}

struct ActiveSfx {
    kind: SfxKind,
    frame: u16,
    max_frames: u16,
    phase: f32,
}

pub struct PacmanAudio {
    voices: Vec<MusicVoice>,
    sfx: Vec<ActiveSfx>,
    pub siren_mode: SirenMode,
    siren_phase: f32,
    siren_tick: u32,
}

impl PacmanAudio {
    pub fn new() -> Self {
        Self {
            voices: Vec::new(),
            sfx: Vec::new(),
            siren_mode: SirenMode::Off,
            siren_phase: 0.0,
            siren_tick: 0,
        }
    }

    pub fn play_music(&mut self, kind: MusicKind) {
        self.voices.clear();
        match kind {
            MusicKind::IntroTheme => {
                self.voices.push(MusicVoice::new(INTRO_MELODY, 0, 0.24, false));
                self.voices.push(MusicVoice::new(INTRO_BASS, 2, 0.20, false));
            }
            MusicKind::Intermission => {
                self.voices.push(MusicVoice::new(INTERMISSION_MELODY, 2, 0.22, true));
                self.voices.push(MusicVoice::new(INTERMISSION_BASS, 1, 0.18, true));
            }
        }
    }

    pub fn stop_music(&mut self) {
        self.voices.clear();
    }

    pub fn is_music_playing(&self) -> bool {
        !self.voices.is_empty()
    }

    pub fn set_siren(&mut self, mode: SirenMode) {
        self.siren_mode = mode;
    }

    pub fn play_sfx(&mut self, kind: SfxKind) {
        let max_frames = match kind {
            SfxKind::Coin => 24,
            SfxKind::WakaA | SfxKind::WakaB => 8,
            SfxKind::EatFruit => 18,
            SfxKind::EatGhost => 34,
            SfxKind::Death => 86,
            SfxKind::ExtraLife => 72,
        };
        // Avoid piling up overlapping waka/death sounds
        if matches!(kind, SfxKind::WakaA | SfxKind::WakaB) {
            self.sfx.retain(|s| !matches!(s.kind, SfxKind::WakaA | SfxKind::WakaB));
        } else if kind == SfxKind::Death {
            self.sfx.clear();
            self.siren_mode = SirenMode::Off;
        }
        self.sfx.push(ActiveSfx {
            kind,
            frame: 0,
            max_frames,
            phase: 0.0,
        });
    }

    pub fn stop_all(&mut self) {
        self.voices.clear();
        self.sfx.clear();
        self.siren_mode = SirenMode::Off;
    }

    #[inline]
    fn sample_wsg(wave: usize, phase: f32) -> f32 {
        let idx = ((phase.fract() + 1.0).fract() * 32.0) as usize & 31;
        let raw = WAVEFORMS[wave & 7][idx];
        (raw as f32 - 7.5) / 7.5
    }

    /// Generates one 60 Hz frame (`735` f32 samples at 44,100 Hz).
    pub fn step_frame_audio(&mut self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(SAMPLES_PER_FRAME);

        // Compute siren frequency/wave for this frame
        let (siren_hz, siren_wave, siren_vol) = match self.siren_mode {
            SirenMode::Off => (0.0, 0, 0.0),
            SirenMode::Normal(tier) => {
                let speed = 1.0 + tier as f32 * 0.24;
                let base = 270.0 + tier as f32 * 38.0;
                let lfo = ((self.siren_tick as f32 * 0.14 * speed).sin() + 1.0) * 0.5;
                (base + lfo * (130.0 + tier as f32 * 22.0), 0, 0.10)
            }
            SirenMode::Frightened => {
                let lfo = ((self.siren_tick as f32 * 0.45).sin() + 1.0) * 0.5;
                (155.0 + lfo * 185.0, 2, 0.13)
            }
            SirenMode::Retreating => {
                let t = (self.siren_tick % 16) as f32 / 16.0;
                (1250.0 - t * 650.0, 1, 0.14)
            }
        };
        if self.siren_mode != SirenMode::Off {
            self.siren_tick = self.siren_tick.wrapping_add(1);
        }

        // Precompute SFX voice parameters for this frame
        let mut sfx_params: Vec<(f32, usize, f32)> = Vec::with_capacity(self.sfx.len());
        for s in &self.sfx {
            let f = s.frame as f32;
            let t = f / (s.max_frames as f32).max(1.0);
            let (hz, wave, vol) = match s.kind {
                SfxKind::Coin => {
                    if s.frame < 5 {
                        (987.77, 2, 0.24) // B5
                    } else {
                        (1318.51, 2, 0.24 * (1.0 - (f - 5.0) / 19.0)) // E6
                    }
                }
                SfxKind::WakaA => (240.0 + t * 290.0, 0, 0.22 * (1.0 - t * 0.3)),
                SfxKind::WakaB => (520.0 - t * 260.0, 0, 0.22 * (1.0 - t * 0.3)),
                SfxKind::EatFruit => {
                    let arc = (t * std::f32::consts::PI).sin();
                    (460.0 + arc * 720.0, 2, 0.26 * (1.0 - t * 0.35))
                }
                SfxKind::EatGhost => {
                    let sweep = 240.0 + t * 1120.0;
                    (sweep, 3, 0.28 * (1.0 - t * 0.2))
                }
                SfxKind::Death => {
                    if s.frame < 62 {
                        let base = 540.0 - (f / 62.0) * 340.0;
                        let warble = ((f * 0.65).sin()) * 75.0;
                        (base + warble, 2, 0.26)
                    } else if s.frame < 70 {
                        (380.0 - (f - 62.0) * 28.0, 1, 0.24)
                    } else if s.frame < 73 {
                        (0.0, 1, 0.0)
                    } else if s.frame < 81 {
                        (380.0 - (f - 73.0) * 28.0, 1, 0.24)
                    } else {
                        (0.0, 1, 0.0)
                    }
                }
                SfxKind::ExtraLife => {
                    let step = s.frame / 4;
                    let on = (s.frame % 4) < 3;
                    if on && step < 18 {
                        let hz = if step % 2 == 0 { 1046.5 } else { 1567.98 };
                        (hz, 2, 0.22)
                    } else {
                        (0.0, 2, 0.0)
                    }
                }
            };
            sfx_params.push((hz, wave, vol));
        }

        let dt = 1.0 / SAMPLE_RATE as f32;
        for _ in 0..SAMPLES_PER_FRAME {
            let mut mix = 0.0f32;

            for v in &mut self.voices {
                let hz = v.current_hz();
                if hz > 0.0 {
                    mix += Self::sample_wsg(v.wave, v.phase) * v.vol;
                    v.phase = (v.phase + hz * dt).fract();
                }
            }

            if siren_hz > 0.0 && self.voices.is_empty() {
                mix += Self::sample_wsg(siren_wave, self.siren_phase) * siren_vol;
                self.siren_phase = (self.siren_phase + siren_hz * dt).fract();
            }

            for (i, s) in self.sfx.iter_mut().enumerate() {
                let (hz, wave, vol) = sfx_params[i];
                if hz > 0.0 && vol > 0.0 {
                    mix += Self::sample_wsg(wave, s.phase) * vol;
                    s.phase = (s.phase + hz * dt).fract();
                }
            }

            out.push(mix.clamp(-0.95, 0.95));
        }

        self.voices.retain_mut(|v| v.advance_frame());
        for s in &mut self.sfx {
            s.frame += 1;
        }
        self.sfx.retain(|s| s.frame < s.max_frames);
    }
}

impl Default for PacmanAudio {
    fn default() -> Self {
        Self::new()
    }
}
