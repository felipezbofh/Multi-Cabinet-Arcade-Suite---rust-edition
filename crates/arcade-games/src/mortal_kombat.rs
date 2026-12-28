//! Standalone native Rust Mortal Kombat II (400x254) integrated from `/Users/felipe/Downloads/Mortal-Kombat`.

use crate::common::{wants_start, ScoreTracker};
use crate::mk_ref::engine::{FighterPad, GameInputs, GameMode, MortalKombatGame as RefMk};
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;
const MK_SAMPLE_RATE: u32 = 44_100;

pub struct MortalKombatGame {
    inner: RefMk,
    tracker: ScoreTracker,
    accum: f32,
}

impl Default for MortalKombatGame {
    fn default() -> Self {
        Self::new()
    }
}

impl MortalKombatGame {
    pub fn new() -> Self {
        Self {
            inner: RefMk::new(true),
            tracker: ScoreTracker::default(),
            accum: 0.0,
        }
    }

    fn push_pcm(src: &[f32], target_rate: u32, dst: &mut Vec<f32>) {
        if src.is_empty() {
            return;
        }
        if target_rate == MK_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / MK_SAMPLE_RATE as f64;
        let out_len = ((src.len() as f64) * ratio).round().max(1.0) as usize;
        let last = src.len() - 1;
        for i in 0..out_len {
            let pos = (i as f64) / ratio;
            let idx = (pos.floor() as usize).min(last);
            let next = (idx + 1).min(last);
            let frac = (pos - idx as f64) as f32;
            dst.push(src[idx] + (src[next] - src[idx]) * frac);
        }
    }
}

impl ArcadeGame for MortalKombatGame {
    fn id(&self) -> GameId {
        GameId::MortalKombat
    }

    fn reset(&mut self) {
        self.inner = RefMk::new(true);
        self.tracker.reset();
        self.accum = 0.0;
    }

    fn update(&mut self, ctx: &mut GameContext<'_>) -> FrameStatus {
        let mut steps = 0usize;
        if (ctx.dt - STEP_DT).abs() < 0.001 && self.accum < STEP_DT {
            self.accum = STEP_DT;
        } else {
            self.accum = (self.accum + ctx.dt.min(0.1)).min(0.1);
        }

        while self.accum + 1e-6 >= STEP_DT && steps < 4 {
            self.accum -= STEP_DT;
            let in_attract = self.inner.mode == GameMode::Attract;
            let first_step = steps == 0;
            let start2 = first_step && ctx.p2_input.start_just;
            let start1 = (in_attract && first_step && !start2 && wants_start(ctx))
                || (!in_attract && first_step && ctx.input.start_just);

            let inp = ctx.input;
            let p2 = ctx.p2_input;
            let inputs = GameInputs {
                p1: FighterPad {
                    left: inp.left || inp.axis_x < -0.35,
                    right: inp.right || inp.axis_x > 0.35,
                    up: inp.up || inp.axis_y < -0.35,
                    down: inp.down || inp.axis_y > 0.35,
                    hp: !in_attract && (inp.action1 || inp.pointer_click),
                    lp: !in_attract && inp.alt_left,
                    blk: !in_attract && (inp.action3 || inp.trigger_l > 0.4),
                    hk: !in_attract && inp.action2,
                    lk: !in_attract && (inp.action4 || inp.alt_right || inp.trigger_r > 0.4),
                },
                p2: FighterPad {
                    left: p2.left || p2.axis_x < -0.35,
                    right: p2.right || p2.axis_x > 0.35,
                    up: p2.up || p2.axis_y < -0.35,
                    down: p2.down || p2.axis_y > 0.35,
                    hp: !in_attract && p2.action1,
                    lp: !in_attract && p2.alt_left,
                    blk: !in_attract && p2.action3,
                    hk: !in_attract && p2.action2,
                    lk: !in_attract && (p2.action4 || p2.alt_right),
                },
                start1,
                start2,
                coin1: false,
                coin2: false,
            };

            self.inner.step_frame(inputs);
            Self::push_pcm(&self.inner.audio_samples, ctx.sample_rate, ctx.pcm_out);
            steps += 1;
        }

        let in_game = self.inner.mode != GameMode::Attract;
        let lives = if self.inner.mode == GameMode::Continue { 0 } else { 1 };
        self.tracker.build_status(
            u64::from(self.inner.score),
            (self.inner.ladder_pos as u32) + 1,
            lives,
            in_game,
        )
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.inner.framebuffer.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.inner.framebuffer);
        }
    }
}
