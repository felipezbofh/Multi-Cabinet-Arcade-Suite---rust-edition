use crate::dk_arcade::assets::fonts::TextColor;
use crate::dk_arcade::assets::sprites::{draw_sprite_i, SpriteId};
use crate::dk_arcade::backend::{Renderer, Rgb};
use crate::dk_arcade::core::input::{Action, InputState};
use crate::dk_arcade::core::math::Vec2i;

pub const SCORE_NAME_LEN: usize = 3;
pub const HISCORE_TABLE_SIZE: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HiscoreEntry {
    pub name: String,
    pub value: i32,
}

impl Default for HiscoreEntry {
    fn default() -> Self {
        Self {
            name: "---".to_string(),
            value: 0,
        }
    }
}

pub type HiscoreTable = [HiscoreEntry; HISCORE_TABLE_SIZE];

#[derive(Debug, Clone)]
pub struct HiscoresState {
    table: HiscoreTable,
}

impl Default for HiscoresState {
    fn default() -> Self {
        Self::new()
    }
}

impl HiscoresState {
    pub fn new() -> Self {
        Self {
            table: [
                HiscoreEntry { name: "I.M".to_string(), value: 2500 },
                HiscoreEntry { name: "PAU".to_string(), value: 4000 },
                HiscoreEntry { name: "J.M".to_string(), value: 5500 },
                HiscoreEntry { name: "D.K".to_string(), value: 7650 },
                HiscoreEntry { name: "NIN".to_string(), value: 10000 },
            ],
        }
    }

    pub fn sync_external_high(&mut self, top: i32) {
        if top > self.get_top_hiscore() {
            self.table[HISCORE_TABLE_SIZE - 1].value = top;
        }
    }

    pub fn get_hiscore_table(&self) -> &HiscoreTable {
        &self.table
    }

    pub fn get_top_hiscore(&self) -> i32 {
        self.table[HISCORE_TABLE_SIZE - 1].value
    }

    pub fn is_hiscore(&self, new_score: i32) -> bool {
        new_score > self.table[0].value
    }

    pub fn insert_hiscore(&mut self, name: String, new_score: i32) {
        if !self.is_hiscore(new_score) {
            return;
        }
        let mut table_pos = 0usize;
        while table_pos < HISCORE_TABLE_SIZE && new_score > self.table[table_pos].value {
            table_pos += 1;
        }
        let insert_idx = table_pos.saturating_sub(1).min(HISCORE_TABLE_SIZE - 1);
        for i in 0..insert_idx {
            self.table[i] = self.table[i + 1].clone();
        }
        self.table[insert_idx] = HiscoreEntry {
            name,
            value: new_score,
        };
    }

    pub fn draw_hiscore_table(&self, renderer: &mut dyn Renderer, left_px: i32, bottom_px: i32) {
        const PREFIXES: [&str; HISCORE_TABLE_SIZE] = ["1ST", "2ND", "3RD", "4TH", "5TH"];
        for (i, prefix) in PREFIXES.iter().enumerate() {
            let txt_color = if i < HISCORE_TABLE_SIZE / 2 {
                TextColor::Yellow
            } else {
                TextColor::Red
            };
            let y_px = bottom_px + (i as i32 * 16);
            let table_index = HISCORE_TABLE_SIZE - 1 - i;
            renderer.draw_text(left_px as f32, y_px as f32, prefix, txt_color);
            let score_str = format!("{:07}", self.table[table_index].value.max(0));
            renderer.draw_text((left_px + 35) as f32, y_px as f32, &score_str, txt_color);
            renderer.draw_text(
                (left_px + 100) as f32,
                y_px as f32,
                &self.table[table_index].name,
                txt_color,
            );
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct KeypadKey {
    position_px: Vec2i,
    key: char,
}

const CHAR_KEY_COUNT: usize = 26;
const SYM_KEY_COUNT: usize = 2;
const CTRL_KEY_COUNT: usize = 2;
const KEY_COUNT: usize = CHAR_KEY_COUNT + SYM_KEY_COUNT + CTRL_KEY_COUNT;

const KEYS_PER_ROW: usize = 10;
const KEY_SPACING: i32 = 13;
const KEY_SIZE: i32 = 8;
const RUB_END_WIDTH_PX: f32 = 14.0;
const RUB_END_HEIGHT_PX: f32 = 5.0;
const FOCUS_BOX_PADDING: i32 = 2;
const KEY_REPEAT_PERIOD_S: f32 = 0.1;
const REG_TIME_PERIOD_S: f32 = 30.0;
const SIGNAL_SUCCESS_PERIOD_S: f32 = 3.0;

fn build_keypad() -> [KeypadKey; KEY_COUNT] {
    let mut keys = [KeypadKey {
        position_px: Vec2i::new(0, 0),
        key: 'A',
    }; KEY_COUNT];
    for (i, slot) in keys.iter_mut().take(CHAR_KEY_COUNT).enumerate() {
        let col = (i % KEYS_PER_ROW) as i32;
        let row = (i / KEYS_PER_ROW) as i32;
        slot.position_px = Vec2i::new(48 + col * KEY_SPACING, 88 + row * KEY_SPACING);
        slot.key = (b'A' + i as u8) as char;
    }
    let mut index = CHAR_KEY_COUNT;
    keys[index] = KeypadKey {
        position_px: Vec2i::new(126, 114),
        key: '.',
    };
    index += 1;
    keys[index] = KeypadKey {
        position_px: Vec2i::new(139, 114),
        key: '-',
    };
    index += 1;
    keys[index] = KeypadKey {
        position_px: Vec2i::new(152, 115),
        key: 'r',
    };
    index += 1;
    keys[index] = KeypadKey {
        position_px: Vec2i::new(170, 115),
        key: 'e',
    };
    keys
}

#[derive(Debug, Clone)]
pub struct NameRegState {
    key_pad: [KeypadKey; KEY_COUNT],
    focused_key_index: usize,
    key_repeat_clock_s: f32,
    input_name: String,
    input_hiscore: i32,
    expiration_clock_s: f32,
    score_registered: bool,
    reg_done: bool,
}

impl Default for NameRegState {
    fn default() -> Self {
        Self::new()
    }
}

impl NameRegState {
    pub fn new() -> Self {
        Self {
            key_pad: build_keypad(),
            focused_key_index: 0,
            key_repeat_clock_s: 0.0,
            input_name: String::new(),
            input_hiscore: 0,
            expiration_clock_s: 0.0,
            score_registered: false,
            reg_done: false,
        }
    }

    pub fn on_enter(&mut self, new_hiscore: i32) {
        self.focused_key_index = 0;
        self.input_name.clear();
        self.input_hiscore = new_hiscore;
        self.key_repeat_clock_s = 0.0;
        self.expiration_clock_s = 0.0;
        self.score_registered = false;
        self.reg_done = false;
    }

    pub fn update(&mut self, dt_s: f32, input: &InputState, hiscores: &mut HiscoresState) {
        self.expiration_clock_s += dt_s;
        self.key_repeat_clock_s += dt_s;
        if (self.score_registered && self.expiration_clock_s > SIGNAL_SUCCESS_PERIOD_S)
            || (!self.score_registered && self.expiration_clock_s > REG_TIME_PERIOD_S)
        {
            self.reg_done = true;
        }
        if self.key_repeat_clock_s > KEY_REPEAT_PERIOD_S {
            if input.is_action_triggered(Action::MenuPrev) {
                self.key_repeat_clock_s = 0.0;
                self.focused_key_index = if self.focused_key_index == 0 {
                    KEY_COUNT - 1
                } else {
                    self.focused_key_index - 1
                };
            }
            if input.is_action_triggered(Action::MenuNext) {
                self.key_repeat_clock_s = 0.0;
                self.focused_key_index = (self.focused_key_index + 1) % KEY_COUNT;
            }
            if input.is_action_triggered(Action::MenuUp) {
                self.key_repeat_clock_s = 0.0;
                self.focused_key_index =
                    (self.focused_key_index + KEY_COUNT - KEYS_PER_ROW) % KEY_COUNT;
            }
            if input.is_action_triggered(Action::MenuDown) {
                self.key_repeat_clock_s = 0.0;
                self.focused_key_index = (self.focused_key_index + KEYS_PER_ROW) % KEY_COUNT;
            }
        }
        if input.is_action_triggered(Action::MenuBack) && !self.score_registered {
            self.input_name.pop();
        }
        if input.is_action_triggered(Action::MenuEnter) && self.input_name.len() < SCORE_NAME_LEN {
            let input_key = self.key_pad[self.focused_key_index].key;
            if input_key == 'r' {
                self.input_name.pop();
            } else if input_key == 'e' {
                while self.input_name.len() < SCORE_NAME_LEN {
                    self.input_name.push('-');
                }
            } else {
                self.input_name.push(input_key);
            }

            if self.input_name.len() >= SCORE_NAME_LEN {
                hiscores.insert_hiscore(self.input_name.clone(), self.input_hiscore);
                self.score_registered = true;
                self.expiration_clock_s = 0.0;
            }
        }
    }

    pub fn draw(&self, renderer: &mut dyn Renderer, hiscores: &HiscoresState) {
        renderer.draw_text(48.0, 48.0, "NAME REGISTRATION", TextColor::Red);
        renderer.draw_text(64.0, 64.0, "NAME:___", TextColor::Cyan);
        renderer.draw_text(104.0, 62.0, &self.input_name, TextColor::Cyan);

        if self.score_registered {
            renderer.draw_text(16.0, 144.0, "YOUR NAME WAS REGISTERED", TextColor::Cyan);
        } else {
            renderer.draw_text(55.0, 144.0, "REGI TIME", TextColor::Cyan);
            let remaining = (REG_TIME_PERIOD_S - self.expiration_clock_s).max(0.0) as i32;
            renderer.draw_text(140.0, 144.0, &format!("<{remaining}>"), TextColor::Cyan);
        }

        let mut buf = [0u8; 4];
        for key in &self.key_pad {
            if key.key == 'r' {
                draw_sprite_i(renderer, SpriteId::Rub, key.position_px, false, false);
            } else if key.key == 'e' {
                draw_sprite_i(renderer, SpriteId::End, key.position_px, false, false);
            } else {
                let s = key.key.encode_utf8(&mut buf);
                renderer.draw_text(
                    key.position_px.x as f32,
                    key.position_px.y as f32,
                    s,
                    TextColor::Green,
                );
            }
        }

        hiscores.draw_hiscore_table(renderer, 20, 160);

        let focused = self.key_pad[self.focused_key_index];
        let white = Rgb::new(255, 255, 255);
        if focused.key == 'r' || focused.key == 'e' {
            renderer.draw_rect_outline(
                (focused.position_px.x - FOCUS_BOX_PADDING) as f32,
                (focused.position_px.y - FOCUS_BOX_PADDING - 2) as f32,
                (focused.position_px.x as f32 + RUB_END_WIDTH_PX) + FOCUS_BOX_PADDING as f32,
                (focused.position_px.y as f32 + RUB_END_HEIGHT_PX) + FOCUS_BOX_PADDING as f32 + 1.0,
                1.0,
                white,
            );
        } else {
            renderer.draw_rect_outline(
                (focused.position_px.x - FOCUS_BOX_PADDING) as f32,
                (focused.position_px.y - FOCUS_BOX_PADDING - 1) as f32,
                (focused.position_px.x + KEY_SIZE + FOCUS_BOX_PADDING) as f32,
                (focused.position_px.y + KEY_SIZE + FOCUS_BOX_PADDING - 1) as f32,
                1.0,
                white,
            );
        }
    }

    pub fn is_done(&self) -> bool {
        self.reg_done
    }
}
