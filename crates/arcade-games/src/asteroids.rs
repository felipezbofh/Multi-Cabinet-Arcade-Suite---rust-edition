//! Standalone native Rust Asteroids (1024x768) integrated from `/Users/felipe/Downloads/asteroids`
//! with Apple Metal GPU phosphor decay & P4 tonemap compute offload (`gpu_shared::GpuAccelerator`).

use crate::asteroids_ref::audio::SAMPLE_RATE as ASTEROIDS_SAMPLE_RATE;
use crate::asteroids_ref::engine::{AsteroidsGame as RefAsteroids, GameInputs, GameMode};
use crate::common::{wants_start, ScoreTracker};
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;

pub struct AsteroidsGame {
    inner: RefAsteroids,
    tracker: ScoreTracker,
    accum: f32,
}

impl Default for AsteroidsGame {
    fn default() -> Self {
        Self::new()
    }
}

impl AsteroidsGame {
    pub fn new() -> Self {
        Self {
            inner: RefAsteroids::new(true),
            tracker: ScoreTracker::default(),
            accum: 0.0,
        }
    }

    fn push_pcm(src: &[f32], target_rate: u32, dst: &mut Vec<f32>) {
        if src.is_empty() {
            return;
        }
        if target_rate == ASTEROIDS_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / ASTEROIDS_SAMPLE_RATE as f64;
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

impl ArcadeGame for AsteroidsGame {
    fn id(&self) -> GameId {
        GameId::Asteroids
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefAsteroids::new(true);
        self.inner.high_score = hi;
        self.tracker.reset();
        self.accum = 0.0;
    }

    fn update(&mut self, ctx: &mut GameContext<'_>) -> FrameStatus {
        let ext_hi = ctx.high_score.min(u32::MAX as u64) as u32;
        if ext_hi > self.inner.high_score {
            self.inner.high_score = ext_hi;
        }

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
            let start2 = in_attract && first_step && ctx.p2_input.start_just;
            let start1 = in_attract && first_step && !start2 && wants_start(ctx);

            let inp = ctx.input;
            let p2 = ctx.p2_input;
            let inputs = GameInputs {
                rotate_left: inp.left || inp.axis_x < -0.35,
                rotate_right: inp.right || inp.axis_x > 0.35,
                thrust: inp.up || inp.axis_y < -0.35 || inp.action2 || inp.trigger_r > 0.4,
                fire: !in_attract && (inp.action1 || inp.pointer_click),
                hyperspace: !in_attract && (inp.down || inp.action3 || inp.action4),
                p2_rotate_left: p2.left || p2.axis_x < -0.35,
                p2_rotate_right: p2.right || p2.axis_x > 0.35,
                p2_thrust: p2.up || p2.axis_y < -0.35 || p2.action2,
                p2_fire: !in_attract && p2.action1,
                p2_hyperspace: !in_attract && (p2.down || p2.action3 || p2.action4),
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
        let cur = self.inner.cur_player();
        self.tracker.build_status(
            u64::from(cur.score),
            u32::from(cur.wave.max(1)),
            i32::from(cur.lives),
            in_game,
        )
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.inner.framebuffer.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.inner.framebuffer);
        }
    }
}
