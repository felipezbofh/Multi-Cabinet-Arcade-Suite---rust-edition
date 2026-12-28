//! Standalone native Rust Q*bert (240x256) integrated from `/Users/felipe/Downloads/qbert_rust`
//! with Apple Metal GPU compute offload (`qbert_ref::gpu::GpuPresenter`) and Votrax SC-01 speech synthesis.

use crate::common::{wants_start, ScoreTracker};
use crate::qbert_ref::engine::{GameInputs, GameState, QbertGame as RefQbert, HEIGHT, WIDTH};
use crate::qbert_ref::gpu::GpuPresenter;
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;
const QBERT_SAMPLE_RATE: u32 = 44_100;

pub struct QBertGame {
    inner: RefQbert,
    gpu: GpuPresenter,
    present_fb: Vec<u8>,
    tracker: ScoreTracker,
    accum: f32,
    buffered_hop: Option<(bool, bool, bool, bool)>,
}

impl Default for QBertGame {
    fn default() -> Self {
        Self::new()
    }
}

impl QBertGame {
    pub fn new() -> Self {
        let inner = RefQbert::new(true);
        let mut present_fb = vec![0u8; WIDTH * HEIGHT * 4];
        let mut gpu = GpuPresenter::new(WIDTH, HEIGHT);
        gpu.process_frame(&inner.framebuffer, &mut present_fb, false);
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
        if target_rate == QBERT_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / QBERT_SAMPLE_RATE as f64;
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

impl ArcadeGame for QBertGame {
    fn id(&self) -> GameId {
        GameId::QBert
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefQbert::new(true);
        self.inner.high_score = hi;
        self.gpu
            .process_frame(&self.inner.framebuffer, &mut self.present_fb, false);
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

            let inp = ctx.input;
            let p2 = ctx.p2_input;
            let raw_up = inp.up || inp.axis_y < -0.35;
            let raw_down = inp.down || inp.axis_y > 0.35;
            let raw_left = inp.left || inp.axis_x < -0.35;
            let raw_right = inp.right || inp.axis_x > 0.35;

            let edge_tap = if inp.up_just || inp.down_just || inp.left_just || inp.right_just {
                Some((
                    inp.up_just || raw_up,
                    inp.down_just || raw_down,
                    inp.left_just || raw_left,
                    inp.right_just || raw_right,
                ))
            } else {
                None
            };

            let ready_to_hop =
                self.inner.state == GameState::Playing && self.inner.q_hop_frame == 0;
            let (up, down, left, right) = if !ready_to_hop {
                if let Some(tap) = edge_tap {
                    self.buffered_hop = Some(tap);
                }
                (raw_up, raw_down, raw_left, raw_right)
            } else if let Some(buf) = self.buffered_hop.take() {
                buf
            } else {
                (raw_up, raw_down, raw_left, raw_right)
            };

            let p2_up = p2.up || p2.axis_y < -0.35;
            let p2_down = p2.down || p2.axis_y > 0.35;
            let p2_left = p2.left || p2.axis_x < -0.35;
            let p2_right = p2.right || p2.axis_x > 0.35;

            let inputs = GameInputs {
                up,
                down,
                left,
                right,
                ul: up && left,
                ur: up && right,
                dl: down && left,
                dr: down && right,
                action: !in_attract && inp.action1,
                p2_up,
                p2_down,
                p2_left,
                p2_right,
                p2_ul: p2_up && p2_left,
                p2_ur: p2_up && p2_right,
                p2_dl: p2_down && p2_left,
                p2_dr: p2_down && p2_right,
                p2_action: !in_attract && p2.action1,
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
            self.gpu
                .process_frame(&self.inner.framebuffer, &mut self.present_fb, false);
        }

        let in_game = self.inner.state != GameState::Attract;
        let cur = self.inner.active();
        let stage = ((cur.level.saturating_sub(1)) * 4 + cur.round).max(1);
        self.tracker
            .build_status(u64::from(cur.score), stage, cur.lives, in_game)
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.present_fb.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.present_fb);
        }
    }
}
