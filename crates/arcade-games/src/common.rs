//! Shared clean-room utilities for all 16 native Rust arcade games:
//! - Deterministic `Rng`
//! - 16-voice chiptune `SoftSynth` rendering 44.1 kHz PCM into `ctx.pcm_out`
//! - Controller-profile-aware Free Play & input helpers
//! - Pixel-art bitmap renderer (`draw_art`), outlined text, and `ScoreTracker`.

use arcade_core::{
    Canvas, Color, ControllerProfileKind, FrameStatus, GameContext, InputState,
};

/// Fast deterministic PRNG (`xorshift64*`) for attract demos, stars, and enemy AI.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Default for Rng {
    fn default() -> Self {
        Self::new(0x5EED_CAFE_BABE_1981)
    }
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    #[inline]
    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / ((1u64 << 24) as f32))
    }

    #[inline]
    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }

    #[inline]
    pub fn range_i32(&mut self, lo: i32, hi_exclusive: i32) -> i32 {
        if hi_exclusive <= lo {
            return lo;
        }
        let span = (hi_exclusive - lo) as u32;
        lo + (self.next_u32() % span) as i32
    }

    #[inline]
    pub fn range_usize(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u32() as usize) % n
        }
    }

    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SynthWave {
    Square,
    Pulse25,
    Pulse12,
    Triangle,
    Saw,
    Noise,
    MetallicNoise,
}

#[derive(Clone, Copy, Debug)]
struct SynthVoice {
    active: bool,
    wave: SynthWave,
    freq: f32,
    end_freq: f32,
    amp: f32,
    dur: f32,
    elapsed: f32,
    phase: f32,
    lfsr: u32,
    noise_hold: f32,
    vib_hz: f32,
    vib_cents: f32,
}

impl Default for SynthVoice {
    fn default() -> Self {
        Self {
            active: false,
            wave: SynthWave::Square,
            freq: 440.0,
            end_freq: 440.0,
            amp: 0.0,
            dur: 0.0,
            elapsed: 0.0,
            phase: 0.0,
            lfsr: 0x7FFF,
            noise_hold: 0.0,
            vib_hz: 0.0,
            vib_cents: 0.0,
        }
    }
}

/// Pure Rust polyphonic arcade PSG / noise / sweep synthesizer.
#[derive(Clone, Debug)]
pub struct SoftSynth {
    voices: [SynthVoice; 16],
    frac_acc: f64,
    next_slot: usize,
}

impl Default for SoftSynth {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftSynth {
    pub fn new() -> Self {
        Self {
            voices: [SynthVoice::default(); 16],
            frac_acc: 0.0,
            next_slot: 0,
        }
    }

    pub fn clear(&mut self) {
        for v in &mut self.voices {
            v.active = false;
        }
        self.frac_acc = 0.0;
    }

    pub fn play(
        &mut self,
        wave: SynthWave,
        start_freq: f32,
        end_freq: f32,
        amp: f32,
        dur: f32,
    ) {
        self.play_vib(wave, start_freq, end_freq, amp, dur, 0.0, 0.0);
    }

    pub fn play_vib(
        &mut self,
        wave: SynthWave,
        start_freq: f32,
        end_freq: f32,
        amp: f32,
        dur: f32,
        vib_hz: f32,
        vib_cents: f32,
    ) {
        let idx = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                let s = self.next_slot;
                self.next_slot = (self.next_slot + 1) % self.voices.len();
                s
            });
        let v = &mut self.voices[idx];
        v.active = true;
        v.wave = wave;
        v.freq = start_freq.max(15.0);
        v.end_freq = end_freq.max(15.0);
        v.amp = amp.clamp(0.0, 0.45);
        v.dur = dur.max(0.005);
        v.elapsed = 0.0;
        v.phase = 0.0;
        v.lfsr = 0x7E5A ^ ((idx as u32 + 1) * 0x137);
        v.noise_hold = 0.0;
        v.vib_hz = vib_hz;
        v.vib_cents = vib_cents;
    }

    #[inline]
    pub fn note(&mut self, wave: SynthWave, midi: f32, amp: f32, dur: f32) {
        let hz = midi_to_hz(midi);
        self.play(wave, hz, hz, amp, dur);
    }

    pub fn sfx_start(&mut self) {
        self.play(SynthWave::Square, 523.25, 523.25, 0.14, 0.08);
        self.play(SynthWave::Square, 659.25, 1046.5, 0.15, 0.16);
        self.play(SynthWave::Triangle, 261.63, 523.25, 0.18, 0.18);
    }

    pub fn sfx_laser(&mut self) {
        self.play(SynthWave::Saw, 1320.0, 210.0, 0.14, 0.13);
        self.play(SynthWave::Square, 880.0, 160.0, 0.08, 0.11);
    }

    pub fn sfx_shoot(&mut self) {
        self.play(SynthWave::Pulse25, 960.0, 240.0, 0.13, 0.09);
        self.play(SynthWave::Noise, 3200.0, 600.0, 0.07, 0.06);
    }

    pub fn sfx_explosion(&mut self, big: bool) {
        if big {
            self.play(SynthWave::Noise, 1400.0, 110.0, 0.24, 0.42);
            self.play(SynthWave::Saw, 140.0, 38.0, 0.18, 0.36);
        } else {
            self.play(SynthWave::Noise, 2400.0, 220.0, 0.18, 0.22);
            self.play(SynthWave::Triangle, 190.0, 55.0, 0.14, 0.18);
        }
    }

    pub fn sfx_jump(&mut self) {
        self.play(SynthWave::Pulse25, 220.0, 640.0, 0.14, 0.15);
    }

    pub fn sfx_waka(&mut self, up: bool) {
        if up {
            self.play(SynthWave::Triangle, 280.0, 540.0, 0.16, 0.07);
        } else {
            self.play(SynthWave::Triangle, 540.0, 260.0, 0.16, 0.07);
        }
    }

    pub fn sfx_powerup(&mut self) {
        self.play(SynthWave::Square, 330.0, 990.0, 0.14, 0.22);
        self.play(SynthWave::Pulse25, 495.0, 1320.0, 0.10, 0.24);
    }

    pub fn sfx_hit(&mut self) {
        self.play(SynthWave::MetallicNoise, 1800.0, 300.0, 0.19, 0.14);
        self.play(SynthWave::Square, 240.0, 90.0, 0.14, 0.12);
    }

    pub fn sfx_extra_life(&mut self) {
        self.play(SynthWave::Square, 523.25, 1046.5, 0.16, 0.26);
        self.play(SynthWave::Triangle, 783.99, 1567.98, 0.14, 0.30);
    }

    pub fn sfx_game_over(&mut self) {
        self.play(SynthWave::Saw, 392.0, 196.0, 0.15, 0.45);
        self.play(SynthWave::Square, 261.63, 130.81, 0.12, 0.52);
    }

    /// Render one 60 Hz frame of PCM samples into `ctx.pcm_out`.
    pub fn render_ctx(&mut self, ctx: &mut GameContext<'_>) {
        self.render_frame(ctx.pcm_out, ctx.sample_rate);
    }

    pub fn render_frame(&mut self, pcm_out: &mut Vec<f32>, sample_rate: u32) {
        let sr = sample_rate.max(8_000) as f32;
        let inv_sr = 1.0 / sr;
        let n = begin_pcm_frame(pcm_out, sample_rate.max(8_000), &mut self.frac_acc);

        for sample in pcm_out.iter_mut().take(n) {
            let mut mix = 0.0f32;
            for v in &mut self.voices {
                if !v.active {
                    continue;
                }
                v.elapsed += inv_sr;
                if v.elapsed >= v.dur {
                    v.active = false;
                    continue;
                }
                let t = (v.elapsed / v.dur).clamp(0.0, 1.0);
                let mut f = v.freq + (v.end_freq - v.freq) * t;
                if v.vib_hz > 0.0 && v.vib_cents > 0.0 {
                    let mod_lfo = (v.elapsed * v.vib_hz * std::f32::consts::TAU).sin();
                    f *= 1.0 + mod_lfo * (v.vib_cents * 0.01);
                }

                // Short attack + linear/exponential release envelope
                let attack = (v.elapsed / 0.004).min(1.0);
                let release = (1.0 - t).powf(0.85);
                let env = attack * release * v.amp;

                v.phase += f * inv_sr;
                let wrapped = v.phase >= 1.0;
                if wrapped {
                    v.phase -= v.phase.floor();
                }

                let sig = match v.wave {
                    SynthWave::Square => {
                        if v.phase < 0.5 { 1.0 } else { -1.0 }
                    }
                    SynthWave::Pulse25 => {
                        if v.phase < 0.25 { 1.0 } else { -1.0 }
                    }
                    SynthWave::Pulse12 => {
                        if v.phase < 0.125 { 1.0 } else { -1.0 }
                    }
                    SynthWave::Triangle => 1.0 - 4.0 * (v.phase - 0.5).abs(),
                    SynthWave::Saw => 2.0 * v.phase - 1.0,
                    SynthWave::Noise => {
                        if wrapped || v.noise_hold == 0.0 {
                            let bit = ((v.lfsr >> 0) ^ (v.lfsr >> 1)) & 1;
                            v.lfsr = (v.lfsr >> 1) | (bit << 14);
                            v.noise_hold = if (v.lfsr & 1) != 0 { 1.0 } else { -1.0 };
                        }
                        v.noise_hold
                    }
                    SynthWave::MetallicNoise => {
                        if wrapped || v.noise_hold == 0.0 {
                            let bit = ((v.lfsr >> 0) ^ (v.lfsr >> 3)) & 1;
                            v.lfsr = ((v.lfsr >> 1) | (bit << 6)) & 0x7F;
                            if v.lfsr == 0 {
                                v.lfsr = 0x55;
                            }
                            v.noise_hold = if (v.lfsr & 1) != 0 { 1.0 } else { -1.0 };
                        }
                        v.noise_hold
                    }
                };
                mix += sig * env;
            }
            *sample = mix.tanh();
        }
    }
}

#[inline]
pub fn midi_to_hz(midi: f32) -> f32 {
    440.0 * 2.0f32.powf((midi - 69.0) / 12.0)
}

#[inline]
pub fn begin_pcm_frame(pcm_out: &mut Vec<f32>, sample_rate: u32, frac_acc: &mut f64) -> usize {
    *frac_acc += (sample_rate as f64) / 60.0;
    let n = frac_acc.floor() as usize;
    *frac_acc -= n as f64;
    pcm_out.clear();
    pcm_out.resize(n, 0.0);
    n
}

#[inline]
pub fn wants_start(ctx: &GameContext<'_>) -> bool {
    ctx.input.start_just
        || ctx.input.action1_just
        || ctx.input.pointer_click
        || ctx.p2_input.start_just
        || ctx.p2_input.action1_just
}

/// Draw a bordered arcade cabinet card panel for title/score screens.
pub fn draw_panel_box(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, border: Color, fill: Color) {
    canvas.fill_rect(x, y, w, h, fill);
    canvas.stroke_rect(x, y, w, h, border);
}

/// Draw animated Pac-Man / Ms. Pac-Man with directional chomping pie-wedge mouth.
pub fn draw_pac_sprite(
    canvas: &mut Canvas,
    cx: i32,
    cy: i32,
    radius: i32,
    dx: i32,
    dy: i32,
    mouth_stage: u32,
    bow: bool,
) {
    let (fx, fy) = if dx == 0 && dy == 0 { (1, 0) } else { (dx, dy) };
    let r2 = radius * radius + 1;
    let body_col = Color::rgb(255, 235, 30);
    for py in -radius..=radius {
        for px in -radius..=radius {
            if px * px + py * py > r2 {
                continue;
            }
            let proj = px * fx + py * fy;
            let perp = (px * fy - py * fx).abs();
            let in_mouth = match mouth_stage {
                1 => proj > 0 && perp * 3 <= proj * 2,
                2 => proj > 0 && perp <= proj,
                _ => false,
            };
            if !in_mouth {
                canvas.set_px(cx + px, cy + py, body_col);
            }
        }
    }
    if bow {
        canvas.fill_rect(cx - 2, cy - radius - 2, 5, 2, Color::rgb(255, 45, 70));
        canvas.fill_rect(cx - 1, cy - radius - 1, 3, 2, Color::rgb(255, 110, 130));
    }
}

#[inline]
pub fn wants_start_held_edge(ctx: &GameContext<'_>) -> bool {
    wants_start(ctx) || ctx.input.pointer_click
}

/// Combined digital D-pad + analog stick normalized vector `[-1.0, 1.0]`.
#[inline]
pub fn stick_vec(inp: &InputState) -> (f32, f32) {
    let dx = (if inp.right { 1.0 } else { 0.0 }) - (if inp.left { 1.0 } else { 0.0 });
    let dy = (if inp.down { 1.0 } else { 0.0 }) - (if inp.up { 1.0 } else { 0.0 });
    let ax = if dx != 0.0 { dx } else { inp.axis_x };
    let ay = if dy != 0.0 { dy } else { inp.axis_y };
    (ax.clamp(-1.0, 1.0), ay.clamp(-1.0, 1.0))
}

/// Crisp 4-way integer direction `(-1/0/1, -1/0/1)` from digital + analog input.
#[inline]
pub fn dir_4(inp: &InputState) -> (i32, i32) {
    let (ax, ay) = stick_vec(inp);
    if ax.abs() > 0.35 || ay.abs() > 0.35 {
        if ax.abs() >= ay.abs() {
            (if ax > 0.0 { 1 } else { -1 }, 0)
        } else {
            (0, if ay > 0.0 { 1 } else { -1 })
        }
    } else {
        (0, 0)
    }
}

/// Draw crisp pixel-art sprites defined as ASCII rows (`'.'` / `' '` = transparent).
pub fn draw_art(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    scale: i32,
    rows: &[&str],
    palette: &[(u8, Color)],
    flip_x: bool,
    flip_y: bool,
) {
    let sc = scale.max(1);
    let h = rows.len() as i32;
    for (ry, row) in rows.iter().enumerate() {
        let bytes = row.as_bytes();
        let w = bytes.len() as i32;
        let py = y + (if flip_y { h - 1 - ry as i32 } else { ry as i32 }) * sc;
        for (rx, &ch) in bytes.iter().enumerate() {
            if ch == b'.' || ch == b' ' {
                continue;
            }
            if let Some(&(_, col)) = palette.iter().find(|&&(k, _)| k == ch) {
                let px = x + (if flip_x { w - 1 - rx as i32 } else { rx as i32 }) * sc;
                canvas.fill_rect(px, py, sc, sc, col);
            }
        }
    }
}

/// Draw centered crisp text with a dark drop-shadow for clean contrast over any backdrop.
pub fn draw_shadow_text_centered(
    canvas: &mut Canvas,
    y: i32,
    text: &str,
    color: Color,
    scale: usize,
) {
    let sc = scale.max(1) as i32;
    let cx = (canvas.width as i32) / 2;
    canvas.draw_text_centered(cx + sc, y + sc, text, Color::rgb(6, 8, 14), sc);
    canvas.draw_text_centered(cx, y, text, color, sc);
}

pub fn draw_shadow_text(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    text: &str,
    color: Color,
    scale: usize,
) {
    let sc = scale.max(1) as i32;
    canvas.draw_text(x + sc, y + sc, text, Color::rgb(6, 8, 14), sc);
    canvas.draw_text(x, y, text, color, sc);
}

pub fn profile_start_hint(profile: ControllerProfileKind) -> String {
    match profile {
        ControllerProfileKind::Ps5DualSense => "FREE PLAY: OPTIONS OR ✕ CROSS".to_string(),
        ControllerProfileKind::Xbox => "FREE PLAY: MENU ☰ OR A".to_string(),
        ControllerProfileKind::Generic => "FREE PLAY: START OR BTN 1".to_string(),
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScoreTracker {
    pub was_in_game: bool,
    pub prompt_emitted: bool,
    pub last_score: u64,
    pub stage: u32,
}

impl ScoreTracker {
    pub fn reset(&mut self) {
        self.was_in_game = false;
        self.prompt_emitted = false;
        self.last_score = 0;
        self.stage = 1;
    }

    pub fn build_status(
        &mut self,
        score: u64,
        stage: u32,
        lives: i32,
        in_game: bool,
    ) -> FrameStatus {
        if in_game {
            self.was_in_game = true;
            self.prompt_emitted = false;
            self.last_score = score;
            self.stage = stage.max(1);
        }
        let ended = self.was_in_game && (!in_game || lives <= 0);
        let ready = if ended && !self.prompt_emitted && self.last_score > 0 {
            self.prompt_emitted = true;
            true
        } else {
            false
        };
        FrameStatus {
            score: if in_game { score } else { self.last_score },
            stage: if in_game { stage.max(1) } else { self.stage.max(1) },
            lives: lives.max(0),
            is_game_over: ended,
            in_attract: !in_game,
            score_submitted_prompt_ready: ready,
        }
    }
}

/// Convert a 3-byte `[r, g, b]` ROM palette entry into a `Color`.
#[inline]
pub const fn rom_rgb(rgb: [u8; 3]) -> Color {
    Color::rgb(rgb[0], rgb[1], rgb[2])
}

/// Resolve a 4-color 2bpp Namco palette entry via a palette LUT PROM (`cidx == 0` = transparent).
#[inline]
pub fn namco_pal_4(rgb: &[[u8; 3]; 32], lut: &[u8; 256], pal: usize) -> [Option<Color>; 4] {
    let base = (pal & 63) * 4;
    let entry = |slot: usize| -> Option<Color> {
        let idx = (lut[base + slot] as usize) & 31;
        let [r, g, b] = rgb[idx];
        Some(Color::rgb(r, g, b))
    };
    [None, entry(1), entry(2), entry(3)]
}

#[inline]
fn blit_rom_px(canvas: &mut Canvas, x: i32, y: i32, scale: i32, color: Color) {
    if scale <= 1 {
        canvas.set_px(x, y, color);
    } else {
        canvas.fill_rect(x, y, scale, scale, color);
    }
}

/// Draw an 8x8 2bpp ROM tile (`[u16; 8]`, left pixel in bits 15..14).
#[allow(clippy::too_many_arguments)]
pub fn draw_rom_tile_2bpp(
    canvas: &mut Canvas,
    tile: &[u16; 8],
    x: i32,
    y: i32,
    scale: i32,
    colors: [Option<Color>; 4],
    flip_x: bool,
    flip_y: bool,
) {
    let s = scale.max(1);
    for py in 0..8i32 {
        let sy = if flip_y { 7 - py } else { py } as usize;
        let row = tile[sy];
        if row == 0 {
            continue;
        }
        for px in 0..8i32 {
            let sx = if flip_x { 7 - px } else { px };
            let cidx = ((row >> (14 - 2 * sx)) & 3) as usize;
            if let Some(c) = colors[cidx] {
                blit_rom_px(canvas, x + px * s, y + py * s, s, c);
            }
        }
    }
}

/// Draw a 16x16 2bpp ROM sprite (`[u32; 16]`, left pixel in bits 31..30).
#[allow(clippy::too_many_arguments)]
pub fn draw_rom_spr_2bpp(
    canvas: &mut Canvas,
    spr: &[u32; 16],
    x: i32,
    y: i32,
    scale: i32,
    colors: [Option<Color>; 4],
    flip_x: bool,
    flip_y: bool,
) {
    let s = scale.max(1);
    for py in 0..16i32 {
        let sy = if flip_y { 15 - py } else { py } as usize;
        let row = spr[sy];
        if row == 0 {
            continue;
        }
        for px in 0..16i32 {
            let sx = if flip_x { 15 - px } else { px };
            let cidx = ((row >> (30 - 2 * sx)) & 3) as usize;
            if let Some(c) = colors[cidx] {
                blit_rom_px(canvas, x + px * s, y + py * s, s, c);
            }
        }
    }
}

/// Draw a 16x8 2bpp ROM sprite (Centipede).
#[allow(clippy::too_many_arguments)]
pub fn draw_rom_spr_16x8_2bpp(
    canvas: &mut Canvas,
    spr: &[u32; 8],
    x: i32,
    y: i32,
    scale: i32,
    colors: [Option<Color>; 4],
    flip_x: bool,
    flip_y: bool,
) {
    let s = scale.max(1);
    for py in 0..8i32 {
        let sy = if flip_y { 7 - py } else { py } as usize;
        let row = spr[sy];
        if row == 0 {
            continue;
        }
        for px in 0..16i32 {
            let sx = if flip_x { 15 - px } else { px };
            let cidx = ((row >> (30 - 2 * sx)) & 3) as usize;
            if let Some(c) = colors[cidx] {
                blit_rom_px(canvas, x + px * s, y + py * s, s, c);
            }
        }
    }
}

/// Draw an 8x8 4bpp ROM tile (TMNT), color 0 = transparent.
#[allow(clippy::too_many_arguments)]
pub fn draw_rom_tile_4bpp(
    canvas: &mut Canvas,
    tile: &[u32; 8],
    x: i32,
    y: i32,
    scale: i32,
    pal: &[Color; 16],
    flip_x: bool,
    flip_y: bool,
) {
    let s = scale.max(1);
    for py in 0..8i32 {
        let sy = if flip_y { 7 - py } else { py } as usize;
        let row = tile[sy];
        if row == 0 {
            continue;
        }
        for px in 0..8i32 {
            let sx = if flip_x { 7 - px } else { px };
            let cidx = ((row >> (28 - 4 * sx)) & 0xF) as usize;
            if cidx != 0 {
                blit_rom_px(canvas, x + px * s, y + py * s, s, pal[cidx]);
            }
        }
    }
}

/// Draw a 16x16 4bpp ROM sprite (Q*bert), color 0 = transparent.
#[allow(clippy::too_many_arguments)]
pub fn draw_rom_spr_4bpp(
    canvas: &mut Canvas,
    spr: &[u64; 16],
    x: i32,
    y: i32,
    scale: i32,
    pal: &[Color; 16],
    flip_x: bool,
    flip_y: bool,
) {
    let s = scale.max(1);
    for py in 0..16i32 {
        let sy = if flip_y { 15 - py } else { py } as usize;
        let row = spr[sy];
        if row == 0 {
            continue;
        }
        for px in 0..16i32 {
            let sx = if flip_x { 15 - px } else { px };
            let cidx = ((row >> (60 - 4 * sx)) & 0xF) as usize;
            if cidx != 0 {
                blit_rom_px(canvas, x + px * s, y + py * s, s, pal[cidx]);
            }
        }
    }
}

/// Draw a variable-size Defender 4bpp ROM sprite (`DefSprite`).
#[allow(clippy::too_many_arguments)]
pub fn draw_rom_def_spr(
    canvas: &mut Canvas,
    w: u8,
    h: u8,
    rows: &[u64],
    x: i32,
    y: i32,
    scale_x: i32,
    scale_y: i32,
    pal: &[[u8; 3]; 16],
    flip_x: bool,
    tint: Option<Color>,
) {
    let sx_scale = scale_x.max(1);
    let sy_scale = scale_y.max(1);
    let wi = w as i32;
    let hi = (h as usize).min(rows.len()) as i32;
    for py in 0..hi {
        let row = rows[py as usize];
        if row == 0 {
            continue;
        }
        for px in 0..wi {
            let src_x = if flip_x { wi - 1 - px } else { px };
            let shift = (wi - 1 - src_x) * 4;
            let cidx = ((row >> shift) & 0xF) as usize;
            if cidx != 0 {
                let c = tint.unwrap_or_else(|| rom_rgb(pal[cidx]));
                canvas.fill_rect(x + px * sx_scale, y + py * sy_scale, sx_scale, sy_scale, c);
            }
        }
    }
}

/// Draw an 8x8 1bpp ROM bitmap (`[u8; 8]`, MSB left).
pub fn draw_rom_1bpp_8(
    canvas: &mut Canvas,
    rows: &[u8; 8],
    x: i32,
    y: i32,
    scale: i32,
    color: Color,
) {
    let s = scale.max(1);
    for (py, &row) in rows.iter().enumerate() {
        if row == 0 {
            continue;
        }
        for px in 0..8i32 {
            if (row >> (7 - px)) & 1 != 0 {
                blit_rom_px(canvas, x + px * s, y + (py as i32) * s, s, color);
            }
        }
    }
}

/// Draw a 16x8 1bpp ROM bitmap (`[u16; 8]`, bit 15 left).
pub fn draw_rom_1bpp_16(
    canvas: &mut Canvas,
    rows: &[u16; 8],
    x: i32,
    y: i32,
    scale: i32,
    color: Color,
) {
    let s = scale.max(1);
    for (py, &row) in rows.iter().enumerate() {
        if row == 0 {
            continue;
        }
        for px in 0..16i32 {
            if (row >> (15 - px)) & 1 != 0 {
                blit_rom_px(canvas, x + px * s, y + (py as i32) * s, s, color);
            }
        }
    }
}

/// Draw normalized ROM vector segments (`-100..100`) centered at `(cx, cy)` with rotation.
#[allow(clippy::too_many_arguments)]
pub fn draw_rom_vecs(
    canvas: &mut Canvas,
    segs: &[crate::rom_assets::vector_assets::RomVecSeg],
    cx: f32,
    cy: f32,
    scale: f32,
    angle_rad: f32,
    base_color: Color,
    glow: bool,
) {
    let (sa, ca) = angle_rad.sin_cos();
    let k = scale * 0.01;
    for seg in segs {
        let x0 = (seg.x0 as f32) * k;
        let y0 = (seg.y0 as f32) * k;
        let x1 = (seg.x1 as f32) * k;
        let y1 = (seg.y1 as f32) * k;
        let rx0 = cx + x0 * ca - y0 * sa;
        let ry0 = cy + x0 * sa + y0 * ca;
        let rx1 = cx + x1 * ca - y1 * sa;
        let ry1 = cy + x1 * sa + y1 * ca;
        let b = (0.45 + (seg.br.min(12) as f32) * 0.08).min(1.0);
        let col = base_color.scale(b);
        if glow {
            canvas.glow_line(rx0, ry0, rx1, ry1, col);
        } else {
            canvas.aa_line(rx0, ry0, rx1, ry1, col);
        }
    }
}

/// Resolve a 4-color 2bpp Namco Pac-Man / Ms. Pac-Man palette LUT entry
/// (color slot 0 transparent; bitplane indices 1 and 2 follow Pac PROM wiring).
#[inline]
pub fn namco_pac_pal_4(rgb: &[[u8; 3]; 32], lut: &[u8; 256], pal: usize) -> [Option<Color>; 4] {
    let base = (pal & 63) * 4;
    let entry = |slot: usize| -> Option<Color> {
        let idx = (lut[base + slot] as usize) & 31;
        let [r, g, b] = rgb[idx];
        Some(Color::rgb(r, g, b))
    };
    [None, entry(2), entry(1), entry(3)]
}

/// Maze-aware 4-way directional input that prioritizes a newly pressed or held
/// perpendicular direction during diagonal stick/keyboard overlap (Pac-Man feel).
#[inline]
pub fn dir_4_maze(inp: &InputState, cur_dx: i32, cur_dy: i32) -> (i32, i32) {
    let (ax, ay) = stick_vec(inp);
    let h_on = ax.abs() > 0.35;
    let v_on = ay.abs() > 0.35;
    if h_on && v_on {
        if cur_dx != 0 && (cur_dx as f32) * ax > 0.0 {
            return (0, if ay > 0.0 { 1 } else { -1 });
        }
        if cur_dy != 0 && (cur_dy as f32) * ay > 0.0 {
            return (if ax > 0.0 { 1 } else { -1 }, 0);
        }
        if ax.abs() >= ay.abs() {
            (if ax > 0.0 { 1 } else { -1 }, 0)
        } else {
            (0, if ay > 0.0 { 1 } else { -1 })
        }
    } else if h_on {
        (if ax > 0.0 { 1 } else { -1 }, 0)
    } else if v_on {
        (0, if ay > 0.0 { 1 } else { -1 })
    } else {
        (0, 0)
    }
}

/// Attempt a clean 180-degree reversal or buffered 90-degree corner turn on a Pac-style grid.
pub fn try_pac_turn<F>(
    x: f32,
    y: f32,
    dx: &mut i32,
    dy: &mut i32,
    want_dx: i32,
    want_dy: i32,
    corner_tol: f32,
    is_walkable: F,
) -> bool
where
    F: Fn(i32, i32) -> bool,
{
    if want_dx == 0 && want_dy == 0 {
        return false;
    }
    if want_dx == *dx && want_dy == *dy {
        return false;
    }
    // Instant 180-degree reversal mid-corridor or stopped against a wall.
    if want_dx == -*dx && want_dy == -*dy {
        let tx = x.round() as i32;
        let ty = y.round() as i32;
        if (x - tx as f32).abs() > 0.05 || (y - ty as f32).abs() > 0.05 || is_walkable(tx + want_dx, ty + want_dy) {
            *dx = want_dx;
            *dy = want_dy;
            return true;
        }
        return false;
    }
    let rx = x.round() as i32;
    let ry = y.round() as i32;
    if (*dx == 0 && *dy == 0) || (want_dx != *dx && want_dy != *dy) {
        if (x - rx as f32).abs() <= corner_tol
            && (y - ry as f32).abs() <= corner_tol
            && is_walkable(rx + want_dx, ry + want_dy)
        {
            *dx = want_dx;
            *dy = want_dy;
            return true;
        }
    }
    false
}

/// Advance an actor along a grid corridor with smooth cornering lane-alignment,
/// exact tile-center clamping at walls (never penetrating wall cells), and horizontal tunnel wrapping.
pub fn move_pac_grid<F>(
    x: &mut f32,
    y: &mut f32,
    dx: i32,
    dy: i32,
    dist: f32,
    cols: i32,
    is_walkable: F,
) -> bool
where
    F: Fn(i32, i32) -> bool,
{
    let align_step = dist * 1.45;
    if dx != 0 {
        let cy = (*y).round();
        let diff_y = cy - *y;
        if diff_y.abs() <= 0.49 {
            if diff_y.abs() <= align_step {
                *y = cy;
            } else {
                *y += diff_y.signum() * align_step;
            }
            let r = cy as i32;
            let old_x = *x;
            let nx = *x + (dx as f32) * dist;
            if dx > 0 {
                let k = (*x + 1e-4).floor() as i32;
                let limit = if !is_walkable(k + 1, r) {
                    k as f32
                } else if !is_walkable(k + 2, r) {
                    (k + 1) as f32
                } else {
                    nx
                };
                *x = nx.min(limit);
            } else {
                let k = (*x - 1e-4).ceil() as i32;
                let limit = if !is_walkable(k - 1, r) {
                    k as f32
                } else if !is_walkable(k - 2, r) {
                    (k - 1) as f32
                } else {
                    nx
                };
                *x = nx.max(limit);
            }
            if *x < -0.5 {
                *x += cols as f32;
            } else if *x >= cols as f32 - 0.5 {
                *x -= cols as f32;
            }
            return (*x - old_x).abs() > 1e-5;
        }
    } else if dy != 0 {
        let cx = (*x).round();
        let diff_x = cx - *x;
        if diff_x.abs() <= 0.49 {
            if diff_x.abs() <= align_step {
                *x = cx;
            } else {
                *x += diff_x.signum() * align_step;
            }
            let c = cx as i32;
            let old_y = *y;
            let ny = *y + (dy as f32) * dist;
            if dy > 0 {
                let k = (*y + 1e-4).floor() as i32;
                let limit = if !is_walkable(c, k + 1) {
                    k as f32
                } else if !is_walkable(c, k + 2) {
                    (k + 1) as f32
                } else {
                    ny
                };
                *y = ny.min(limit);
            } else {
                let k = (*y - 1e-4).ceil() as i32;
                let limit = if !is_walkable(c, k - 1) {
                    k as f32
                } else if !is_walkable(c, k - 2) {
                    (k - 1) as f32
                } else {
                    ny
                };
                *y = ny.max(limit);
            }
            return (*y - old_y).abs() > 1e-5;
        }
    }
    false
}
