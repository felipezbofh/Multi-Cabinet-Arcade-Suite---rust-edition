//! Standalone native Rust Dingo Dash (960x540) integrated from `/Users/felipe/src/arcade/Dingo_Dash_II`.

use crate::common::{wants_start, ScoreTracker};
use crate::dingo_ref::game::{DingoGame, DingoInput, GameState};
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;

pub struct DingoDashGame {
    inner: DingoGame,
    tracker: ScoreTracker,
    accum: f32,
    prev_jump_held: bool,
}

impl Default for DingoDashGame {
    fn default() -> Self {
        Self::new()
    }
}

impl DingoDashGame {
    pub fn new() -> Self {
        Self {
            inner: DingoGame::new(),
            tracker: ScoreTracker::default(),
            accum: 0.0,
            prev_jump_held: false,
        }
    }
}

impl ArcadeGame for DingoDashGame {
    fn id(&self) -> GameId {
        GameId::DingoDash
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner.reset();
        self.inner.high_score = hi;
        self.tracker.reset();
        self.accum = 0.0;
        self.prev_jump_held = false;
    }

    fn update(&mut self, ctx: &mut GameContext<'_>) -> FrameStatus {
        if ctx.high_score > self.inner.high_score {
            self.inner.high_score = ctx.high_score;
        }

        let mut steps = 0usize;
        if (ctx.dt - STEP_DT).abs() < 0.001 && self.accum < STEP_DT {
            self.accum = STEP_DT;
        } else {
            self.accum = (self.accum + ctx.dt.min(0.1)).min(0.1);
        }

        while self.accum + 1e-6 >= STEP_DT && steps < 4 {
            self.accum -= STEP_DT;
            let first = steps == 0;
            let inp = ctx.input;
            let move_x = if inp.axis_x.abs() > 0.25 {
                inp.axis_x.clamp(-1.0, 1.0)
            } else {
                let mut m = 0.0f32;
                if inp.left {
                    m -= 1.0;
                }
                if inp.right {
                    m += 1.0;
                }
                m
            };

            let up_held = inp.up || inp.axis_y < -0.45;
            let jump_held = inp.action1 || up_held;

            let dingo_in = DingoInput {
                move_x,
                jump_pressed: first && ((jump_held && !self.prev_jump_held) || inp.action1_just),
                jump_released: first && (!jump_held && self.prev_jump_held),
                drop_through: inp.down || inp.axis_y > 0.45,
                bite_pressed: first && inp.action2_just,
                dash_pressed: first && inp.action3_just,
                scent_held: inp.alt_left || inp.alt_right || inp.trigger_l > 0.4,
                bark_pressed: first && inp.action4_just,
                start_pressed: first && wants_start(ctx),
            };

            self.prev_jump_held = jump_held;

            self.inner.step(STEP_DT, dingo_in, ctx.sample_rate, ctx.pcm_out);
            if let Some((low, high, ms)) = self.inner.pending_rumble.take() {
                ctx.rumble(low, high, ms);
            }
            steps += 1;
        }

        let in_game = self.inner.state != GameState::Menu;
        let lives = if matches!(self.inner.state, GameState::GameOver | GameState::Victory) {
            0
        } else {
            self.inner.player.hp
        };
        let stage = (self.inner.biome.index() as u32) + 1;
        self.tracker.build_status(self.inner.score, stage, lives, in_game)
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        self.inner.render(canvas);
    }
}
