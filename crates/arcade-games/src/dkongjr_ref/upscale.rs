//! Smooths the small art up to the picture's resolution (two passes of Scale2x).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::assets::{glyph, Sprite};

/// A grid of colour codes at [`super::game::RENDER_SCALE`] times the source size.
pub struct Upscaled {
    pub w: usize,
    pub h: usize,
    pub codes: Vec<u8>,
}

/// Doubles a grid, rounding off staircase corners. Edges repeat, so tiles still join.
fn scale2x(src: &Upscaled) -> Upscaled {
    let (w, h) = (src.w, src.h);
    let at = |x: usize, y: usize| src.codes[y * w + x];
    let mut codes = vec![0; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let p = at(x, y);
            let (a, d) = (at(x, y.saturating_sub(1)), at(x, (y + 1).min(h - 1)));
            let (c, b) = (at(x.saturating_sub(1), y), at((x + 1).min(w - 1), y));
            let mut out = [p; 4];
            if a != d && c != b {
                if c == a {
                    out[0] = a;
                }
                if a == b {
                    out[1] = b;
                }
                if d == c {
                    out[2] = c;
                }
                if b == d {
                    out[3] = d;
                }
            }
            let top = y * 2 * w * 2 + x * 2;
            codes[top..top + 2].copy_from_slice(&out[..2]);
            codes[top + w * 2..top + w * 2 + 2].copy_from_slice(&out[2..]);
        }
    }
    Upscaled { w: w * 2, h: h * 2, codes }
}

fn enlarge(rows: &[&[u8]]) -> Upscaled {
    let small = Upscaled { w: rows[0].len(), h: rows.len(), codes: rows.concat() };
    scale2x(&scale2x(&small))
}

thread_local! {
    static SPRITES: RefCell<HashMap<(usize, usize), Rc<Upscaled>>> = RefCell::default();
    static GLYPHS: RefCell<HashMap<char, Rc<Upscaled>>> = RefCell::default();
}

pub fn upscaled(s: Sprite) -> Rc<Upscaled> {
    SPRITES.with(|cache| {
        cache
            .borrow_mut()
            .entry((s.as_ptr() as usize, s.len()))
            .or_insert_with(|| Rc::new(enlarge(&s.iter().map(|r| r.as_bytes()).collect::<Vec<_>>())))
            .clone()
    })
}

/// A font character, with `X` for lit pixels.
pub fn upscaled_glyph(ch: char) -> Rc<Upscaled> {
    GLYPHS.with(|cache| {
        cache
            .borrow_mut()
            .entry(ch)
            .or_insert_with(|| {
                let rows: Vec<[u8; 7]> = glyph(ch)
                    .iter()
                    .map(|bits| std::array::from_fn(|col| if bits & (64 >> col) != 0 { b'X' } else { b'.' }))
                    .collect();
                Rc::new(enlarge(&rows.iter().map(|r| &r[..]).collect::<Vec<_>>()))
            })
            .clone()
    })
}
