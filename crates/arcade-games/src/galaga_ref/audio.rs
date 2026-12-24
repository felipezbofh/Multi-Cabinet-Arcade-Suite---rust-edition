#![allow(dead_code, unused_imports, clippy::all)]
//! Native Galaga 3-voice Waveform Sound Generator (WSG) + explosion noise synth
//! and decoded chiptune melody / SFX sequencer.

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735

/// Eight 32-sample 4-bit waveforms matching the classic Namco WSG timbre set.
const WAVEFORMS: [[u8; 32]; 8] = [
    [7, 9, 10, 11, 12, 13, 13, 14, 14, 14, 13, 13, 12, 11, 10, 9, 7, 5, 4, 3, 2, 1, 1, 0, 0, 0, 1, 1, 2, 3, 4, 5],
    [7, 9, 10, 11, 7, 13, 13, 7, 14, 7, 13, 13, 7, 11, 10, 9, 7, 5, 7, 3, 7, 1, 7, 0, 7, 0, 7, 1, 7, 3, 7, 5],
    [14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [11, 13, 14, 13, 12, 10, 8, 8, 8, 10, 12, 13, 14, 13, 11, 8, 4, 2, 1, 2, 3, 5, 7, 7, 7, 5, 3, 2, 1, 2, 4, 7],
    [7, 10, 12, 13, 14, 13, 12, 10, 7, 4, 2, 1, 0, 1, 2, 4, 7, 11, 13, 14, 13, 11, 7, 3, 1, 0, 1, 3, 7, 14, 7, 0],
    [7, 14, 12, 9, 12, 14, 10, 7, 12, 15, 13, 8, 10, 11, 7, 2, 8, 13, 9, 4, 5, 7, 2, 0, 3, 8, 5, 1, 3, 6, 3, 1],
    [7, 8, 10, 12, 14, 13, 12, 12, 11, 10, 8, 7, 5, 6, 7, 8, 8, 9, 10, 11, 9, 8, 6, 5, 4, 4, 3, 2, 4, 6, 8, 9],
    [10, 12, 12, 10, 7, 7, 8, 11, 13, 14, 13, 10, 6, 5, 5, 7, 9, 9, 8, 4, 1, 0, 1, 3, 6, 7, 7, 4, 2, 2, 4, 7],
];

/// Musical events triggerable by the native Galaga game engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicKind {
    StartTheme,
    ChallengeIntro,
    ChallengePerfect,
    NameEntryLoop,
    FighterCaptured,
    FighterRescued,
}

/// Sound effect events triggerable by the game engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Coin,
    Shoot,
    HitBee,
    HitButterfly,
    HitBossFirst,
    KillBoss,
    DiveSwoop,
    TractorBeamTick,
    CapturePull,
    ExtraLife,
    ChallengeHit,
    PlayerExplosion,
}

#[derive(Clone, Copy)]
struct NoteStep {
    hz: f32,
    frames: u16,
}

const fn midi_hz(midi: i32) -> f32 {
    // 440 * 2^((midi - 69)/12) approximated accurately or computed at runtime via exp2
    // Store MIDI note numbers cleanly; we compute exact Hz in `note_to_hz`.
    midi as f32
}

#[inline]
fn note_to_hz(midi: f32) -> f32 {
    if midi <= 0.0 {
        0.0
    } else {
        440.0 * 2.0f32.powf((midi - 69.0) / 12.0)
    }
}

const REST: f32 = 0.0;

// Start Game Fanfare (3 voices: melody, harmony, bass)
const START_V1: &[NoteStep] = &[
    NoteStep { hz: midi_hz(62), frames: 7 }, // D4
    NoteStep { hz: midi_hz(64), frames: 7 }, // E4
    NoteStep { hz: midi_hz(69), frames: 7 }, // A4
    NoteStep { hz: midi_hz(62), frames: 7 }, // D4
    NoteStep { hz: midi_hz(64), frames: 7 }, // E4
    NoteStep { hz: midi_hz(69), frames: 7 }, // A4
    NoteStep { hz: midi_hz(71), frames: 7 }, // B4
    NoteStep { hz: midi_hz(69), frames: 7 }, // A4
    NoteStep { hz: midi_hz(74), frames: 7 }, // D5
    NoteStep { hz: midi_hz(76), frames: 7 }, // E5
    NoteStep { hz: midi_hz(74), frames: 7 }, // D5
    NoteStep { hz: midi_hz(71), frames: 7 }, // B4
    NoteStep { hz: midi_hz(69), frames: 14 }, // A4
    NoteStep { hz: REST, frames: 4 },
    NoteStep { hz: midi_hz(69), frames: 7 }, // A4
    NoteStep { hz: midi_hz(71), frames: 7 }, // B4
    NoteStep { hz: midi_hz(73), frames: 7 }, // C#5
    NoteStep { hz: midi_hz(74), frames: 22 }, // D5
];

const START_V2: &[NoteStep] = &[
    NoteStep { hz: midi_hz(57), frames: 7 }, // A3
    NoteStep { hz: midi_hz(59), frames: 7 }, // B3
    NoteStep { hz: midi_hz(62), frames: 7 }, // D4
    NoteStep { hz: midi_hz(57), frames: 7 }, // A3
    NoteStep { hz: midi_hz(59), frames: 7 }, // B3
    NoteStep { hz: midi_hz(62), frames: 7 }, // D4
    NoteStep { hz: midi_hz(66), frames: 7 }, // F#4
    NoteStep { hz: midi_hz(64), frames: 7 }, // E4
    NoteStep { hz: midi_hz(69), frames: 7 }, // A4
    NoteStep { hz: midi_hz(71), frames: 7 }, // B4
    NoteStep { hz: midi_hz(69), frames: 7 }, // A4
    NoteStep { hz: midi_hz(66), frames: 7 }, // F#4
    NoteStep { hz: midi_hz(64), frames: 14 }, // E4
    NoteStep { hz: REST, frames: 4 },
    NoteStep { hz: midi_hz(64), frames: 7 }, // E4
    NoteStep { hz: midi_hz(66), frames: 7 }, // F#4
    NoteStep { hz: midi_hz(67), frames: 7 }, // G4
    NoteStep { hz: midi_hz(69), frames: 22 }, // A4
];

const START_V3: &[NoteStep] = &[
    NoteStep { hz: midi_hz(50), frames: 14 }, // D3
    NoteStep { hz: midi_hz(57), frames: 14 }, // A3
    NoteStep { hz: midi_hz(50), frames: 14 }, // D3
    NoteStep { hz: midi_hz(55), frames: 14 }, // G3
    NoteStep { hz: midi_hz(50), frames: 14 }, // D3
    NoteStep { hz: midi_hz(55), frames: 14 }, // G3
    NoteStep { hz: midi_hz(57), frames: 18 }, // A3
    NoteStep { hz: midi_hz(57), frames: 7 }, // A3
    NoteStep { hz: midi_hz(59), frames: 7 }, // B3
    NoteStep { hz: midi_hz(61), frames: 7 }, // C#4
    NoteStep { hz: midi_hz(62), frames: 22 }, // D4
];

// Challenging Stage Intro / Clear Fanfare
const CHAL_V1: &[NoteStep] = &[
    NoteStep { hz: midi_hz(76), frames: 8 }, // E5
    NoteStep { hz: midi_hz(74), frames: 8 }, // D5
    NoteStep { hz: midi_hz(76), frames: 8 }, // E5
    NoteStep { hz: midi_hz(79), frames: 8 }, // G5
    NoteStep { hz: midi_hz(83), frames: 10 }, // B5
    NoteStep { hz: midi_hz(86), frames: 18 }, // D6
];

const CHAL_V2: &[NoteStep] = &[
    NoteStep { hz: midi_hz(71), frames: 8 },
    NoteStep { hz: midi_hz(69), frames: 8 },
    NoteStep { hz: midi_hz(71), frames: 8 },
    NoteStep { hz: midi_hz(74), frames: 8 },
    NoteStep { hz: midi_hz(79), frames: 10 },
    NoteStep { hz: midi_hz(83), frames: 18 },
];

// Perfect Bonus Fanfare
const PERF_V1: &[NoteStep] = &[
    NoteStep { hz: midi_hz(74), frames: 7 },
    NoteStep { hz: REST, frames: 3 },
    NoteStep { hz: midi_hz(74), frames: 7 },
    NoteStep { hz: midi_hz(75), frames: 7 },
    NoteStep { hz: midi_hz(77), frames: 7 },
    NoteStep { hz: midi_hz(79), frames: 10 },
    NoteStep { hz: midi_hz(86), frames: 24 },
];

const PERF_V2: &[NoteStep] = &[
    NoteStep { hz: midi_hz(69), frames: 7 },
    NoteStep { hz: REST, frames: 3 },
    NoteStep { hz: midi_hz(69), frames: 7 },
    NoteStep { hz: midi_hz(70), frames: 7 },
    NoteStep { hz: midi_hz(72), frames: 7 },
    NoteStep { hz: midi_hz(74), frames: 10 },
    NoteStep { hz: midi_hz(79), frames: 24 },
];

// High Score / Name Entry Loop (classic E-C-D-B-C-A-B-G#-A phrase)
const NAME_V1: &[NoteStep] = &[
    NoteStep { hz: midi_hz(76), frames: 8 },
    NoteStep { hz: midi_hz(72), frames: 8 },
    NoteStep { hz: midi_hz(74), frames: 8 },
    NoteStep { hz: midi_hz(71), frames: 8 },
    NoteStep { hz: midi_hz(72), frames: 8 },
    NoteStep { hz: midi_hz(69), frames: 8 },
    NoteStep { hz: midi_hz(71), frames: 8 },
    NoteStep { hz: midi_hz(68), frames: 8 },
    NoteStep { hz: midi_hz(69), frames: 12 },
    NoteStep { hz: midi_hz(64), frames: 8 },
    NoteStep { hz: midi_hz(65), frames: 8 },
    NoteStep { hz: midi_hz(62), frames: 8 },
    NoteStep { hz: midi_hz(60), frames: 8 },
    NoteStep { hz: midi_hz(59), frames: 8 },
    NoteStep { hz: midi_hz(57), frames: 8 },
    NoteStep { hz: midi_hz(56), frames: 8 },
    NoteStep { hz: midi_hz(57), frames: 14 },
];

const NAME_V2: &[NoteStep] = &[
    NoteStep { hz: midi_hz(69), frames: 16 },
    NoteStep { hz: midi_hz(67), frames: 16 },
    NoteStep { hz: midi_hz(65), frames: 16 },
    NoteStep { hz: midi_hz(64), frames: 16 },
    NoteStep { hz: midi_hz(69), frames: 12 },
    NoteStep { hz: midi_hz(60), frames: 16 },
    NoteStep { hz: midi_hz(59), frames: 16 },
    NoteStep { hz: midi_hz(57), frames: 16 },
    NoteStep { hz: midi_hz(57), frames: 14 },
];

// Fighter Captured / Rescued
const CAPTURE_V1: &[NoteStep] = &[
    NoteStep { hz: midi_hz(71), frames: 6 },
    NoteStep { hz: midi_hz(67), frames: 6 },
    NoteStep { hz: midi_hz(64), frames: 6 },
    NoteStep { hz: midi_hz(60), frames: 6 },
    NoteStep { hz: midi_hz(63), frames: 8 },
    NoteStep { hz: midi_hz(71), frames: 8 },
    NoteStep { hz: midi_hz(67), frames: 8 },
    NoteStep { hz: midi_hz(64), frames: 10 },
];

const RESCUE_V1: &[NoteStep] = &[
    NoteStep { hz: midi_hz(67), frames: 6 },
    NoteStep { hz: midi_hz(64), frames: 6 },
    NoteStep { hz: midi_hz(60), frames: 6 },
    NoteStep { hz: midi_hz(64), frames: 6 },
    NoteStep { hz: midi_hz(67), frames: 6 },
    NoteStep { hz: midi_hz(72), frames: 10 },
    NoteStep { hz: midi_hz(76), frames: 16 },
];

struct SeqChannel {
    steps: &'static [NoteStep],
    idx: usize,
    rem: u16,
    waveform: usize,
    looping: bool,
}

impl SeqChannel {
    fn inactive() -> Self {
        Self {
            steps: &[],
            idx: 0,
            rem: 0,
            waveform: 0,
            looping: false,
        }
    }

    fn start(&mut self, steps: &'static [NoteStep], waveform: usize, looping: bool) {
        self.steps = steps;
        self.idx = 0;
        self.rem = steps.first().map(|s| s.frames).unwrap_or(0);
        self.waveform = waveform % 8;
        self.looping = looping;
    }

    fn stop(&mut self) {
        self.steps = &[];
        self.idx = 0;
        self.rem = 0;
    }

    fn tick(&mut self) -> Option<(f32, usize)> {
        if self.steps.is_empty() {
            return None;
        }
        let step = self.steps[self.idx];
        if self.rem > 0 {
            self.rem -= 1;
        }
        if self.rem == 0 {
            self.idx += 1;
            if self.idx >= self.steps.len() {
                if self.looping {
                    self.idx = 0;
                } else {
                    self.steps = &[];
                    return None;
                }
            }
            self.rem = self.steps[self.idx].frames;
        }
        Some((note_to_hz(step.hz), self.waveform))
    }
}

struct SfxEnvelope {
    active: bool,
    timer: u16,
    duration: u16,
    freq_start: f32,
    freq_end: f32,
    waveform: usize,
    volume: f32,
    osc_mode: u8, // 0 = linear sweep, 1 = coin chime, 2 = warble/dive, 3 = arpeggio
}

impl SfxEnvelope {
    fn idle() -> Self {
        Self {
            active: false,
            timer: 0,
            duration: 1,
            freq_start: 0.0,
            freq_end: 0.0,
            waveform: 0,
            volume: 0.0,
            osc_mode: 0,
        }
    }

    fn trigger(
        &mut self,
        duration: u16,
        freq_start: f32,
        freq_end: f32,
        waveform: usize,
        volume: f32,
        osc_mode: u8,
    ) {
        self.active = true;
        self.timer = 0;
        self.duration = duration.max(1);
        self.freq_start = freq_start;
        self.freq_end = freq_end;
        self.waveform = waveform % 8;
        self.volume = volume;
        self.osc_mode = osc_mode;
    }

    fn sample_params(&mut self) -> Option<(f32, usize, f32)> {
        if !self.active {
            return None;
        }
        let t = (self.timer as f32) / (self.duration as f32);
        let freq = match self.osc_mode {
            1 => {
                // Coin 2-tone chime
                if t < 0.25 { self.freq_start } else { self.freq_end }
            }
            2 => {
                // Pulsing tractor / dive warble
                let mod_sin = (self.timer as f32 * 0.9).sin();
                self.freq_start + (self.freq_end - self.freq_start) * t + mod_sin * 55.0
            }
            3 => {
                // Extra life arpeggio (C5 - E5 - G5 - C6)
                let step = ((self.timer / 4) % 4) as usize;
                [523.25, 659.25, 783.99, 1046.5][step]
            }
            _ => self.freq_start + (self.freq_end - self.freq_start) * t,
        };
        let env = (1.0 - t * 0.65).max(0.0);
        self.timer += 1;
        if self.timer >= self.duration {
            self.active = false;
        }
        Some((freq, self.waveform, self.volume * env))
    }
}

/// Native 3-voice WSG + explosion sound engine.
pub struct GalagaAudio {
    phases: [f32; 3],
    music: [SeqChannel; 3],
    sfx: [SfxEnvelope; 3],
    bang_env: f32,
    bang_sub_env: f32,
    bang_lp1: f32,
    bang_lp2: f32,
    bang_lfsr: u32,
    bang_sub_phase: f32,
    dc_in: f32,
    dc_out: f32,
}

impl GalagaAudio {
    pub fn new() -> Self {
        Self {
            phases: [0.0; 3],
            music: [SeqChannel::inactive(), SeqChannel::inactive(), SeqChannel::inactive()],
            sfx: [SfxEnvelope::idle(), SfxEnvelope::idle(), SfxEnvelope::idle()],
            bang_env: 0.0,
            bang_sub_env: 0.0,
            bang_lp1: 0.0,
            bang_lp2: 0.0,
            bang_lfsr: 0xACE1_2026,
            bang_sub_phase: 0.0,
            dc_in: 0.0,
            dc_out: 0.0,
        }
    }

    pub fn stop_music(&mut self) {
        for ch in &mut self.music {
            ch.stop();
        }
    }

    pub fn is_music_playing(&self) -> bool {
        self.music.iter().any(|c| !c.steps.is_empty())
    }

    pub fn play_music(&mut self, kind: MusicKind) {
        self.stop_music();
        match kind {
            MusicKind::StartTheme => {
                self.music[0].start(START_V1, 3, false);
                self.music[1].start(START_V2, 2, false);
                self.music[2].start(START_V3, 0, false);
            }
            MusicKind::ChallengeIntro => {
                self.music[0].start(CHAL_V1, 4, false);
                self.music[1].start(CHAL_V2, 2, false);
            }
            MusicKind::ChallengePerfect => {
                self.music[0].start(PERF_V1, 3, false);
                self.music[1].start(PERF_V2, 2, false);
            }
            MusicKind::NameEntryLoop => {
                self.music[0].start(NAME_V1, 3, true);
                self.music[1].start(NAME_V2, 0, true);
            }
            MusicKind::FighterCaptured => {
                self.music[0].start(CAPTURE_V1, 5, false);
            }
            MusicKind::FighterRescued => {
                self.music[0].start(RESCUE_V1, 3, false);
            }
        }
    }

    pub fn play_sfx(&mut self, sfx: SfxKind) {
        match sfx {
            SfxKind::Coin => self.sfx[2].trigger(16, 987.77, 1318.51, 2, 0.85, 1),
            SfxKind::Shoot => self.sfx[0].trigger(11, 1380.0, 290.0, 6, 0.75, 0),
            SfxKind::HitBee => self.sfx[1].trigger(12, 620.0, 175.0, 5, 0.80, 0),
            SfxKind::HitButterfly => self.sfx[1].trigger(14, 780.0, 210.0, 5, 0.80, 0),
            SfxKind::HitBossFirst => self.sfx[1].trigger(14, 520.0, 960.0, 4, 0.85, 0),
            SfxKind::KillBoss => self.sfx[1].trigger(24, 480.0, 95.0, 5, 0.95, 0),
            SfxKind::DiveSwoop => {
                if !self.sfx[2].active {
                    self.sfx[2].trigger(26, 720.0, 320.0, 4, 0.45, 2);
                }
            }
            SfxKind::TractorBeamTick => {
                self.sfx[2].trigger(8, 360.0, 510.0, 5, 0.55, 2);
            }
            SfxKind::CapturePull => self.sfx[1].trigger(28, 340.0, 920.0, 4, 0.70, 2),
            SfxKind::ExtraLife => self.sfx[2].trigger(40, 523.25, 1046.5, 2, 0.90, 3),
            SfxKind::ChallengeHit => self.sfx[1].trigger(10, 660.0, 1180.0, 3, 0.80, 0),
            SfxKind::PlayerExplosion => {
                self.bang_env = 1.0;
                self.bang_sub_env = 1.0;
            }
        }
    }

    /// Advances sequencer by one 60 Hz frame and generates `SAMPLES_PER_FRAME` PCM samples.
    pub fn step_frame_audio(&mut self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(SAMPLES_PER_FRAME);

        // Compute voice parameters for this frame (SFX overrides music per voice slot when active)
        let mut voice_params = [(0.0f32, 0usize, 0.0f32); 3];
        for i in 0..3 {
            let mus = self.music[i].tick();
            if let Some(sfx_p) = self.sfx[i].sample_params() {
                voice_params[i] = sfx_p;
            } else if let Some((hz, wf)) = mus {
                if hz > 0.0 {
                    voice_params[i] = (hz, wf, 0.65);
                }
            }
        }

        let sr = SAMPLE_RATE as f32;
        for _ in 0..SAMPLES_PER_FRAME {
            let mut wsg_mix = 0.0f32;
            for i in 0..3 {
                let (hz, wf, vol) = voice_params[i];
                if vol > 0.0 && hz > 0.0 {
                    self.phases[i] = (self.phases[i] + (hz * 32.0) / sr) % 32.0;
                    let idx = (self.phases[i] as usize) & 31;
                    let raw = WAVEFORMS[wf][idx] as f32;
                    let norm = (raw - 7.5) / 7.5;
                    wsg_mix += norm * vol;
                }
            }
            wsg_mix *= 0.24;

            let mut bang = 0.0f32;
            if self.bang_env > 0.0005 || self.bang_sub_env > 0.0005 {
                let bit = ((self.bang_lfsr >> 31)
                    ^ (self.bang_lfsr >> 21)
                    ^ (self.bang_lfsr >> 1)
                    ^ self.bang_lfsr)
                    & 1;
                self.bang_lfsr = (self.bang_lfsr << 1) | bit;
                let noise = if (self.bang_lfsr & 1) != 0 { 1.0 } else { -1.0 };

                let cutoff = 0.05 + 0.22 * self.bang_env;
                self.bang_lp1 += cutoff * (noise - self.bang_lp1);
                self.bang_lp2 += (cutoff * 0.65) * (self.bang_lp1 - self.bang_lp2);

                self.bang_sub_phase = (self.bang_sub_phase + 58.0 / sr) % 1.0;
                let sub = if self.bang_sub_phase < 0.5 { 1.0 } else { -1.0 } * self.bang_sub_env;

                bang = (self.bang_lp2 * 0.85 * self.bang_env + sub * 0.22) * 0.48;
                self.bang_env *= 0.99991;
                self.bang_sub_env *= 0.99982;
            }

            let raw = (wsg_mix + bang).clamp(-0.95, 0.95);
            let hp = raw - self.dc_in + 0.9985 * self.dc_out;
            self.dc_in = raw;
            self.dc_out = hp;
            out.push(hp.clamp(-0.95, 0.95));
        }
    }
}

impl Default for GalagaAudio {
    fn default() -> Self {
        Self::new()
    }
}
