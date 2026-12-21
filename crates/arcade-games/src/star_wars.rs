//! Standalone native Rust 3D Color-Vector Star Wars (768x640) integrated from
//! `/Users/felipe/Downloads/starwars_rust` with 2-pass Apple Metal Amplifone phosphor
//! & 13-tap RGB bloom compute offload (`starwars_ref::gpu::GpuAccelerator`).

use crate::common::{wants_start, ScoreTracker};
use crate::starwars_ref::engine::{GameInputs, GameState, StarWarsGame as RefStarWars};
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;
const STARWARS_SAMPLE_RATE: u32 = 44_100;

pub struct StarWarsGame {
    inner: RefStarWars,
    tracker: ScoreTracker,
    accum: f32,
}

impl Default for StarWarsGame {
    fn default() -> Self {
        Self::new()
    }
}

impl StarWarsGame {
    pub fn new() -> Self {
        Self {
            inner: RefStarWars::new(true),
            tracker: ScoreTracker::default(),
            accum: 0.0,
        }
    }

    fn push_pcm(src: &[f32], target_rate: u32, dst: &mut Vec<f32>) {
        if src.is_empty() {
            return;
        }
        if target_rate == STARWARS_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / STARWARS_SAMPLE_RATE as f64;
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

impl ArcadeGame for StarWarsGame {
    fn id(&self) -> GameId {
        GameId::StarWars
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefStarWars::new(true);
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
            let in_attract = self.inner.state == GameState::Attract;
            let first_step = steps == 0;
            let start2 = in_attract && first_step && ctx.p2_input.start_just;
            let start1 = (in_attract && first_step && !start2 && wants_start(ctx))
                || (!in_attract && first_step && ctx.input.start_just);

            let inp = ctx.input;
            let pointer_norm = if !in_attract && inp.pointer_active {
                Some((
                    (inp.pointer_x * 0.5 + 0.5).clamp(0.0, 1.0),
                    (inp.pointer_y * 0.5 + 0.5).clamp(0.0, 1.0),
                ))
            } else {
                None
            };

            let inputs = GameInputs {
                aim_dx: inp.axis_x.clamp(-1.0, 1.0),
                aim_dy: (-inp.axis_y).clamp(-1.0, 1.0),
                pointer_norm,
                left: inp.left || inp.axis_x < -0.35,
                right: inp.right || inp.axis_x > 0.35,
                up: inp.up || inp.axis_y < -0.35,
                down: inp.down || inp.axis_y > 0.35,
                fire: !in_attract && (inp.action1 || inp.pointer_click),
                torpedo: !in_attract && (inp.action2 || inp.action3 || inp.pointer_right_click),
                coin1: false,
                coin2: false,
                start1,
                start2,
            };

            self.inner.step_frame(inputs);
            Self::push_pcm(&self.inner.last_audio_samples, ctx.sample_rate, ctx.pcm_out);
            steps += 1;
        }

        let in_game = self.inner.state != GameState::Attract;
        self.tracker.build_status(
            u64::from(self.inner.score),
            self.inner.wave.max(1),
            self.inner.shields,
            in_game,
        )
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.inner.framebuffer.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.inner.framebuffer);
        }
    }
}
