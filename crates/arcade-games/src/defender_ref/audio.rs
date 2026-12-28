//! Native Defender sound board model.
//!
//! The arcade sound board is a single 8-bit DAC driven by one small program at a
//! time: every new sound command *replaces* whatever was playing. This module keeps
//! that behaviour (one voice, priority-gated command sequences) and synthesizes each
//! effect procedurally. All constants were fitted to recordings of the original
//! machine (pitch contours, noise clock rates, durations); no ROM data is used.

pub const SAMPLE_RATE: u32 = 44_100;
/// Arcade video refresh: 8 MHz / (512 * 260).
pub const FRAME_RATE: f64 = 8_000_000.0 / (512.0 * 260.0);
/// Samples per video frame (44_100 / 60.096 rounded).
pub const SAMPLES_PER_FRAME: usize = 734;

const OVERSAMPLE: usize = 4;
const FS: f32 = (SAMPLE_RATE as usize * OVERSAMPLE) as f32;
const DT: f32 = 1.0 / FS;
/// Output level of a full-scale DAC swing.
const DAC_GAIN: f32 = 0.55;

/// Game-level sound events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Coin,
    GameStart,
    Laser,
    /// Generic explosion burst (shot down bombs, human deaths).
    EnemyExplosion,
    LanderHit,
    AbductorHit,
    MutantHit,
    BomberHit,
    PodHit,
    SwarmerHit,
    LanderShot,
    MutantShot,
    SwarmerShot,
    SmartBomb,
    Hyperspace,
    WarpIn,
    AbductAlert,
    Mutate,
    HumanoidCatch,
    HumanoidDrop,
    PlanetExplosion,
    PlayerDeath,
    ExtraLife,
}

/// Individual sound-board programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cmd {
    Coin,
    Start,
    Laser,
    Blast,
    Cannon,
    Thrust,
    Appear,
    LanderHit,
    AbductorHit,
    BomberHit,
    PodHit,
    SwarmerHit,
    LanderShot,
    MutantShot,
    SwarmerShot,
    Grab,
    Mutate,
    Catch,
    Land,
    Bonus,
}

/// Priority, frames during which lower priorities are locked out, and
/// `(frame offset, command)` steps.
type Sequence = (u8, u16, &'static [(u16, Cmd)]);

fn sequence(kind: SfxKind) -> Sequence {
    use Cmd::*;
    match kind {
        SfxKind::Coin => (250, 60, &[(0, Coin)]),
        SfxKind::GameStart => (250, 120, &[(0, Start)]),
        SfxKind::ExtraLife => (240, 96, &[(0, Bonus)]),
        SfxKind::PlayerDeath => (
            235,
            120,
            &[(0, Blast), (1, Blast), (9, Blast), (17, Cannon)],
        ),
        SfxKind::PlanetExplosion => (
            245,
            130,
            &[
                (0, Blast), (4, Blast), (8, Blast), (12, Blast), (16, Blast), (20, Blast),
                (24, Blast), (28, Blast), (33, Blast), (40, Blast), (45, Blast), (51, Blast),
                (59, Blast), (66, Blast), (75, Blast), (82, Blast), (95, Blast), (101, Blast),
                (107, Cannon), (117, Cannon),
            ],
        ),
        SfxKind::SmartBomb => (
            230,
            60,
            &[
                (0, Blast), (4, Blast), (8, Blast), (12, Blast), (16, Blast), (20, Blast),
                (24, Cannon),
            ],
        ),
        SfxKind::HumanoidCatch => (225, 30, &[(0, Catch), (10, Catch), (20, Catch)]),
        SfxKind::HumanoidDrop => (225, 26, &[(0, Land)]),
        SfxKind::AbductAlert => (220, 40, &[(0, Grab)]),
        SfxKind::Mutate => (
            220,
            30,
            &[
                (0, Cmd::Mutate), (2, Cmd::Mutate), (4, Cmd::Mutate), (6, Cmd::Mutate),
                (8, Cmd::Mutate), (11, Blast),
            ],
        ),
        SfxKind::PodHit => (215, 22, &[(0, Cmd::PodHit)]),
        SfxKind::LanderHit => (210, 21, &[(0, Cmd::LanderHit)]),
        SfxKind::AbductorHit => (210, 21, &[(0, Cmd::AbductorHit)]),
        SfxKind::BomberHit => (210, 21, &[(0, Cmd::BomberHit)]),
        SfxKind::SwarmerHit => (210, 21, &[(0, Cmd::SwarmerHit)]),
        SfxKind::MutantHit => (210, 21, &[(0, Cannon)]),
        SfxKind::EnemyExplosion => (208, 16, &[(0, Blast)]),
        SfxKind::WarpIn | SfxKind::Hyperspace => (208, 30, &[(0, Appear)]),
        SfxKind::Laser => (205, 16, &[(0, Cmd::Laser)]),
        SfxKind::LanderShot => (200, 8, &[(0, Cmd::LanderShot)]),
        SfxKind::MutantShot => (200, 8, &[(0, Cmd::MutantShot)]),
        SfxKind::SwarmerShot => (200, 8, &[(0, Cmd::SwarmerShot)]),
    }
}

/// The one sound program currently running on the board.
struct Voice {
    cmd: Cmd,
    t: f32,
    phase: f32,
    phase2: f32,
    level: f32,
    target: f32,
    index: usize,
    next_edge: f32,
}

/// Complete real-time Defender sound board.
pub struct DefenderAudio {
    lfsr: u32,
    voice: Option<Voice>,
    seq: Option<(Sequence, u16, usize)>,
    thrust: bool,
    dc: f32,
}

impl Default for DefenderAudio {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Piecewise-linear lookup in a `(time, value)` contour.
fn contour(points: &[(f32, f32)], t: f32) -> f32 {
    for w in points.windows(2) {
        if t < w[1].0 {
            return lerp(w[0].1, w[1].1, (t - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    points.last().map_or(0.0, |p| p.1)
}

/// Sine quantized to `steps` holds per cycle, like a short DAC wavetable.
#[inline]
fn stepped_sine(phase: f32, steps: f32) -> f32 {
    ((phase * steps).floor() / steps * std::f32::consts::TAU).sin()
}

#[inline]
fn square(phase: f32) -> f32 {
    if phase.fract() < 0.5 { 1.0 } else { -1.0 }
}

impl DefenderAudio {
    pub fn new() -> Self {
        Self {
            lfsr: 0x3A5E7,
            voice: None,
            seq: None,
            thrust: false,
            dc: 0.0,
        }
    }

    pub fn stop_all(&mut self) {
        self.voice = None;
        self.seq = None;
        self.thrust = false;
    }

    /// Engine rumble; plays whenever nothing more important owns the board.
    pub fn set_thrust(&mut self, active: bool) {
        self.thrust = active;
        if !active && matches!(&self.voice, Some(v) if v.cmd == Cmd::Thrust) {
            self.voice = None;
        }
    }

    /// Requests a sound; lower-priority requests are dropped while a more
    /// important sequence still owns the board, exactly like the arcade.
    pub fn play_sfx(&mut self, sfx: SfxKind) {
        let new = sequence(sfx);
        if let Some((cur, _, _)) = &self.seq {
            if cur.0 > new.0 {
                return;
            }
        }
        self.seq = Some((new, 0, 0));
        self.advance_sequence(false);
    }

    fn advance_sequence(&mut self, tick: bool) {
        let mut start = None;
        let mut done = false;
        if let Some((seq, frame, step)) = &mut self.seq {
            if tick {
                *frame += 1;
            }
            while *step < seq.2.len() && seq.2[*step].0 <= *frame {
                start = Some(seq.2[*step].1);
                *step += 1;
            }
            done = *step >= seq.2.len() && *frame >= seq.1;
        }
        if let Some(cmd) = start {
            self.start(cmd);
        }
        if done {
            self.seq = None;
        }
    }

    fn start(&mut self, cmd: Cmd) {
        self.voice = Some(Voice {
            cmd,
            t: 0.0,
            phase: 0.0,
            phase2: 0.0,
            level: 1.0,
            target: 0.0,
            index: 0,
            next_edge: 0.0,
        });
    }

    #[inline]
    fn next_bit(&mut self) -> bool {
        let bit = ((self.lfsr >> 17) ^ (self.lfsr >> 10)) & 1;
        self.lfsr = ((self.lfsr << 1) | bit) & 0x3FFFF;
        if self.lfsr == 0 {
            self.lfsr = 0x1A2B3;
        }
        bit != 0
    }

    #[inline]
    fn next_rand(&mut self) -> f32 {
        let mut v = 0u32;
        for _ in 0..8 {
            v = (v << 1) | self.next_bit() as u32;
        }
        v as f32 / 127.5 - 1.0
    }

    /// Random toggling whose clock period follows `period(t)` (seconds).
    #[inline]
    fn clocked_noise(&mut self, v: &mut Voice, period: f32) -> f32 {
        if v.t >= v.next_edge {
            v.next_edge = v.t + period.max(20e-6);
            if self.next_bit() {
                v.level = -v.level;
            }
        }
        v.level
    }

    /// Random targets approached at a constant slew rate (full scales / second).
    #[inline]
    fn slewed_noise(&mut self, v: &mut Voice, slope: f32) -> f32 {
        if v.index == 0 {
            v.index = 1;
            v.level = 0.0;
            v.target = self.next_rand();
        }
        let step = slope * DT;
        if (v.target - v.level).abs() <= step {
            v.level = v.target;
            v.target = self.next_rand();
        } else {
            v.level += step * (v.target - v.level).signum();
        }
        v.level
    }

    /// Renders one oversampled DAC sample, or `None` once the program has ended.
    fn render(&mut self, v: &mut Voice) -> Option<f32> {
        let t = v.t;
        let out = match v.cmd {
            // Noise programs: clock period squared changes linearly with time.
            Cmd::Laser => {
                if t > 4.4 {
                    return None;
                }
                self.clocked_noise(v, (3.0e-9 + 0.52e-6 * t).sqrt()) * (-t / 3.5).exp()
            }
            Cmd::Blast => {
                if t > 0.70 {
                    return None;
                }
                self.clocked_noise(v, (1.6e-9 + 4.1e-6 * t).sqrt())
            }
            Cmd::Appear => {
                if t > 1.07 {
                    return None;
                }
                self.clocked_noise(v, (1.72e-6 - 1.6e-6 * t).max(1.0e-9).sqrt())
            }
            Cmd::LanderShot => {
                if t > 0.17 {
                    return None;
                }
                let n = self.clocked_noise(v, (4.0e-9 + 0.15e-6 * t).sqrt());
                n * if t < 0.026 { 0.05 } else { 0.92 }
            }
            Cmd::Thrust => self.slewed_noise(v, 800.0),
            Cmd::Cannon => {
                if t > 1.9 {
                    return None;
                }
                // Every new target draws its own slew rate: uniformly fast at first,
                // then anything from a crawl to a snap.
                let previous = v.target;
                let slope = v.phase2.max(60.0);
                let out = self.slewed_noise(v, slope);
                if v.target != previous {
                    let spread = lerp(2.0, 4.6, (t - 0.05) / 0.06);
                    let draw = self.next_rand() * 0.5 + 0.5;
                    let top = lerp(20_000.0, 6_000.0, (t - 0.05) / 0.35);
                    v.phase2 = top * (-spread * draw).exp();
                }
                out * lerp(1.0, 0.0, (t - 1.2) / 0.7)
            }

            // Four echoes of a falling run of single sine cycles.
            Cmd::LanderHit => {
                let echo = (t / 0.150) as u32;
                if echo > 3 {
                    return None;
                }
                let local = t - echo as f32 * 0.150;
                let f = contour(
                    &[(0.0, 400.0), (0.006, 300.0), (0.012, 168.0), (0.045, 128.0),
                      (0.075, 102.0), (0.110, 80.0), (0.135, 55.0), (0.15, 24.0)],
                    local,
                );
                v.phase += f * DT;
                (v.phase * std::f32::consts::TAU).sin() * (1.0 - 0.25 * echo as f32)
            }
            // Detuned square oscillators sliding down, each echo entering later.
            Cmd::AbductorHit => {
                if t > 4.4 {
                    return None;
                }
                let mut sum = 0.0;
                for (k, w) in [0.5f32, 0.25, 0.125, 0.0625].iter().enumerate() {
                    let tk = t - k as f32 * 0.33;
                    if tk > 0.0 {
                        // Integral of f(t) = 1118 * (1 - t / 3.8)
                        let te = tk.min(3.75);
                        sum += w * square(1118.0 * (te - te * te / 7.6));
                    }
                }
                sum
            }
            // Eight fading repeats of a square wave collapsing from ~3 kHz to 90 Hz.
            Cmd::BomberHit => {
                let echo = (t / 0.151) as u32;
                if echo > 7 {
                    return None;
                }
                let local = t - echo as f32 * 0.151;
                let period = contour(
                    &[(0.0, 0.31e-3), (0.004, 0.42e-3), (0.008, 0.72e-3), (0.012, 1.25e-3),
                      (0.022, 2.3e-3), (0.045, 3.5e-3), (0.075, 5.3e-3), (0.11, 8.6e-3),
                      (0.151, 11.0e-3)],
                    local,
                );
                v.phase += DT / period;
                square(v.phase) * (1.0 - 0.12 * echo as f32)
            }
            // Long, slowly decaying stepped sine with a faint slower partner.
            Cmd::PodHit => {
                if t > 4.4 {
                    return None;
                }
                v.phase += lerp(145.0, 140.5, t / 1.0) * DT;
                v.phase2 += 48.2 * DT;
                (0.93 * stepped_sine(v.phase, 16.0) + 0.07 * square(v.phase2))
                    * lerp(1.0, 0.25, t / 4.4)
            }
            // Twelve pairs of shrinking bursts. Within a burst the wave keeps widening;
            // the DAC then freezes for 8 ms (low) or 34 ms (high) before the next one.
            Cmd::SwarmerHit => {
                const BURST_MS: [f32; 12] =
                    [61.0, 50.0, 41.0, 34.0, 28.0, 23.0, 18.0, 13.5, 9.0, 6.0, 3.0, 1.5];
                let mut local = t * 1000.0 - 26.0;
                if local < 0.0 {
                    return Self::held(v, -0.7);
                }
                let mut state = None;
                for ms in BURST_MS {
                    if local < ms {
                        state = Some((local, true));
                        break;
                    }
                    if local < ms + 8.0 {
                        return Self::held(v, -0.97);
                    }
                    local -= ms + 8.0;
                    if local < ms {
                        state = Some((local, false));
                        break;
                    }
                    if local < ms + 34.0 {
                        return Self::held(v, 0.92);
                    }
                    local -= ms + 34.0;
                }
                let (ms, dense) = state?;
                if v.phase2 != 1.0 {
                    v.phase2 = 1.0;
                    v.phase = 0.0;
                }
                v.phase += DT / (2.5e-3 + 0.083e-3 * ms);
                Self::overflowed_wave(v.phase.fract(), dense)
            }
            // 36-step waveform whose period grows with sqrt(time).
            Cmd::MutantShot => {
                if t > 4.4 {
                    return None;
                }
                const W: [f32; 36] = [
                    1.0, -1.0, 0.0, 0.0, -0.5, -1.0, -0.5, 0.0, -1.0, 0.8, -0.9, -0.2,
                    -0.8, -0.3, -1.0, -1.0, -0.5, -0.5, -0.5, -0.5, -0.5, -0.5, -0.5, -0.5,
                    -1.0, -1.0, -0.5, 0.0, -1.0, 0.9, -1.0, 0.0, -0.1, 0.7, -0.1, -0.6,
                ];
                v.phase += DT / (2.0e-7 + 1.145e-4 * t).sqrt();
                W[(v.phase.fract() * 36.0) as usize % 36]
            }
            // Six falling pitch steps, repeated with a gentle decay.
            Cmd::SwarmerShot => {
                if t > 0.60 {
                    return None;
                }
                const F: [f32; 6] = [660.0, 640.0, 616.0, 597.0, 579.0, 562.0];
                v.phase += F[(t / 0.0164) as usize % 6] * DT;
                let x = v.phase.fract();
                let w = match (x * 10.0) as usize {
                    0..=2 => 0.5,
                    3 => 0.76,
                    4 => 0.5,
                    5 => -0.1,
                    6 => -0.55,
                    7 | 8 => -0.85,
                    _ => -0.4,
                };
                w * lerp(1.0, 0.62, t / 0.60)
            }
            // Warbling abduction alarm: stepped arpeggio, harsher as it repeats.
            Cmd::Grab => {
                if t > 0.83 {
                    return None;
                }
                const F: [f32; 6] = [800.0, 735.0, 682.0, 636.0, 562.0, 738.0];
                let harsh = ((t - 0.045) / 0.15).clamp(0.0, 1.0);
                v.phase += F[(t / 0.0075) as usize % 6] * DT;
                let p = v.phase * std::f32::consts::TAU;
                let soft = 0.45 * p.sin() + 0.4 * (2.0 * p + 0.8).sin();
                let hard = (0.5 * p.sin() + 0.8 * (3.0 * p).sin() + 0.6 * (5.0 * p + 1.0).sin())
                    .clamp(-1.0, 1.0);
                lerp(soft, hard, harsh) * if (0.12..0.4).contains(&t) { 1.0 } else { 0.75 }
            }
            // Two narrow pulse trains: one steady at 248 Hz, one sliding 248 -> 126 Hz.
            Cmd::Mutate => {
                if t > 4.0 {
                    return None;
                }
                v.phase += 124.0 * DT;
                let slide = (t / 0.42).fract();
                v.phase2 += lerp(124.0, 63.0, slide.sqrt()) * 2.0 * DT;
                if v.phase.fract() < 0.10 || v.phase2.fract() < 0.10 { 1.0 } else { -1.0 }
            }
            // Rising chirp; period shrinks linearly 3.7 ms -> 0.9 ms.
            Cmd::Catch => {
                if t > 0.23 {
                    return None;
                }
                v.phase += DT / lerp(3.72e-3, 0.88e-3, t / 0.235);
                stepped_sine(v.phase, 8.0) * 0.98
            }
            // Asymmetric square waves: each half-period has its own contour (seconds).
            Cmd::Land => {
                if t > 2.64 {
                    return None;
                }
                let hi = contour(&[(0.0, 1895e-6), (0.3, 1760e-6), (0.6, 1450e-6), (0.85, 1000e-6),
                    (0.95, 420e-6), (1.2, 380e-6), (1.5, 640e-6), (2.0, 830e-6), (2.64, 1080e-6)], t);
                let lo = contour(&[(0.0, 640e-6), (2.64, 50e-6)], t);
                Self::toggler(v, hi, lo)
            }
            Cmd::Bonus => {
                if t > 4.4 {
                    return None;
                }
                let a = contour(&[(0.0, 625e-6), (4.4, 120e-6)], t);
                let b = 290e-6 + 1000e-6 * (t / 1.25).fract();
                Self::toggler(v, a, b)
            }
            // One cosine cycle per 12.2 ms, paused for 6.5 ms partway through. A coarse
            // 12-level copy of it is mixed in ever more strongly, then faded back out;
            // the sum overflows 8 bits, which is what makes the tune buzz.
            Cmd::Start => {
                if t > 3.13 {
                    return None;
                }
                let mix = if t < 1.55 { -0.9 * t } else { (0.19 + 0.9 * (2.98 - t)).max(0.0) };
                let grain = t % 0.012_208;
                let pulse = if grain < 0.00148 { grain } else { (grain - 0.0065).max(0.00148) };
                let swing = 0.5 - 0.5 * (pulse / 0.005_708 * std::f32::consts::TAU).cos();
                (1.4 * swing + mix * (swing * 11.8).floor()).rem_euclid(2.0) - 1.0
            }
            // 58 Hz pulse whose width swells and shrinks.
            Cmd::Coin => {
                if t > 2.26 {
                    return None;
                }
                v.phase += 58.0 * DT;
                let width = 0.04 + 0.46 * (1.0 - (t - 1.13).abs() / 1.13);
                if v.phase.fract() < width { -1.0 } else { 1.0 }
            }
        };
        v.t += DT;
        Some(out)
    }

    /// Keeps the DAC at `level` and re-arms the wave phase for the next burst.
    #[inline]
    fn held(v: &mut Voice, level: f32) -> Option<f32> {
        v.phase2 = 0.0;
        v.t += DT;
        Some(level)
    }

    /// One cycle of an over-amplified wave that flickers wherever it overflows.
    fn overflowed_wave(x: f32, dense: bool) -> f32 {
        let low = if dense { 0.35 } else { 0.16 };
        if x < low {
            return -0.97;
        }
        let y = (x - low) / (1.0 - low);
        let edge = y.min(1.0 - y);
        if dense {
            let duty = if edge < 0.18 { 0.45 } else { 0.16 };
            let teeth = if edge < 0.18 { 18.0 } else { 9.0 };
            if (y * teeth).fract() < duty { -0.9 } else { 0.92 }
        } else if edge < 0.09 {
            if (edge / 0.036).fract() < 0.5 { 0.95 } else { -0.95 }
        } else {
            0.76 + 0.17 * (y * std::f32::consts::TAU).cos()
        }
    }

    #[inline]
    fn toggler(v: &mut Voice, hi: f32, lo: f32) -> f32 {
        if v.t >= v.next_edge {
            v.level = -v.level;
            v.next_edge = v.t + if v.level > 0.0 { hi } else { lo };
        }
        v.level
    }

    /// Synthesizes one video frame of audio into `out`.
    pub fn step_frame_audio(&mut self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(SAMPLES_PER_FRAME);

        for _ in 0..SAMPLES_PER_FRAME {
            let mut acc = 0.0f32;
            for _ in 0..OVERSAMPLE {
                if let Some(mut v) = self.voice.take() {
                    if let Some(s) = self.render(&mut v) {
                        acc += s;
                        self.voice = Some(v);
                    }
                }
            }
            let raw = acc / OVERSAMPLE as f32;
            // AC coupling of the amplifier stage.
            self.dc += (raw - self.dc) * 0.0015;
            out.push(((raw - self.dc) * DAC_GAIN).clamp(-1.0, 1.0));
        }

        self.advance_sequence(true);
        if self.thrust
            && self.seq.is_none()
            && !matches!(&self.voice, Some(v) if v.cmd == Cmd::Thrust)
        {
            self.start(Cmd::Thrust);
        }
    }
}
