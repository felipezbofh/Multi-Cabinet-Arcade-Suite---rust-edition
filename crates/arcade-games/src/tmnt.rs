//! Standalone native Rust Teenage Mutant Ninja Turtles (320x224) integrated from
//! `/Users/felipe/Downloads/tmnt_rust` with Apple Metal GPU compute offload (`tmnt_ref::gpu::GpuOffload`).

use crate::common::{wants_start, ScoreTracker};
use crate::tmnt_ref::engine::{GameInputs, GameState, TmntGame as RefTmnt, HEIGHT, WIDTH};
use crate::tmnt_ref::gpu::GpuOffload;
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;
const TMNT_SAMPLE_RATE: u32 = 44_100;

pub struct TmntGame {
    inner: RefTmnt,
    gpu: GpuOffload,
    present_fb: Vec<u8>,
    tracker: ScoreTracker,
    accum: f32,
}

impl Default for TmntGame {
    fn default() -> Self {
        Self::new()
    }
}

impl TmntGame {
    pub fn new() -> Self {
        let inner = RefTmnt::new(true);
        let mut present_fb = inner.framebuffer.clone();
        let mut gpu = GpuOffload::new();
        gpu.process_framebuffer(&mut present_fb, WIDTH, HEIGHT, false);
        Self {
            inner,
            gpu,
            present_fb,
            tracker: ScoreTracker::default(),
            accum: 0.0,
        }
    }

    fn push_pcm(src: &[f32], target_rate: u32, dst: &mut Vec<f32>) {
        if src.is_empty() {
            return;
        }
        if target_rate == TMNT_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / TMNT_SAMPLE_RATE as f64;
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

impl ArcadeGame for TmntGame {
    fn id(&self) -> GameId {
        GameId::Tmnt
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefTmnt::new(true);
        self.inner.high_score = hi;
        self.present_fb.copy_from_slice(&self.inner.framebuffer);
        self.gpu
            .process_framebuffer(&mut self.present_fb, WIDTH, HEIGHT, false);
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
            let start2 = first_step && ctx.p2_input.start_just;
            let start1 = (in_attract && first_step && !start2 && wants_start(ctx))
                || (!in_attract && first_step && ctx.input.start_just);

            let inp = ctx.input;
            let p2 = ctx.p2_input;
            let inputs = GameInputs {
                up: inp.up || inp.axis_y < -0.35,
                down: inp.down || inp.axis_y > 0.35,
                left: inp.left || inp.axis_x < -0.35,
                right: inp.right || inp.axis_x > 0.35,
                attack: !in_attract && (inp.action1 || inp.pointer_click),
                jump: !in_attract && inp.action2,
                special: !in_attract && (inp.action3 || inp.action4),
                p2_up: p2.up || p2.axis_y < -0.35,
                p2_down: p2.down || p2.axis_y > 0.35,
                p2_left: p2.left || p2.axis_x < -0.35,
                p2_right: p2.right || p2.axis_x > 0.35,
                p2_attack: !in_attract && p2.action1,
                p2_jump: !in_attract && p2.action2,
                p2_special: !in_attract && (p2.action3 || p2.action4),
                coin1: false,
                coin2: false,
                start1,
                start2,
            };

            self.inner.step_frame(inputs);
            Self::push_pcm(&self.inner.last_audio_samples, ctx.sample_rate, ctx.pcm_out);
            steps += 1;
        }

        if steps > 0 {
            self.present_fb.copy_from_slice(&self.inner.framebuffer);
            self.gpu
                .process_framebuffer(&mut self.present_fb, WIDTH, HEIGHT, false);
        }

        let in_game = self.inner.state != GameState::Attract;
        let p1 = &self.inner.players[0];
        let best_score = p1.score.max(self.inner.players[1].score);
        self.tracker.build_status(
            u64::from(best_score),
            self.inner.stage.max(1),
            p1.lives,
            in_game,
        )
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.present_fb.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.present_fb);
        }
    }
}
