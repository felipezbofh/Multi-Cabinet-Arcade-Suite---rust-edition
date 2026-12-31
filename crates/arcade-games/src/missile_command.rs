//! Standalone native Rust Missile Command (256x231) integrated from `/Users/felipe/src/arcade/missile`
//! with Apple Metal GPU framebuffer offload (`gpu_shared::GpuAccelerator`).

use crate::common::{wants_start, ScoreTracker};
use crate::gpu_shared::GpuAccelerator;
use crate::missile_ref::engine::{GameInputs, GameState, MissileGame as RefMissile, HEIGHT, WIDTH};
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;
const MISSILE_SAMPLE_RATE: u32 = 44_100;

pub struct MissileCommandGame {
    inner: RefMissile,
    gpu: GpuAccelerator,
    present_fb: Vec<u8>,
    tracker: ScoreTracker,
    accum: f32,
}

impl Default for MissileCommandGame {
    fn default() -> Self {
        Self::new()
    }
}

impl MissileCommandGame {
    pub fn new() -> Self {
        let inner = RefMissile::new(true);
        let mut present_fb = inner.framebuffer.to_vec();
        let mut gpu = GpuAccelerator::new();
        gpu.process_rgba_frame(&mut present_fb, WIDTH, HEIGHT, false);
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
        if target_rate == MISSILE_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / MISSILE_SAMPLE_RATE as f64;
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

impl ArcadeGame for MissileCommandGame {
    fn id(&self) -> GameId {
        GameId::MissileCommand
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefMissile::new(true);
        self.inner.high_score = hi;
        self.present_fb.copy_from_slice(&self.inner.framebuffer);
        self.gpu.process_rgba_frame(&mut self.present_fb, WIDTH, HEIGHT, false);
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
            let start1 = in_attract && first_step && !start2 && wants_start(ctx);

            let inp = ctx.input;
            let p2 = ctx.p2_input;
            let abs_cursor = if !in_attract && inp.pointer_active {
                let gx = (inp.pointer_x * 0.5 + 0.5).clamp(0.0, 1.0) * WIDTH as f32;
                let gy = (inp.pointer_y * 0.5 + 0.5).clamp(0.0, 1.0) * HEIGHT as f32;
                Some((gx, gy))
            } else {
                None
            };

            let inputs = GameInputs {
                aim_dx: inp.axis_x.clamp(-1.0, 1.0),
                aim_dy: inp.axis_y.clamp(-1.0, 1.0),
                abs_cursor,
                up: inp.up || inp.axis_y < -0.35,
                down: inp.down || inp.axis_y > 0.35,
                left: inp.left || inp.axis_x < -0.35,
                right: inp.right || inp.axis_x > 0.35,
                fire_left: !in_attract && inp.action2,
                fire_mid: !in_attract && inp.action3,
                fire_right: !in_attract && (inp.action4 || inp.pointer_right_click),
                fire_auto: !in_attract && (inp.action1 || inp.pointer_click),
                p2_aim_dx: p2.axis_x.clamp(-1.0, 1.0),
                p2_aim_dy: p2.axis_y.clamp(-1.0, 1.0),
                p2_fire_left: !in_attract && p2.action2,
                p2_fire_mid: !in_attract && p2.action3,
                p2_fire_right: !in_attract && p2.action4,
                p2_fire_auto: !in_attract && p2.action1,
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
        let cities = cur.cities.iter().filter(|&&c| c).count() as i32;
        self.tracker.build_status(
            u64::from(cur.score),
            cur.wave.max(1),
            cities,
            in_game,
        )
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.present_fb.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.present_fb);
        }
    }
}
