#![allow(dead_code, unused_imports, clippy::all)]
//! Dual-POKEY inspired arcade audio synthesizer for Tempest.
//!
//! Generates 44,100 Hz mono PCM frames (`735` samples per 60 Hz frame) emulating
//! Atari C012294 POKEY polynomial counters (4-bit, 5-bit, and 17-bit LFSR noise +
//! square-wave frequency dividers) across multiple polyphonic channels.

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735

/// Sound effects triggerable by the Tempest simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Coin,
    Fire,
    EnemyHit,
    Explosion,
    Zap,
    SpikerPlant,
    Pulse,
    Fuseball,
    LevelClear,
    ExtraLife,
    PlayerExplosion,
    StartGame,
    LaneStep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaveMode {
    PureSquare,
    Poly4Metallic,
    Poly5Buzz,
    Poly17Noise,
}

#[derive(Clone, Copy)]
struct PokeyVoice {
    active: bool,
    mode: WaveMode,
    phase: f32,
    freq: f32,
    end_freq: f32,
    env: f32,
    decay: f32,
    gain: f32,
    vibrato_hz: f32,
    vibrato_depth: f32,
    vib_phase: f32,
    lpf: f32,
    lpf_alpha: f32,
}

impl Default for PokeyVoice {
    fn default() -> Self {
        Self {
            active: false,
            mode: WaveMode::PureSquare,
            phase: 0.0,
            freq: 440.0,
            end_freq: 440.0,
            env: 0.0,
            decay: 0.999,
            gain: 0.0,
            vibrato_hz: 0.0,
            vibrato_depth: 0.0,
            vib_phase: 0.0,
            lpf: 0.0,
            lpf_alpha: 1.0,
        }
    }
}

#[derive(Clone, Copy)]
struct SeqArp {
    active: bool,
    notes: [f32; 8],
    count: usize,
    idx: usize,
    samples_per_note: u32,
    timer: u32,
    phase: f32,
    gain: f32,
}

impl Default for SeqArp {
    fn default() -> Self {
        Self {
            active: false,
            notes: [0.0; 8],
            count: 0,
            idx: 0,
            samples_per_note: 1,
            timer: 0,
            phase: 0.0,
            gain: 0.0,
        }
    }
}

/// Complete real-time Dual-POKEY Tempest audio synthesizer.
pub struct TempestAudio {
    lfsr17: u32,
    poly4_idx: usize,
    poly5_idx: usize,
    voices: [PokeyVoice; 6],
    arp: SeqArp,
}

const POLY4_TABLE: [f32; 15] = [
    1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, -1.0, 1.0, 1.0, 1.0, -1.0, 1.0,
];
const POLY5_TABLE: [f32; 31] = [
    1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0,
    -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0, -1.0, -1.0, -1.0, 1.0, 1.0, 1.0,
];

impl Default for TempestAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl TempestAudio {
    pub fn new() -> Self {
        Self {
            lfsr17: 0x1_ACE1,
            poly4_idx: 0,
            poly5_idx: 0,
            voices: [PokeyVoice::default(); 6],
            arp: SeqArp::default(),
        }
    }

    pub fn stop_all(&mut self) {
        for v in &mut self.voices {
            v.active = false;
        }
        self.arp.active = false;
    }

    fn alloc_voice(&mut self, preferred: usize) -> &mut PokeyVoice {
        if !self.voices[preferred].active {
            return &mut self.voices[preferred];
        }
        for i in 0..self.voices.len() {
            if !self.voices[i].active {
                return &mut self.voices[i];
            }
        }
        &mut self.voices[preferred]
    }

    pub fn play_sfx(&mut self, sfx: SfxKind) {
        match sfx {
            SfxKind::Coin => {
                self.arp = SeqArp {
                    active: true,
                    notes: [987.77, 1318.51, 1567.98, 0.0, 0.0, 0.0, 0.0, 0.0],
                    count: 3,
                    idx: 0,
                    samples_per_note: SAMPLE_RATE / 20,
                    timer: SAMPLE_RATE / 20,
                    phase: 0.0,
                    gain: 0.24,
                };
            }
            SfxKind::StartGame => {
                self.arp = SeqArp {
                    active: true,
                    notes: [330.0, 440.0, 554.37, 659.25, 880.0, 1108.73, 0.0, 0.0],
                    count: 6,
                    idx: 0,
                    samples_per_note: SAMPLE_RATE / 18,
                    timer: SAMPLE_RATE / 18,
                    phase: 0.0,
                    gain: 0.24,
                };
            }
            SfxKind::ExtraLife => {
                self.arp = SeqArp {
                    active: true,
                    notes: [523.25, 659.25, 783.99, 1046.50, 783.99, 1046.50, 1318.51, 0.0],
                    count: 7,
                    idx: 0,
                    samples_per_note: SAMPLE_RATE / 16,
                    timer: SAMPLE_RATE / 16,
                    phase: 0.0,
                    gain: 0.26,
                };
            }
            SfxKind::LevelClear => {
                self.arp = SeqArp {
                    active: true,
                    notes: [261.63, 329.63, 392.00, 523.25, 659.25, 783.99, 1046.50, 1567.98],
                    count: 8,
                    idx: 0,
                    samples_per_note: SAMPLE_RATE / 14,
                    timer: SAMPLE_RATE / 14,
                    phase: 0.0,
                    gain: 0.22,
                };
                let v = self.alloc_voice(4);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly17Noise,
                    phase: 0.0,
                    freq: 620.0,
                    end_freq: 2400.0,
                    env: 1.0,
                    decay: 0.99988,
                    gain: 0.18,
                    lpf_alpha: 0.16,
                    ..Default::default()
                };
            }
            SfxKind::Fire => {
                let v = self.alloc_voice(0);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly4Metallic,
                    phase: 0.0,
                    freq: 1680.0,
                    end_freq: 240.0,
                    env: 1.0,
                    decay: 0.99915,
                    gain: 0.26,
                    lpf_alpha: 0.65,
                    ..Default::default()
                };
            }
            SfxKind::EnemyHit => {
                let v = self.alloc_voice(1);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly4Metallic,
                    phase: 0.0,
                    freq: 760.0,
                    end_freq: 160.0,
                    env: 1.0,
                    decay: 0.99945,
                    gain: 0.30,
                    lpf_alpha: 0.45,
                    ..Default::default()
                };
            }
            SfxKind::Explosion => {
                let v = self.alloc_voice(2);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly17Noise,
                    phase: 0.0,
                    freq: 420.0,
                    end_freq: 85.0,
                    env: 1.0,
                    decay: 0.99972,
                    gain: 0.42,
                    lpf_alpha: 0.10,
                    ..Default::default()
                };
            }
            SfxKind::PlayerExplosion => {
                let v = self.alloc_voice(2);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly17Noise,
                    phase: 0.0,
                    freq: 340.0,
                    end_freq: 48.0,
                    env: 1.0,
                    decay: 0.99991,
                    gain: 0.56,
                    lpf_alpha: 0.055,
                    ..Default::default()
                };
                let sub = self.alloc_voice(3);
                *sub = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly5Buzz,
                    phase: 0.0,
                    freq: 185.0,
                    end_freq: 42.0,
                    env: 1.0,
                    decay: 0.99988,
                    gain: 0.30,
                    lpf_alpha: 0.22,
                    ..Default::default()
                };
            }
            SfxKind::Zap => {
                let v = self.alloc_voice(3);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly4Metallic,
                    phase: 0.0,
                    freq: 220.0,
                    end_freq: 2480.0,
                    env: 1.0,
                    decay: 0.99980,
                    gain: 0.36,
                    vibrato_hz: 38.0,
                    vibrato_depth: 260.0,
                    lpf_alpha: 0.85,
                    ..Default::default()
                };
                let n = self.alloc_voice(4);
                *n = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly17Noise,
                    phase: 0.0,
                    freq: 1200.0,
                    end_freq: 320.0,
                    env: 1.0,
                    decay: 0.99975,
                    gain: 0.26,
                    lpf_alpha: 0.30,
                    ..Default::default()
                };
            }
            SfxKind::SpikerPlant => {
                let v = self.alloc_voice(1);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::PureSquare,
                    phase: 0.0,
                    freq: 1120.0,
                    end_freq: 360.0,
                    env: 1.0,
                    decay: 0.99935,
                    gain: 0.24,
                    vibrato_hz: 24.0,
                    vibrato_depth: 75.0,
                    lpf_alpha: 0.80,
                    ..Default::default()
                };
            }
            SfxKind::Pulse => {
                let v = self.alloc_voice(5);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly5Buzz,
                    phase: 0.0,
                    freq: 260.0,
                    end_freq: 310.0,
                    env: 1.0,
                    decay: 0.99955,
                    gain: 0.25,
                    vibrato_hz: 55.0,
                    vibrato_depth: 95.0,
                    lpf_alpha: 0.55,
                    ..Default::default()
                };
            }
            SfxKind::Fuseball => {
                let v = self.alloc_voice(4);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::Poly5Buzz,
                    phase: 0.0,
                    freq: 920.0,
                    end_freq: 1480.0,
                    env: 0.95,
                    decay: 0.99930,
                    gain: 0.22,
                    vibrato_hz: 72.0,
                    vibrato_depth: 220.0,
                    lpf_alpha: 0.72,
                    ..Default::default()
                };
            }
            SfxKind::LaneStep => {
                let v = self.alloc_voice(5);
                *v = PokeyVoice {
                    active: true,
                    mode: WaveMode::PureSquare,
                    phase: 0.0,
                    freq: 520.0,
                    end_freq: 310.0,
                    env: 0.85,
                    decay: 0.9968,
                    gain: 0.11,
                    lpf_alpha: 0.65,
                    ..Default::default()
                };
            }
        }
    }

    #[inline]
    fn next_poly17(&mut self) -> f32 {
        let bit = ((self.lfsr17 >> 16) ^ (self.lfsr17 >> 11)) & 1;
        self.lfsr17 = ((self.lfsr17 << 1) | bit) & 0x1_FFFF;
        if self.lfsr17 == 0 {
            self.lfsr17 = 0x1_5555;
        }
        if (self.lfsr17 & 1) != 0 { 1.0 } else { -1.0 }
    }

    /// Synthesizes one 60 Hz frame (`735` samples) into `out`.
    pub fn step_frame_audio(&mut self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(SAMPLES_PER_FRAME);
        let sr = SAMPLE_RATE as f32;

        for _ in 0..SAMPLES_PER_FRAME {
            let noise17 = self.next_poly17();
            let mut mix = 0.0f32;

            // Sequenced POKEY arpeggio channel
            if self.arp.active {
                let freq = self.arp.notes[self.arp.idx];
                if freq > 0.0 {
                    self.arp.phase = (self.arp.phase + freq / sr) % 1.0;
                    let sq = if self.arp.phase < 0.5 { 1.0 } else { -1.0 };
                    mix += sq * self.arp.gain;
                }
                if self.arp.timer > 1 {
                    self.arp.timer -= 1;
                } else {
                    self.arp.idx += 1;
                    if self.arp.idx >= self.arp.count {
                        self.arp.active = false;
                    } else {
                        self.arp.timer = self.arp.samples_per_note;
                    }
                }
            }

            // Polyphonic POKEY voices
            for v in &mut self.voices {
                if !v.active {
                    continue;
                }
                let mut cur_freq = v.end_freq + (v.freq - v.end_freq) * v.env;
                if v.vibrato_hz > 0.0 {
                    v.vib_phase = (v.vib_phase + v.vibrato_hz / sr) % 1.0;
                    cur_freq += (v.vib_phase * std::f32::consts::TAU).sin() * v.vibrato_depth;
                }
                cur_freq = cur_freq.max(24.0);

                let prev_phase = v.phase;
                v.phase = (v.phase + cur_freq / sr) % 1.0;
                let wrapped = v.phase < prev_phase;
                if wrapped {
                    self.poly4_idx = (self.poly4_idx + 1) % POLY4_TABLE.len();
                    self.poly5_idx = (self.poly5_idx + 1) % POLY5_TABLE.len();
                }

                let raw = match v.mode {
                    WaveMode::PureSquare => {
                        if v.phase < 0.45 { 1.0 } else { -1.0 }
                    }
                    WaveMode::Poly4Metallic => {
                        let sq = if v.phase < 0.5 { 1.0 } else { -1.0 };
                        0.65 * sq + 0.35 * POLY4_TABLE[self.poly4_idx]
                    }
                    WaveMode::Poly5Buzz => POLY5_TABLE[self.poly5_idx],
                    WaveMode::Poly17Noise => noise17,
                };

                v.lpf += v.lpf_alpha * (raw - v.lpf);
                mix += v.lpf * v.env * v.gain;
                v.env *= v.decay;
                if v.env < 0.004 {
                    v.active = false;
                }
            }

            let limited = (mix * 0.88).tanh().clamp(-1.0, 1.0);
            out.push(limited);
        }
    }
}
