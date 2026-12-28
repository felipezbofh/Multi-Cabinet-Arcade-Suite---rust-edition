use crate::font::glyph_5x7;

/// View over a contiguous sequence of `W x H` indexed pixel sprites or tiles stored in a raw byte slice.
#[derive(Clone, Copy)]
pub struct SpriteBank {
    pub data: &'static [u8],
    pub width: usize,
    pub height: usize,
}

impl SpriteBank {
    pub const fn new(data: &'static [u8], width: usize, height: usize) -> Self {
        Self { data, width, height }
    }

    pub fn count(&self) -> usize {
        let stride = self.width * self.height;
        if stride == 0 {
            0
        } else {
            self.data.len() / stride
        }
    }

    pub fn get(&self, index: usize) -> Option<&'static [u8]> {
        let stride = self.width * self.height;
        let start = index.checked_mul(stride)?;
        let end = start.checked_add(stride)?;
        self.data.get(start..end)
    }
}

/// Packed RGBA8888 color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const RED: Self = Self::rgb(255, 48, 48);
    pub const GREEN: Self = Self::rgb(48, 255, 96);
    pub const BLUE: Self = Self::rgb(64, 144, 255);
    pub const YELLOW: Self = Self::rgb(255, 232, 48);
    pub const CYAN: Self = Self::rgb(48, 240, 255);
    pub const MAGENTA: Self = Self::rgb(255, 64, 224);
    pub const ORANGE: Self = Self::rgb(255, 160, 48);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn scale(self, factor: f32) -> Self {
        let f = factor.clamp(0.0, 1.0);
        Self {
            r: (self.r as f32 * f) as u8,
            g: (self.g as f32 * f) as u8,
            b: (self.b as f32 * f) as u8,
            a: self.a,
        }
    }
}

/// Software RGBA8888 framebuffer shared across all 16 arcade games.
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width * height * 4],
        }
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.pixels.resize(width * height * 4, 0);
        }
    }

    pub fn clear(&mut self, color: Color) {
        for chunk in self.pixels.chunks_exact_mut(4) {
            chunk[0] = color.r;
            chunk[1] = color.g;
            chunk[2] = color.b;
            chunk[3] = color.a;
        }
    }

    /// Slightly decay framebuffer for phosphor persistence effect on vector games.
    pub fn fade(&mut self, keep_num: u8, keep_den: u8) {
        let num = keep_num as u16;
        let den = keep_den.max(1) as u16;
        for chunk in self.pixels.chunks_exact_mut(4) {
            chunk[0] = ((chunk[0] as u16 * num) / den) as u8;
            chunk[1] = ((chunk[1] as u16 * num) / den) as u8;
            chunk[2] = ((chunk[2] as u16 * num) / den) as u8;
            chunk[3] = 255;
        }
    }

    #[inline]
    pub fn set_px(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || c.a == 0 {
            return;
        }
        let idx = ((y as usize) * self.width + (x as usize)) * 4;
        if c.a == 255 {
            self.pixels[idx] = c.r;
            self.pixels[idx + 1] = c.g;
            self.pixels[idx + 2] = c.b;
            self.pixels[idx + 3] = 255;
        } else {
            let a = c.a as u16;
            let inv = 255 - a;
            self.pixels[idx] = ((self.pixels[idx] as u16 * inv + c.r as u16 * a) / 255) as u8;
            self.pixels[idx + 1] = ((self.pixels[idx + 1] as u16 * inv + c.g as u16 * a) / 255) as u8;
            self.pixels[idx + 2] = ((self.pixels[idx + 2] as u16 * inv + c.b as u16 * a) / 255) as u8;
            self.pixels[idx + 3] = 255;
        }
    }

    #[inline]
    pub fn add_px(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = ((y as usize) * self.width + (x as usize)) * 4;
        self.pixels[idx] = self.pixels[idx].saturating_add(c.r);
        self.pixels[idx + 1] = self.pixels[idx + 1].saturating_add(c.g);
        self.pixels[idx + 2] = self.pixels[idx + 2].saturating_add(c.b);
        self.pixels[idx + 3] = 255;
    }

    #[inline]
    pub fn get_px(&self, x: i32, y: i32) -> Color {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return Color::BLACK;
        }
        let idx = ((y as usize) * self.width + (x as usize)) * 4;
        Color::rgba(
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        )
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if w <= 0 || h <= 0 || c.a == 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                self.set_px(px, py, c);
            }
        }
    }

    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.fill_rect(x, y, w, 1, c);
        self.fill_rect(x, y + h - 1, w, 1, c);
        self.fill_rect(x, y, 1, h, c);
        self.fill_rect(x + w - 1, y, 1, h, c);
    }

    pub fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, c: Color) {
        if r <= 0 {
            self.set_px(cx, cy, c);
            return;
        }
        let r2 = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    self.set_px(cx + dx, cy + dy, c);
                }
            }
        }
    }

    pub fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: Color) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set_px(x0, y0, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    #[inline]
    fn blend_px_alpha(&mut self, x: i32, y: i32, c: Color, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a > 2 {
            self.set_px(x, y, Color::rgba(c.r, c.g, c.b, a));
        }
    }

    #[inline]
    fn add_px_scaled(&mut self, x: i32, y: i32, c: Color, factor: f32) {
        let f = factor.clamp(0.0, 1.0);
        if f > 0.01 {
            self.add_px(
                x,
                y,
                Color::rgb(
                    (c.r as f32 * f) as u8,
                    (c.g as f32 * f) as u8,
                    (c.b as f32 * f) as u8,
                ),
            );
        }
    }

    /// Anti-aliased subpixel line on arbitrary backgrounds.
    pub fn aa_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Color) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        if dx.abs() < 0.001 && dy.abs() < 0.001 {
            self.set_px(x0.round() as i32, y0.round() as i32, c);
            return;
        }
        if dx.abs() >= dy.abs() {
            let (sx, sy, ex, _ey) = if x0 <= x1 { (x0, y0, x1, y1) } else { (x1, y1, x0, y0) };
            let grad = dy / dx;
            let xi0 = sx.floor() as i32;
            let xi1 = ex.ceil() as i32;
            for xi in xi0..=xi1 {
                let fy = sy + grad * (xi as f32 - sx);
                let iy = fy.floor() as i32;
                let frac = fy - iy as f32;
                self.blend_px_alpha(xi, iy, c, 1.0 - frac);
                self.blend_px_alpha(xi, iy + 1, c, frac);
            }
        } else {
            let (sx, sy, _ex, ey) = if y0 <= y1 { (x0, y0, x1, y1) } else { (x1, y1, x0, y0) };
            let grad = dx / dy;
            let yi0 = sy.floor() as i32;
            let yi1 = ey.ceil() as i32;
            for yi in yi0..=yi1 {
                let fx = sx + grad * (yi as f32 - sy);
                let ix = fx.floor() as i32;
                let frac = fx - ix as f32;
                self.blend_px_alpha(ix, yi, c, 1.0 - frac);
                self.blend_px_alpha(ix + 1, yi, c, frac);
            }
        }
    }

    /// Subpixel anti-aliased CRT phosphor vector line with smooth bloom halo.
    pub fn glow_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Color) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let core = Color::rgb(
            c.r.saturating_add(48),
            c.g.saturating_add(48),
            c.b.saturating_add(48),
        );
        let halo = c.scale(0.28);
        if dx.abs() < 0.001 && dy.abs() < 0.001 {
            self.add_px(x0.round() as i32, y0.round() as i32, core);
            return;
        }
        if dx.abs() >= dy.abs() {
            let (sx, sy, ex) = if x0 <= x1 { (x0, y0, x1) } else { (x1, y1, x0) };
            let grad = dy / dx;
            let xi0 = sx.floor() as i32;
            let xi1 = ex.ceil() as i32;
            for xi in xi0..=xi1 {
                let fy = sy + grad * (xi as f32 - sx);
                let iy = fy.floor() as i32;
                let frac = fy - iy as f32;
                self.add_px_scaled(xi, iy - 1, halo, 1.0 - frac);
                self.add_px_scaled(xi, iy, core, 1.0 - frac);
                self.add_px_scaled(xi, iy + 1, core, frac);
                self.add_px_scaled(xi, iy + 2, halo, frac);
            }
        } else {
            let (sx, sy, ey) = if y0 <= y1 { (x0, y0, y1) } else { (x1, y1, y0) };
            let grad = dx / dy;
            let yi0 = sy.floor() as i32;
            let yi1 = ey.ceil() as i32;
            for yi in yi0..=yi1 {
                let fx = sx + grad * (yi as f32 - sy);
                let ix = fx.floor() as i32;
                let frac = fx - ix as f32;
                self.add_px_scaled(ix - 1, yi, halo, 1.0 - frac);
                self.add_px_scaled(ix, yi, core, 1.0 - frac);
                self.add_px_scaled(ix + 1, yi, core, frac);
                self.add_px_scaled(ix + 2, yi, halo, frac);
            }
        }
    }

    /// Draw crisp multi-color ASCII pixel-art sprite centered or top-left at `(x, y)`.
    pub fn draw_pixel_art(
        &mut self,
        x: i32,
        y: i32,
        rows: &[&str],
        palette: &[(char, Color)],
        flip_x: bool,
        scale: i32,
    ) {
        let s = scale.max(1);
        for (ry, row) in rows.iter().enumerate() {
            let w = row.len();
            for (rx, ch) in row.chars().enumerate() {
                if ch == '.' || ch == ' ' {
                    continue;
                }
                if let Some((_, col)) = palette.iter().find(|&&(k, _)| k == ch) {
                    let dx = if flip_x { w - 1 - rx } else { rx };
                    if s == 1 {
                        self.set_px(x + dx as i32, y + ry as i32, *col);
                    } else {
                        self.fill_rect(x + dx as i32 * s, y + ry as i32 * s, s, s, *col);
                    }
                }
            }
        }
    }

    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, c: Color, scale: i32) {
        let s = scale.max(1);
        let mut cx = x;
        for ch in text.chars() {
            if ch == '\n' {
                continue;
            }
            let rows = glyph_5x7(ch);
            for (ry, row_bits) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if (row_bits >> (4 - rx)) & 1 != 0 {
                        if s == 1 {
                            self.set_px(cx + rx, y + ry as i32, c);
                        } else {
                            self.fill_rect(cx + rx * s, y + ry as i32 * s, s, s, c);
                        }
                    }
                }
            }
            cx += 6 * s;
        }
    }

    pub fn draw_text_centered(&mut self, cx: i32, y: i32, text: &str, c: Color, scale: i32) {
        let w = (text.chars().count() as i32) * 6 * scale.max(1);
        self.draw_text(cx - w / 2, y, text, c, scale);
    }

    /// Draw an indexed sprite from `SpriteBank` with a 4..16 color slice (`colors[0]` transparent).
    pub fn draw_sprite(
        &mut self,
        bank: &SpriteBank,
        index: usize,
        x: i32,
        y: i32,
        colors: &[Color],
        flip_x: bool,
        flip_y: bool,
    ) {
        let Some(data) = bank.get(index) else {
            return;
        };
        let w = bank.width;
        let h = bank.height;
        for sy in 0..h {
            let dy = if flip_y { h - 1 - sy } else { sy };
            for sx in 0..w {
                let dx = if flip_x { w - 1 - sx } else { sx };
                let ci = data[sy * w + sx] as usize;
                if ci != 0 {
                    if let Some(&col) = colors.get(ci) {
                        self.set_px(x + dx as i32, y + dy as i32, col);
                    }
                }
            }
        }
    }

    /// Draw an indexed sprite scaled by an integer factor.
    pub fn draw_sprite_scaled(
        &mut self,
        bank: &SpriteBank,
        index: usize,
        x: i32,
        y: i32,
        colors: &[Color],
        flip_x: bool,
        flip_y: bool,
        scale: i32,
    ) {
        let s = scale.max(1);
        if s == 1 {
            self.draw_sprite(bank, index, x, y, colors, flip_x, flip_y);
            return;
        }
        let Some(data) = bank.get(index) else {
            return;
        };
        let w = bank.width;
        let h = bank.height;
        for sy in 0..h {
            let dy = if flip_y { h - 1 - sy } else { sy };
            for sx in 0..w {
                let dx = if flip_x { w - 1 - sx } else { sx };
                let ci = data[sy * w + sx] as usize;
                if ci != 0 {
                    if let Some(&col) = colors.get(ci) {
                        self.fill_rect(x + dx as i32 * s, y + dy as i32 * s, s, s, col);
                    }
                }
            }
        }
    }

    /// Draw a solid-colored 1bpp mask sprite (non-zero pixels rendered in `color`).
    pub fn draw_mono_sprite(
        &mut self,
        bank: &SpriteBank,
        index: usize,
        x: i32,
        y: i32,
        color: Color,
        flip_x: bool,
    ) {
        let Some(data) = bank.get(index) else {
            return;
        };
        let w = bank.width;
        let h = bank.height;
        for sy in 0..h {
            for sx in 0..w {
                if data[sy * w + sx] != 0 {
                    let dx = if flip_x { w - 1 - sx } else { sx };
                    self.set_px(x + dx as i32, y + sy as i32, color);
                }
            }
        }
    }

    /// Copy an RGBA8888 pixel slice of `(src_w x src_h)` directly into the canvas.
    pub fn blit_rgba(&mut self, src: &[u8], src_w: usize, src_h: usize) {
        if src_w == self.width && src_h == self.height && src.len() == self.pixels.len() {
            self.pixels.copy_from_slice(src);
            return;
        }
        let copy_w = src_w.min(self.width);
        let copy_h = src_h.min(self.height);
        for y in 0..copy_h {
            let s_off = y * src_w * 4;
            let d_off = y * self.width * 4;
            let bytes = copy_w * 4;
            if s_off + bytes <= src.len() && d_off + bytes <= self.pixels.len() {
                self.pixels[d_off..d_off + bytes].copy_from_slice(&src[s_off..s_off + bytes]);
            }
        }
    }
}
