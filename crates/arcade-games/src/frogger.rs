//! Standalone native Rust Frogger (224x256) integrated from `/Users/felipe/Downloads/frogger`
//! with Apple Metal GPU framebuffer offload (`gpu_shared::GpuAccelerator`).

use crate::common::{dir_4_maze, wants_start, ScoreTracker};
use crate::frogger_ref::engine::{FroggerGame as RefFrogger, GameInputs, GameState, HEIGHT, WIDTH};
use crate::gpu_shared::GpuAccelerator;
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;
const FROGGER_SAMPLE_RATE: u32 = 44_100;

pub struct FroggerGame {
    inner: RefFrogger,
    gpu: GpuAccelerator,
    present_fb: Vec<u8>,
    tracker: ScoreTracker,
    accum: f32,
    buffered_hop: Option<(i32, i32)>,
}

impl Default for FroggerGame {
    fn default() -> Self {
        Self::new()
    }
}

impl FroggerGame {
    pub fn new() -> Self {
        let inner = RefFrogger::new(true);
        let mut present_fb = inner.framebuffer.to_vec();
        let mut gpu = GpuAccelerator::new();
        gpu.process_rgba_frame(&mut present_fb, WIDTH, HEIGHT, false);
        Self {
            inner,
            gpu,
            present_fb,
            tracker: ScoreTracker::default(),
            accum: 0.0,
            buffered_hop: None,
        }
    }

    fn push_pcm(src: &[f32], target_rate: u32, dst: &mut Vec<f32>) {
        if src.is_empty() {
            return;
        }
        if target_rate == FROGGER_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / FROGGER_SAMPLE_RATE as f64;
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

impl ArcadeGame for FroggerGame {
    fn id(&self) -> GameId {
        GameId::Frogger
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefFrogger::new(true);
        self.inner.high_score = hi;
        self.present_fb.copy_from_slice(&self.inner.framebuffer);
        self.gpu.process_rgba_frame(&mut self.present_fb, WIDTH, HEIGHT, false);
        self.tracker.reset();
        self.accum = 0.0;
        self.buffered_hop = None;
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
            let start1 = in_attract && first_step && !start2 && wants_start(ctx);

            let mut hop_dx = 0;
            let mut hop_dy = 0;
            let edge_tap = if ctx.input.up_just {
                Some((0, -1))
            } else if ctx.input.down_just {
                Some((0, 1))
            } else if ctx.input.left_just {
                Some((-1, 0))
            } else if ctx.input.right_just {
                Some((1, 0))
            } else {
                None
            };

            let ready_to_hop =
                self.inner.state == GameState::Playing && self.inner.hop_timer == 0;
            if !ready_to_hop {
                if let Some(tap) = edge_tap {
                    self.buffered_hop = Some(tap);
                }
            } else if let Some((bx, by)) = edge_tap.or_else(|| self.buffered_hop.take()) {
                hop_dx = bx;
                hop_dy = by;
                self.buffered_hop = None;
            } else {
                let (dx, dy) = dir_4_maze(ctx.input, 0, -1);
                hop_dx = dx;
                hop_dy = dy;
            }
            let (p2_dx, p2_dy) = dir_4_maze(ctx.p2_input, 0, -1);

            let inputs = GameInputs {
                up: hop_dy < 0,
                down: hop_dy > 0,
                left: hop_dx < 0,
                right: hop_dx > 0,
                action: !in_attract && ctx.input.action1,
                p2_up: p2_dy < 0,
                p2_down: p2_dy > 0,
                p2_left: p2_dx < 0,
                p2_right: p2_dx > 0,
                p2_action: !in_attract && ctx.p2_input.action1,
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
            self.gpu.process_rgba_frame(&mut self.present_fb, WIDTH, HEIGHT, false);
        }

        let in_game = self.inner.state != GameState::Attract;
        let cur = self.inner.active();
        self.tracker.build_status(
            u64::from(cur.score),
            cur.round.max(1),
            cur.lives,
            in_game,
        )
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.present_fb.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.present_fb);
        }
    }
}
