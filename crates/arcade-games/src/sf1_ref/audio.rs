//! 44.1 kHz CPS-1 style FM arcade sound engine: 6-part YM2151-inspired music
//! (instrument-voiced lead, harmony arp, chord pad, slap bass, drums, slapback echo),
//! dual-formant martial-arts vocal grunts, punchy layered impacts, crisp band-passed
//! whooshes, and linear-interpolated 22.05 kHz announcer speech.

use std::f32::consts::TAU;
use std::sync::Arc;

use super::music::{self, Instrument, Tune};
use super::speech;

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735
const DELAY_LEN: usize = 12_348; // ~280 ms slapback echo at 44.1 kHz

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEvent {
    StopAll,
    Coin,
    CursorMove,
    Confirm,
    TitleBgm,
    StageBgm(usize), // 0..10
    VsBgm,
    CountrySelectBgm,
    RoundClearBgm,
    BonusBgm,
    ContinueBgm,
    GameOverBgm,
    EndingBgm,
    NameEntryBgm,
    VoiceRound(u8), // 1..=5
    VoiceFight,
    VoiceYouWin,
    VoiceYouLose,
    VoiceCountry(usize), // 0=Japan, 1=USA, 2=China, 3=England, 4=Thailand
    VoiceFireball,
    VoiceUppercut,
    VoiceSpinKick,
    SwingLight,
    SwingHeavy,
    HitLight,
    HitHeavy,
    Block,
    Knockdown,
    FighterGrunt(bool),
    FighterKo(bool),
    BonusBreak,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EffectKind {
    Tone,
    AirWhoosh,
    Impact,
    Guard,
    VoiceGrunt,
}

#[derive(Clone, Copy)]
struct Effect {
    kind: EffectKind,
    seconds: f32,
    from: f32,
    to: f32,
    tone: f32,
    noise: f32,
    bright: f32,
}

/// Simple 2-pole resonant band-pass filter for formant vocal shaping & whooshes.
#[derive(Clone, Copy, Default)]
struct Biquad {
    y1: f32,
    y2: f32,
}

impl Biquad {
    #[inline]
    fn band_pass(&mut self, x: f32, freq: f32, q: f32) -> f32 {
        let w = (TAU * freq / SAMPLE_RATE as f32).clamp(0.01, 2.8);
        let r = (-w / (2.0 * q.max(0.5))).exp();
        let a1 = 2.0 * r * w.cos();
        let a2 = -r * r;
        let y = (1.0 - r) * x + a1 * self.y1 + a2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

struct Playing {
    effect: Effect,
    t: f32,
    phase: f32,
    low: f32,
    prev_noise: f32,
    f1: Biquad,
    f2: Biquad,
    delay: f32,
}

struct Sequencer {
    tune: &'static Tune,
    has_drums: bool,
    step: usize,
    at: f32,
    lead: (f32, f32, f32, f32), // freq, phase, detune_phase, age
    lead_lp: f32,
    harmony: (f32, f32, f32),   // freq, phase, age
    bass: (f32, f32, f32),      // freq, phase, age
    chord_freqs: [f32; 3],
    chord_phases: [f32; 3],
    chord_lp: f32,
    beat_age: f32,
    drum: (u8, f32),
    crash_t: f32,
    prev_hiss: f32,
}

pub struct ArcadeAudio {
    effects: Vec<Playing>,
    voice: Option<(Arc<Vec<f32>>, f32)>,
    music: Option<Sequencer>,
    noise: u32,
    bgm_enabled: bool,
    tempo_mult: f32,
    duck_gain: f32,
    delay_buf: Vec<f32>,
    delay_idx: usize,
    delay_lp: f32,
}

#[inline]
fn degree_to_freq(tune: &Tune, degree: usize) -> f32 {
    let n = tune.scale.len();
    let semitones = (degree / n) as f32 * 12.0 + f32::from(tune.scale[degree % n]);
    tune.root * (semitones / 12.0).exp2()
}

fn parse_degree(c: u8) -> Option<usize> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as usize),
        b'a'..=b'e' => Some((c - b'a' + 10) as usize),
        _ => None,
    }
}

fn pitch(tune: &Tune, c: u8) -> Option<f32> {
    parse_degree(c).map(|d| degree_to_freq(tune, d))
}

fn chord_triad(tune: &Tune, c: u8) -> Option<[f32; 3]> {
    let d = parse_degree(c)?;
    Some([
        degree_to_freq(tune, d) * 0.5,
        degree_to_freq(tune, d + 2) * 0.5,
        degree_to_freq(tune, d + 4) * 0.5,
    ])
}

#[inline]
fn soft_bell(phase: f32, age: f32) -> f32 {
    let env = (age / 0.004).min(1.0) * (-age * 9.0).exp();
    let mod_v = (phase * 2.0 * TAU).sin() * 1.15 * (-age * 14.0).exp();
    (phase * TAU + mod_v).sin() * env
}

impl Default for ArcadeAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl ArcadeAudio {
    pub fn new() -> Self {
        Self {
            effects: Vec::new(),
            voice: None,
            music: None,
            noise: 0x1234_5678,
            bgm_enabled: true,
            tempo_mult: 1.0,
            duck_gain: 1.0,
            delay_buf: vec![0.0; DELAY_LEN],
            delay_idx: 0,
            delay_lp: 0.0,
        }
    }

    pub fn set_bgm_enabled(&mut self, enabled: bool) {
        self.bgm_enabled = enabled;
        if !enabled {
            self.delay_buf.fill(0.0);
            self.delay_lp = 0.0;
        }
    }

    pub fn bgm_enabled(&self) -> bool {
        self.bgm_enabled
    }

    pub fn set_music_tempo_mult(&mut self, mult: f32) {
        self.tempo_mult = mult.clamp(0.5, 2.0);
    }

    fn play(&mut self, kind: EffectKind, seconds: f32, from: f32, to: f32, tone: f32, noise: f32, bright: f32, delay: f32) {
        if self.effects.len() >= 16 {
            self.effects.remove(0);
        }
        let effect = Effect { kind, seconds, from, to, tone, noise, bright };
        self.effects.push(Playing {
            effect,
            t: 0.0,
            phase: 0.0,
            low: 0.0,
            prev_noise: 0.0,
            f1: Biquad::default(),
            f2: Biquad::default(),
            delay,
        });
    }

    fn say(&mut self, line: &str) {
        if let Some(clip) = speech::clip(line) {
            self.voice = Some((clip, 0.0));
        }
    }

    fn start(&mut self, tune: &'static Tune) {
        let has_drums = tune.drums.bytes().any(|b| b != b'.');
        self.delay_buf.fill(0.0);
        self.delay_idx = 0;
        self.delay_lp = 0.0;
        self.music = Some(Sequencer {
            tune,
            has_drums,
            step: 0,
            at: 0.0,
            lead: (0.0, 0.0, 0.0, 0.0),
            lead_lp: 0.0,
            harmony: (0.0, 0.0, 0.0),
            bass: (0.0, 0.0, 0.0),
            chord_freqs: [0.0; 3],
            chord_phases: [0.0; 3],
            chord_lp: 0.0,
            beat_age: 0.0,
            drum: (b'.', 0.0),
            crash_t: 10.0,
            prev_hiss: 0.0,
        });
    }

    pub fn music_playing(&self) -> bool {
        self.music.is_some()
    }

    pub fn trigger(&mut self, ev: SoundEvent) {
        use EffectKind::*;
        use SoundEvent::*;
        match ev {
            StopAll => {
                self.effects.clear();
                self.music = None;
                self.voice = None;
                self.delay_buf.fill(0.0);
                self.delay_idx = 0;
                self.delay_lp = 0.0;
                self.tempo_mult = 1.0;
                self.duck_gain = 1.0;
            }
            Coin => {
                self.play(Tone, 0.09, 987.77, 987.77, 0.34, 0.0, 0.0, 0.0);
                self.play(Tone, 0.32, 1318.51, 1318.51, 0.36, 0.0, 0.0, 0.07);
            }
            CursorMove => self.play(Tone, 0.05, 659.25, 783.99, 0.24, 0.0, 0.0, 0.0),
            Confirm => {
                self.play(Tone, 0.09, 523.25, 523.25, 0.28, 0.0, 0.0, 0.0);
                self.play(Tone, 0.18, 783.99, 783.99, 0.30, 0.0, 0.0, 0.06);
            }
            TitleBgm => self.start(&music::TITLE),
            StageBgm(i) => self.start(&music::STAGE_TUNES[i % 10]),
            VsBgm => self.start(&music::VERSUS),
            CountrySelectBgm => self.start(&music::SELECT),
            RoundClearBgm => self.start(&music::ROUND_WON),
            BonusBgm => self.start(&music::BONUS),
            ContinueBgm => self.start(&music::CONTINUE),
            GameOverBgm => self.start(&music::GAME_OVER),
            EndingBgm => self.start(&music::ENDING),
            NameEntryBgm => self.start(&music::NAME_ENTRY),
            VoiceRound(n) => self.say(["Round one", "Round two", "Round three", "Round four", "Final round"][usize::from(n.clamp(1, 5)) - 1]),
            VoiceFight => self.say("Fight!"),
            VoiceYouWin => self.say("You win!"),
            VoiceYouLose => self.say("You lose!"),
            VoiceCountry(n) => self.say(["Japan", "U S A", "China", "England", "Thailand"][n % 5]),
            VoiceFireball => {
                self.say("Ember shot!");
                self.play(AirWhoosh, 0.34, 240.0, 1200.0, 0.0, 0.42, 0.4, 0.0);
                self.play(Impact, 0.22, 160.0, 62.0, 0.32, 0.24, 0.3, 0.0);
            }
            VoiceUppercut => {
                self.say("Rising star!");
                self.play(AirWhoosh, 0.30, 320.0, 1850.0, 0.0, 0.45, 0.5, 0.0);
                self.play(Impact, 0.20, 220.0, 80.0, 0.28, 0.20, 0.4, 0.0);
            }
            VoiceSpinKick => {
                self.say("Cyclone!");
                for i in 0..4 {
                    self.play(AirWhoosh, 0.11, 780.0, 340.0, 0.0, 0.46, 0.35, i as f32 * 0.10);
                }
            }
            SwingLight => self.play(AirWhoosh, 0.09, 1350.0, 520.0, 0.0, 0.48, 0.5, 0.0),
            SwingHeavy => self.play(AirWhoosh, 0.16, 860.0, 250.0, 0.0, 0.62, 0.35, 0.0),
            HitLight => self.play(Impact, 0.10, 210.0, 64.0, 0.58, 0.46, 0.38, 0.0),
            HitHeavy => self.play(Impact, 0.20, 165.0, 38.0, 0.85, 0.66, 0.28, 0.0),
            Block => self.play(Guard, 0.08, 1050.0, 620.0, 0.42, 0.44, 0.65, 0.0),
            Knockdown => self.play(Impact, 0.28, 118.0, 30.0, 0.88, 0.42, 0.18, 0.0),
            FighterGrunt(high) => {
                let f = if high { 188.0 } else { 132.0 };
                self.play(VoiceGrunt, 0.16, f, f * 0.72, 0.58, 0.16, 0.0, 0.0);
            }
            FighterKo(second) => {
                let f = if second { 220.0 } else { 275.0 };
                self.play(VoiceGrunt, 0.68, f, f * 0.36, 0.66, 0.22, 0.0, 0.0);
                self.play(Impact, 0.26, 150.0, 36.0, 0.78, 0.58, 0.22, 0.0);
            }
            BonusBreak => {
                for i in 0..4 {
                    self.play(Impact, 0.14, 240.0 - i as f32 * 28.0, 52.0, 0.44, 0.64, 0.48, i as f32 * 0.045);
                }
            }
        }
    }

    #[inline]
    fn hiss(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        (self.noise >> 16) as f32 / 32768.0 - 1.0
    }

    fn music_sample(&mut self) -> f32 {
        let hiss = self.hiss();
        let Some(m) = &mut self.music else { return 0.0 };
        let rate = SAMPLE_RATE as f32;
        let dt = 1.0 / rate;
        let step_len = rate * 60.0 / (m.tune.bpm * self.tempo_mult) / 4.0;
        if m.at <= 0.0 {
            let total = m.tune.lead.len();
            if m.step >= total && !m.tune.looped {
                self.music = None;
                return 0.0;
            }
            let pick = |s: &str| s.as_bytes()[m.step % s.len()];
            let l = pick(m.tune.lead);
            let h = pick(m.tune.harmony);
            let b = pick(m.tune.bass);
            let mut d = pick(m.tune.drums);

            if let Some(f) = pitch(m.tune, l) {
                m.lead = (f, 0.0, 0.0, 0.0);
            } else if l != b'-' {
                m.lead.0 = 0.0;
            }

            if let Some(f) = pitch(m.tune, h) {
                m.harmony = (f, 0.0, 0.0);
            } else if h != b'-' {
                m.harmony.0 = 0.0;
            }

            if let Some(f) = pitch(m.tune, b) {
                m.bass = (f * 0.25, 0.0, 0.0);
            } else if b != b'-' {
                m.bass.0 = 0.0;
            }

            if m.step % 4 == 0 && !m.tune.chords.is_empty() {
                let c = m.tune.chords.as_bytes()[(m.step / 4) % m.tune.chords.len()];
                if let Some(triad) = chord_triad(m.tune, c) {
                    m.chord_freqs = triad;
                } else if c != b'-' {
                    m.chord_freqs = [0.0; 3];
                }
                m.beat_age = 0.0;
            }

            if m.has_drums && (m.step == 0 || (m.tune.looped && m.step % 64 == 0)) {
                m.crash_t = 0.0;
            }
            if m.tune.looped && m.has_drums && (d == b'.' || d == b'h') {
                if m.step % 64 == 62 {
                    d = b't';
                } else if m.step % 64 == 63 {
                    d = b's';
                }
            }

            if d != b'.' {
                m.drum = (d, 0.0);
            }
            m.step += 1;
            m.at += step_len;
        }
        m.at -= 1.0;
        m.beat_age += dt;

        // 1. Instrument-voiced Lead (per-stage arcade identity).
        let mut lead_sig = 0.0;
        if m.lead.0 > 0.0 {
            let vib_amt = match m.tune.instrument {
                Instrument::ShakuhachiLead => 0.0075,
                Instrument::OverdriveGuitar => 0.0052,
                Instrument::PipeOrgan => 0.0022,
                _ => 0.0038,
            };
            let vib = 1.0 + vib_amt * (m.lead.3 * TAU * 5.8).sin() * (m.lead.3 * 4.5).min(1.0);
            m.lead.1 += m.lead.0 * vib * dt;
            m.lead.2 += m.lead.0 * vib * 1.0038 * dt;
            m.lead.3 += dt;
            let age = m.lead.3;

            lead_sig = match m.tune.instrument {
                Instrument::FmBrass => {
                    let atk = (age / 0.005).min(1.0);
                    let env = atk * (1.0 - age * 0.55).max(0.36);
                    let mod_idx = 2.4 * (-age * 6.5).exp() + 0.42;
                    let v1 = (m.lead.1 * TAU + mod_idx * (m.lead.1 * 2.0 * TAU).sin()).sin();
                    let v2 = (m.lead.2 * TAU + mod_idx * 0.72 * (m.lead.2 * 2.0 * TAU).sin()).sin();
                    (v1 * 0.62 + v2 * 0.38) * 0.145 * env
                }
                Instrument::OverdriveGuitar => {
                    let atk = (age / 0.003).min(1.0);
                    let env = atk * (1.0 - age * 0.45).max(0.38);
                    let mod_idx = 1.9 * (-age * 9.0).exp() + 0.55;
                    let v1 = (m.lead.1 * TAU + mod_idx * (m.lead.1 * 2.0 * TAU).sin()).sin();
                    let v2 = (m.lead.2 * TAU + 0.4 * (m.lead.2 * 3.0 * TAU).sin()).sin();
                    ((v1 * 0.72 + v2 * 0.28) * 2.5).tanh() * 0.135 * env
                }
                Instrument::ShakuhachiLead => {
                    let atk = (age / 0.022).min(1.0);
                    let env = atk * (1.0 - age * 0.40).max(0.34);
                    let chiff = if age < 0.028 { hiss * 0.22 * (1.0 - age / 0.028) } else { 0.0 };
                    let reed = (m.lead.1 * TAU + 0.65 * (m.lead.1 * 2.0 * TAU).sin()).sin() * 0.72
                        + (m.lead.1 * 2.0 * TAU).sin() * 0.22;
                    let raw = reed + chiff;
                    m.lead_lp += (raw - m.lead_lp) * 0.22;
                    m.lead_lp * 0.165 * env
                }
                Instrument::KotoPluck => {
                    let atk = (age / 0.0018).min(1.0);
                    let env = atk * (-age * 6.8).exp().max(0.0);
                    let mod_idx = 3.2 * (-age * 16.0).exp() + 0.18;
                    let pluck = (m.lead.1 * TAU + mod_idx * (m.lead.1 * 3.0 * TAU).sin()).sin();
                    pluck * 0.17 * env
                }
                Instrument::SynthSaw => {
                    let atk = (age / 0.005).min(1.0);
                    let env = atk * (1.0 - age * 0.60).max(0.32);
                    let s1 = m.lead.1.fract() * 2.0 - 1.0;
                    let s2 = m.lead.2.fract() * 2.0 - 1.0;
                    let cutoff = 0.06 + 0.26 * (-age * 8.0).exp();
                    m.lead_lp += ((s1 * 0.55 + s2 * 0.45) - m.lead_lp) * cutoff;
                    m.lead_lp * 0.16 * env
                }
                Instrument::PipeOrgan => {
                    let atk = (age / 0.008).min(1.0);
                    let env = atk * (1.0 - age * 0.25).max(0.62);
                    let p = m.lead.1 * TAU;
                    let organ = p.sin() + 0.55 * (p * 2.0).sin() + 0.35 * (p * 3.0).sin() + 0.22 * (p * 4.0).sin();
                    organ * 0.47 * 0.145 * env
                }
                Instrument::MuayHorns => {
                    let atk = (age / 0.006).min(1.0);
                    let env = atk * (1.0 - age * 0.45).max(0.42);
                    let mod_idx = 1.8 * (-age * 7.5).exp() + 0.65;
                    let v1 = (m.lead.1 * TAU + mod_idx * (m.lead.1 * 3.0 * TAU).sin()).sin();
                    let v2 = (m.lead.2 * TAU + mod_idx * 0.65 * (m.lead.2 * 2.0 * TAU).sin()).sin();
                    (v1 * 0.58 + v2 * 0.42) * 0.142 * env
                }
            };
        }

        // 2. Harmony / Counter-melody Arp voice.
        let mut harmony_sig = 0.0;
        if m.harmony.0 > 0.0 {
            m.harmony.1 += m.harmony.0 * dt;
            m.harmony.2 += dt;
            let age = m.harmony.2;
            let atk = (age / 0.0025).min(1.0);
            let env = atk * (-age * 9.5).exp();
            let mod_idx = 1.45 * (-age * 14.0).exp() + 0.2;
            let sig = (m.harmony.1 * TAU + mod_idx * (m.harmony.1 * 2.0 * TAU).sin()).sin();
            harmony_sig = sig * 0.11 * env;
        }

        // 3. 3-voice Chord Pad with gentle quarter-note sidechain pump.
        let mut chord_sig = 0.0;
        if m.chord_freqs[0] > 0.0 {
            let mut raw = 0.0;
            for i in 0..3 {
                m.chord_phases[i] += m.chord_freqs[i] * dt;
                raw += m.chord_phases[i].fract() * 2.0 - 1.0;
            }
            m.chord_lp += (raw * (1.0 / 3.0) - m.chord_lp) * 0.05;
            let pump = 0.55 + 0.45 * (m.beat_age / 0.09).min(1.0);
            chord_sig = m.chord_lp * 0.092 * pump;
        }

        // 4. Punchy 2-operator FM Slap Bass + warm sub-fundamental.
        let mut bass_sig = 0.0;
        if m.bass.0 > 0.0 {
            m.bass.1 += m.bass.0 * dt;
            m.bass.2 += dt;
            let age = m.bass.2;
            let atk = (age / 0.002).min(1.0);
            let env = atk * (1.0 - age * 2.0).max(0.24);
            let mod_idx = 2.6 * (-age * 16.0).exp() + 0.24;
            let fm = (m.bass.1 * TAU + mod_idx * (m.bass.1 * 2.0 * TAU).sin()).sin();
            let sub = (m.bass.1 * TAU).sin();
            bass_sig = (fm * 0.72 + sub * 0.28) * 0.25 * env;
        }

        // 5. CPS-1 style drum kit (kick, gated snare, closed/open hat, tom, section crash).
        let (kind, t) = m.drum;
        let hp_hiss = hiss - m.prev_hiss;
        m.prev_hiss = hiss;
        m.drum.1 += dt;
        let mut snare_sig = 0.0;
        let drum_sig = match kind {
            b'k' if t < 0.14 => {
                let drop = (-t * 28.0).exp();
                let body = (TAU * (42.0 * t + (165.0 - 42.0) / 28.0 * (1.0 - drop))).sin();
                let click = if t < 0.004 { hiss * 0.24 * (1.0 - t / 0.004) } else { 0.0 };
                body * 0.40 * (-t * 16.0).exp() + click
            }
            b's' if t < 0.16 => {
                let body = (TAU * (195.0 * t - 360.0 * t * t)).sin() * 0.18 * (-t * 26.0).exp();
                let gate = if t < 0.09 { (-t * 12.0).exp() } else { (-t * 36.0).exp() };
                let wires = hp_hiss * 0.20 * gate;
                snare_sig = body + wires;
                snare_sig
            }
            b'h' if t < 0.045 => {
                let metal = (t * TAU * 6200.0).sin() * 0.3 + (t * TAU * 9130.0).sin() * 0.25;
                (hp_hiss * 0.12 + metal * 0.06) * (-t * 72.0).exp()
            }
            b'o' if t < 0.18 => {
                let metal = (t * TAU * 5900.0).sin() * 0.28 + (t * TAU * 8740.0).sin() * 0.24;
                (hp_hiss * 0.11 + metal * 0.05) * (-t * 16.0).exp()
            }
            b't' if t < 0.16 => {
                let drop = (-t * 18.0).exp();
                let tom = (TAU * (92.0 * t + (210.0 - 92.0) / 18.0 * (1.0 - drop))).sin();
                tom * 0.28 * (-t * 13.0).exp()
            }
            _ => 0.0,
        };

        let crash_sig = if m.crash_t < 0.65 {
            let ct = m.crash_t;
            m.crash_t += dt;
            let metal = (ct * TAU * 4850.0).sin() * 0.25 + (ct * TAU * 7430.0).sin() * 0.20;
            (hp_hiss * 0.14 + metal * 0.06) * (-ct * 4.8).exp()
        } else {
            0.0
        };

        // 6. Slapback stereo-feeling echo (~280 ms) on lead, harmony & snare.
        let delayed = self.delay_buf[self.delay_idx];
        self.delay_lp += (delayed - self.delay_lp) * 0.32;
        let send = lead_sig * 0.6 + harmony_sig * 0.7 + snare_sig * 0.35;
        self.delay_buf[self.delay_idx] = (send + self.delay_lp * 0.26).clamp(-1.5, 1.5);
        self.delay_idx = (self.delay_idx + 1) % DELAY_LEN;

        lead_sig + harmony_sig + chord_sig + bass_sig + drum_sig + crash_sig + self.delay_lp * 0.22
    }

    pub fn render_frame(&mut self, out: &mut [f32; SAMPLES_PER_FRAME]) {
        let step = 1.0 / SAMPLE_RATE as f32;
        for sample in out.iter_mut() {
            let music_active = self.bgm_enabled && self.music.is_some();
            let active = music_active || !self.effects.is_empty() || self.voice.is_some();
            if !active {
                *sample = 0.0;
                continue;
            }
            let target_duck = if self.voice.is_some() { 0.42 } else { 1.0 };
            self.duck_gain += (target_duck - self.duck_gain) * 0.0025;
            let mut mix = if music_active {
                self.music_sample() * 0.86 * self.duck_gain
            } else {
                0.0
            };
            let hiss = self.hiss();
            for p in &mut self.effects {
                if p.delay > 0.0 {
                    p.delay -= step;
                    continue;
                }
                let e = p.effect;
                let k = (p.t / e.seconds).min(1.0);
                let freq = e.from + (e.to - e.from) * k;
                p.phase += freq * step;
                let hp = hiss - p.prev_noise;
                p.prev_noise = hiss;
                p.low += (hiss - p.low) * e.bright.max(0.05);

                let sig = match e.kind {
                    EffectKind::Tone => soft_bell(p.phase, p.t) * e.tone,
                    EffectKind::AirWhoosh => {
                        let env = (k / 0.18).min(1.0) * (1.0 - k).powf(1.2);
                        p.f1.band_pass(hiss, freq.clamp(160.0, 4200.0), 1.8) * e.noise * env
                    }
                    EffectKind::Impact => {
                        // Punchy exponential sub-thump + crisp transient crack + shaped slap noise.
                        let thump = (p.phase * TAU).sin() * (-p.t * 22.0).exp() * e.tone;
                        let crack = if p.t < 0.012 { hp * e.noise * 1.15 * (1.0 - p.t / 0.012) } else { 0.0 };
                        let slap = p.low * e.noise * (-p.t * 16.0).exp();
                        thump + crack + slap
                    }
                    EffectKind::Guard => {
                        let env = (-p.t * 36.0).exp();
                        let clack = (p.phase * TAU).sin() * 0.65 + (p.phase * 2.41 * TAU).sin() * 0.35;
                        clack * e.tone * env + p.f1.band_pass(hp, freq.clamp(400.0, 3800.0), 3.2) * e.noise * env
                    }
                    EffectKind::VoiceGrunt => {
                        // Dual-formant glottal vocal synth (real kiai/groan tone, no Atari square).
                        let atk = (p.t / 0.012).min(1.0);
                        let env = atk * (1.0 - k).powf(0.85);
                        let saw = p.phase.fract() * 2.0 - 1.0;
                        let src = saw * 0.78 + hiss * e.noise;
                        let form1 = p.f1.band_pass(src, 590.0 + (1.0 - k) * 90.0, 4.2);
                        let form2 = p.f2.band_pass(src, 1140.0 + (1.0 - k) * 160.0, 5.0);
                        (form1 * 0.68 + form2 * 0.42) * e.tone * env * 2.2
                    }
                };
                mix += sig;
                p.t += step;
            }
            self.effects.retain(|p| p.t < p.effect.seconds);

            if let Some((clip, at)) = &mut self.voice {
                let i = *at as usize;
                if i < clip.len() {
                    // Linear-interpolated 22.05 kHz speech playback (clean highs, zero aliasing).
                    let frac = *at - i as f32;
                    let s0 = clip[i];
                    let s1 = clip.get(i + 1).copied().unwrap_or(0.0);
                    mix += (s0 + (s1 - s0) * frac) * 0.74;
                    *at += 22_050.0 / SAMPLE_RATE as f32;
                } else {
                    self.voice = None;
                }
            }
            // Warm analog-style soft clipping master bus.
            *sample = (mix * 1.15).tanh();
        }
    }
}
