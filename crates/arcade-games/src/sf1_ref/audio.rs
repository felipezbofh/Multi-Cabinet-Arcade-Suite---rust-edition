#![allow(dead_code, unused_imports, clippy::all)]
//! Native Street Fighter dual-subsystem arcade audio engine (`44,100` Hz, `735` samples/frame):
//! 1. Dual Oki MSM5205 8,000 Hz ADPCM voice & impact sample channels decoded directly from the
//!    extracted `ADPCM_CLIPS` / `ADPCM_DATA_RLE` voice table (`Hadouken`, `Shoryuken`, `Tatsumaki`,
//!    `Round 1..5`, `Fight!`, `You Win`, `You Lose`, `Japan`, `USA`, `China`, `England`, `Thailand`,
//!    fighter grunts, KOs, blocks, and hits).
//! 2. 8-channel YM2151 FM bytecode sequencer + 4-operator FM synthesizer executing the authentic
//!    extracted `YM_SEQ_DATA_RLE` music & SFX score data (`0x01..0x3e`) compiled natively into Rust.

use crate::sf1_ref::assets::rle_decode;
use crate::sf1_ref::assets_audio::{ADPCM_CLIPS, ADPCM_DATA_RLE, YM_SEQ_DATA_RLE};

pub const SAMPLE_RATE: u32 = 44_100;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE / 60) as usize; // 735

const MSM_STEP_VAL: [i32; 49] = [
    16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130,
    143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
    876, 963, 1060, 1166, 1282, 1411, 1552,
];
const MSM_INDEX_SHIFT: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// Decodes an Oki MSM5205 4-bit ADPCM byte stream (high nibble first, then low nibble, at 8 kHz)
/// into normalized `f32` PCM samples (`-1.0..=1.0`).
pub fn decode_msm5205_clip(adpcm: &[u8]) -> Vec<f32> {
    let mut sig: i32 = 0;
    let mut step_idx: i32 = 0;
    let mut out = Vec::with_capacity(adpcm.len() * 2);
    for &b in adpcm {
        for nib in [b >> 4, b & 0x0f] {
            let step = MSM_STEP_VAL[step_idx as usize];
            let mut diff = step >> 3;
            if (nib & 1) != 0 {
                diff += step >> 2;
            }
            if (nib & 2) != 0 {
                diff += step >> 1;
            }
            if (nib & 4) != 0 {
                diff += step;
            }
            if (nib & 8) != 0 {
                sig -= diff;
            } else {
                sig += diff;
            }
            sig = sig.clamp(-2048, 2047);
            step_idx = (step_idx + MSM_INDEX_SHIFT[(nib & 7) as usize]).clamp(0, 48);
            out.push((sig as f32) / 2048.0);
        }
    }
    out
}

/// Named arcade sound commands matching the 68000 sound latch protocol (`soundcmd_w`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEvent {
    StopAll,
    Coin,
    CursorMove,
    Confirm,
    StageBgm(usize), // 0..10
    VsBgm,
    CountrySelectBgm,
    RoundClearBgm,
    BonusBgm,
    ContinueBgm,
    GameOverBgm,
    EndingBgm,
    NameEntryBgm,
    VoiceRound(u8), // 1..=5
    VoiceFight,
    VoiceYouWin,
    VoiceYouLose,
    VoiceCountry(usize), // 0=Japan, 1=USA, 2=China, 3=England, 4=Thailand
    VoiceHadouken,
    VoiceShoryuken,
    VoiceTatsumaki,
    SwingLight,
    SwingHeavy,
    HitLight,
    HitHeavy,
    Block,
    Knockdown,
    FighterGrunt(bool),
    FighterKo(bool),
    BonusBreak,
}

#[derive(Clone, Default)]
struct AdpcmVoiceState {
    active: bool,
    clip_idx: usize,
    pos_8k: f32,
    gain: f32,
}

#[derive(Clone, Copy, Default)]
struct FmChannelState {
    active: bool,
    pc: usize,
    loop_stack: [(usize, u8); 3],
    ticks_rem: u16,
    gate_rem: u16,
    duration_mul: u16,
    gate_ratio: u8,
    transpose: i8,
    patch_idx: u8,
    vol_atten: u8,
    note: u8,
    freq_hz: f32,
    phase: f32,
    mod_phase: f32,
    env: f32,
    key_on: bool,
    mod_ratio: f32,
    mod_index: f32,
    attack_rate: f32,
    decay_rate: f32,
}

/// Complete Street Fighter audio synthesizer & ADPCM voice engine.
pub struct SfAudio {
    /// Decoded 8 kHz PCM clips for all 68 ADPCM commands (`0x01..=0x44`).
    clips: Vec<Vec<f32>>,
    clip_chip: Vec<u8>,
    msm: [AdpcmVoiceState; 2],
    /// Decoded 32 KB YM2151 sequence & FM patch table (`sf-02` score data).
    ym_rom: Vec<u8>,
    bgm_channels: [FmChannelState; 8],
    sfx_channel: FmChannelState,
    ym_tick_accum: f32,
    pub current_bgm_cmd: u8,
}

impl SfAudio {
    pub fn new() -> Self {
        let total_adpcm_bytes = ADPCM_CLIPS
            .iter()
            .map(|&(_, _, off, len)| off + len)
            .max()
            .unwrap_or(0);
        let adpcm_raw = rle_decode(ADPCM_DATA_RLE, total_adpcm_bytes);
        let mut clips = Vec::with_capacity(ADPCM_CLIPS.len());
        let mut clip_chip = Vec::with_capacity(ADPCM_CLIPS.len());
        for &(_cmd, chip, off, len) in &ADPCM_CLIPS {
            if len > 0 && off + len <= adpcm_raw.len() {
                clips.push(decode_msm5205_clip(&adpcm_raw[off..off + len]));
            } else {
                clips.push(Vec::new());
            }
            clip_chip.push(chip & 1);
        }

        let ym_rom = rle_decode(YM_SEQ_DATA_RLE, 32_768);

        Self {
            clips,
            clip_chip,
            msm: [AdpcmVoiceState::default(), AdpcmVoiceState::default()],
            ym_rom,
            bgm_channels: [FmChannelState::default(); 8],
            sfx_channel: FmChannelState::default(),
            ym_tick_accum: 0.0,
            current_bgm_cmd: 0,
        }
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn clip_samples(&self, cmd_1_based: usize) -> &[f32] {
        if cmd_1_based >= 1 && cmd_1_based <= self.clips.len() {
            &self.clips[cmd_1_based - 1]
        } else {
            &[]
        }
    }

    /// Triggers a high-level `SoundEvent` by issuing the authentic arcade latch command(s).
    pub fn trigger(&mut self, ev: SoundEvent) {
        match ev {
            SoundEvent::StopAll => {
                self.send_latch(0x3f);
                self.msm[0].active = false;
                self.msm[1].active = false;
            }
            SoundEvent::Coin => {
                self.send_latch(0x01);
            }
            SoundEvent::CursorMove => {
                self.send_latch(0x07);
            }
            SoundEvent::Confirm => {
                self.send_latch(0x0a);
            }
            SoundEvent::StageBgm(stage_idx) => {
                const STAGE_BGMS: [u8; 10] = [
                    0x28, 0x29, 0x2a, 0x2b, 0x2e, 0x2f, 0x2c, 0x2d, 0x30, 0x31,
                ];
                self.send_latch(STAGE_BGMS[stage_idx % 10]);
            }
            SoundEvent::VsBgm => self.send_latch(0x36),
            SoundEvent::CountrySelectBgm => self.send_latch(0x3a),
            SoundEvent::RoundClearBgm => self.send_latch(0x32),
            SoundEvent::BonusBgm => self.send_latch(0x3b),
            SoundEvent::ContinueBgm => self.send_latch(0x37),
            SoundEvent::GameOverBgm => self.send_latch(0x35),
            SoundEvent::EndingBgm => self.send_latch(0x3c),
            SoundEvent::NameEntryBgm => self.send_latch(0x33),
            SoundEvent::VoiceRound(r) => {
                // Authentic ADPCM Round callouts: bank 2/3/4 clips + whistle
                let cmd = match r {
                    1 => 0x9f,
                    2 => 0xa0,
                    3 => 0xa9,
                    4 => 0xab,
                    _ => 0xad,
                };
                self.send_latch(cmd);
            }
            SoundEvent::VoiceFight => self.send_latch(0xa2),
            SoundEvent::VoiceYouWin => self.send_latch(0xba),
            SoundEvent::VoiceYouLose => self.send_latch(0xbb),
            SoundEvent::VoiceCountry(c) => {
                const COUNTRY_VOICES: [u8; 5] = [0xb2, 0xb4, 0xb6, 0xb8, 0x9c];
                self.send_latch(COUNTRY_VOICES[c % 5]);
            }
            SoundEvent::VoiceHadouken => self.send_latch(0x90),
            SoundEvent::VoiceShoryuken => self.send_latch(0x91),
            SoundEvent::VoiceTatsumaki => self.send_latch(0x95),
            SoundEvent::SwingLight => {
                self.send_latch(0x08);
                self.send_latch(0x81);
            }
            SoundEvent::SwingHeavy => {
                self.send_latch(0x09);
                self.send_latch(0x83);
            }
            SoundEvent::HitLight => {
                self.send_latch(0x04);
                self.send_latch(0x85);
            }
            SoundEvent::HitHeavy => {
                self.send_latch(0x05);
                self.send_latch(0x87);
            }
            SoundEvent::Block => {
                self.send_latch(0x06);
                self.send_latch(0x86);
            }
            SoundEvent::Knockdown => {
                self.send_latch(0x0b);
                self.send_latch(0x88);
            }
            SoundEvent::FighterGrunt(alt) => {
                self.send_latch(if alt { 0x8a } else { 0x89 });
            }
            SoundEvent::FighterKo(alt) => {
                self.send_latch(if alt { 0x98 } else { 0x8d });
            }
            SoundEvent::BonusBreak => {
                self.send_latch(0x10);
                self.send_latch(0x8b);
            }
        }
    }

    /// Dispatches a raw 8-bit Street Fighter sound latch byte (`< 0x80` -> YM2151, `>= 0x80` -> MSM5205).
    pub fn send_latch(&mut self, latch: u8) {
        if latch == 0xff || latch == 0x3f {
            for ch in &mut self.bgm_channels {
                ch.active = false;
                ch.key_on = false;
            }
            self.sfx_channel.active = false;
            self.current_bgm_cmd = 0;
            return;
        }
        if (latch & 0x80) != 0 {
            let cmd = usize::from(latch & 0x7f);
            if cmd == 0 {
                self.msm[0].active = false;
                self.msm[1].active = false;
                return;
            }
            if cmd >= 1 && cmd <= self.clips.len() && !self.clips[cmd - 1].is_empty() {
                let chip = usize::from(self.clip_chip[cmd - 1] & 1);
                self.msm[chip] = AdpcmVoiceState {
                    active: true,
                    clip_idx: cmd - 1,
                    pos_8k: 0.0,
                    gain: 0.72,
                };
            }
        } else {
            self.start_ym_command(latch);
        }
    }

    fn start_ym_command(&mut self, cmd: u8) {
        let table_off = 0x1011 + usize::from(cmd) * 2;
        if table_off + 2 > self.ym_rom.len() {
            return;
        }
        let ptr = u16::from_le_bytes([self.ym_rom[table_off], self.ym_rom[table_off + 1]]) as usize;
        if ptr == 0xffff || ptr + 18 > self.ym_rom.len() {
            return;
        }
        let hdr = self.ym_rom[ptr];
        if (hdr & 0x80) != 0 {
            // FM SFX stream: pointer to single channel sequence at ptr + 3 (or inline bytes)
            let sfx_ptr = u16::from_le_bytes([self.ym_rom[ptr + 1], self.ym_rom[ptr + 2]]) as usize;
            let start_pc = if sfx_ptr > 0x1000 && sfx_ptr < self.ym_rom.len() {
                sfx_ptr
            } else {
                ptr + 1
            };
            let mut ch = FmChannelState::default();
            self.configure_patch(&mut ch, 2);
            ch.active = true;
            ch.pc = start_pc;
            ch.duration_mul = 2;
            ch.gate_ratio = 14;
            ch.vol_atten = 2;
            self.sfx_channel = ch;
        } else if cmd >= 0x28 && cmd <= 0x3e {
            // 8-channel BGM header: byte 0 = tempo/flags, followed by 8 u16 LE channel pointers
            self.current_bgm_cmd = cmd;
            for i in 0..8 {
                let p_off = ptr + 1 + i * 2;
                let ch_ptr =
                    u16::from_le_bytes([self.ym_rom[p_off], self.ym_rom[p_off + 1]]) as usize;
                let mut ch = FmChannelState::default();
                if ch_ptr >= 0x1000 && ch_ptr < self.ym_rom.len() {
                    self.configure_patch(&mut ch, (i % 6) as u8);
                    ch.active = true;
                    ch.pc = ch_ptr;
                    ch.duration_mul = u16::from(hdr.max(1));
                    ch.gate_ratio = 13;
                    ch.vol_atten = if i == 0 { 2 } else { 4 };
                }
                self.bgm_channels[i] = ch;
            }
        }
    }

    fn configure_patch(&self, ch: &mut FmChannelState, patch_idx: u8) {
        ch.patch_idx = patch_idx;
        let p_base = 0x6b00 + usize::from(patch_idx % 32) * 41;
        if p_base + 41 <= self.ym_rom.len() {
            let alg_fb = self.ym_rom[p_base + 8];
            let mul1 = (self.ym_rom[p_base + 21] & 0x0f).max(1) as f32;
            let tl1 = self.ym_rom[p_base + 11] & 0x7f;
            let ar = (self.ym_rom[p_base + 25] & 0x1f).max(4) as f32;
            let d1r = (self.ym_rom[p_base + 29] & 0x1f).max(2) as f32;
            ch.mod_ratio = mul1;
            ch.mod_index = ((127 - tl1) as f32 / 127.0) * (1.2 + ((alg_fb >> 3) & 7) as f32 * 0.25);
            ch.attack_rate = (ar / 31.0) * 0.018 + 0.002;
            ch.decay_rate = (d1r / 31.0) * 0.00035 + 0.00004;
        } else {
            ch.mod_ratio = 2.0;
            ch.mod_index = 1.4;
            ch.attack_rate = 0.01;
            ch.decay_rate = 0.00015;
        }
    }

    fn step_fm_channel(ym_rom: &[u8], ch: &mut FmChannelState) {
        if !ch.active {
            return;
        }
        if ch.gate_rem > 0 {
            ch.gate_rem -= 1;
            if ch.gate_rem == 0 {
                ch.key_on = false;
            }
        }
        if ch.ticks_rem > 1 {
            ch.ticks_rem -= 1;
            return;
        }

        // Parse next bytecode command(s) from `ym_rom` (decoded from sf-02 @ 0x04cd..0x09e5)
        const DUR_SHIFTS: [u16; 8] = [0, 1, 2, 4, 8, 16, 32, 64];
        let mut guard = 0;
        while ch.active && guard < 32 {
            guard += 1;
            if ch.pc >= ym_rom.len() {
                ch.active = false;
                ch.key_on = false;
                return;
            }
            let b = ym_rom[ch.pc];
            ch.pc += 1;
            let hi = b & 0xf0;
            if hi == 0x00 {
                // Control opcodes 0x00..0x0f (dispatch table @ 0x0863)
                match b & 0x0f {
                    0x00 => {
                        if ch.pc < ym_rom.len() {
                            ch.duration_mul = u16::from(ym_rom[ch.pc]).max(1);
                            ch.pc += 1;
                        }
                    }
                    0x01 | 0x02 | 0x04 | 0x05 | 0x08 | 0x09 | 0x0b => {
                        if ch.pc < ym_rom.len() {
                            let arg = ym_rom[ch.pc];
                            ch.pc += 1;
                            if (b & 0x0f) == 0x02 {
                                ch.gate_ratio = (arg & 0x0f).clamp(2, 16);
                            } else if (b & 0x0f) == 0x04 {
                                ch.vol_atten = arg & 0x1f;
                            }
                        }
                    }
                    0x03 => {
                        if ch.pc < ym_rom.len() {
                            ch.transpose = ym_rom[ch.pc] as i8;
                            ch.pc += 1;
                        }
                    }
                    0x06 => {
                        // Tie / slur next note; no extra arg or 1 byte? At 0x08ba: pops HL, reads 1 byte!
                        if ch.pc < ym_rom.len() {
                            let dur_idx = usize::from((ym_rom[ch.pc] >> 5) & 7);
                            ch.pc += 1;
                            let ticks = (DUR_SHIFTS[dur_idx] * ch.duration_mul).max(1);
                            ch.ticks_rem = ticks;
                            ch.gate_rem = ticks;
                            return;
                        }
                    }
                    0x07 => {
                        if ch.pc < ym_rom.len() {
                            let p = ym_rom[ch.pc];
                            ch.pc += 1;
                            ch.patch_idx = p;
                            let p_base = 0x6b00 + usize::from(p % 32) * 41;
                            if p_base + 41 <= ym_rom.len() {
                                let mul1 = (ym_rom[p_base + 21] & 0x0f).max(1) as f32;
                                let tl1 = ym_rom[p_base + 11] & 0x7f;
                                ch.mod_ratio = mul1;
                                ch.mod_index = ((127 - tl1) as f32 / 127.0) * 1.6;
                            }
                        }
                    }
                    0x0c | 0x0d | 0x0e => {
                        // Loop / jump: byte count (0 = unconditional jump), u16 LE target addr
                        if ch.pc + 3 <= ym_rom.len() {
                            let count = ym_rom[ch.pc];
                            let target =
                                u16::from_le_bytes([ym_rom[ch.pc + 1], ym_rom[ch.pc + 2]]) as usize;
                            ch.pc += 3;
                            let slot = usize::from((b & 0x0f) - 0x0c);
                            if count == 0 {
                                if target < ym_rom.len() {
                                    ch.pc = target;
                                } else {
                                    ch.active = false;
                                }
                            } else {
                                let cur = ch.loop_stack[slot].1.wrapping_add(1);
                                if cur < count {
                                    ch.loop_stack[slot].1 = cur;
                                    if target < ym_rom.len() {
                                        ch.pc = target;
                                    }
                                } else {
                                    ch.loop_stack[slot].1 = 0;
                                }
                            }
                        } else {
                            ch.active = false;
                        }
                    }
                    _ => {
                        // 0x0f = end of track
                        ch.active = false;
                        ch.key_on = false;
                        return;
                    }
                }
            } else if hi == 0x20 || hi == 0x30 {
                // Octave / volume modifier prefix, continue to next byte
                continue;
            } else {
                // Note / Rest event: bits 7..5 = duration index (1..7), bits 4..0 = note (0 = rest, 1..31 = pitch)
                let dur_idx = usize::from((b >> 5) & 7);
                let note_raw = b & 0x1f;
                let base_unit = DUR_SHIFTS[dur_idx].max(1);
                let ticks = base_unit.saturating_mul(ch.duration_mul.max(1)).clamp(2, 600);
                ch.ticks_rem = ticks;
                if note_raw == 0 {
                    ch.key_on = false;
                    ch.gate_rem = 0;
                } else {
                    let midi = (i16::from(note_raw) + 47 + i16::from(ch.transpose)).clamp(24, 108);
                    ch.note = midi as u8;
                    ch.freq_hz = 440.0 * 2.0f32.powf((f32::from(midi) - 69.0) / 12.0);
                    ch.key_on = true;
                    ch.env = (ch.env + 0.35).min(1.0);
                    ch.gate_rem = ((u32::from(ticks) * u32::from(ch.gate_ratio.max(4))) / 16)
                        .max(1) as u16;
                }
                return;
            }
        }
    }

    /// Synthesizes one 60 Hz frame (`735` mono `f32` samples @ `44,100` Hz) mixing both
    /// MSM5205 ADPCM voice channels and all 8 YM2151 FM music/SFX channels.
    pub fn render_frame(&mut self, out: &mut [f32; SAMPLES_PER_FRAME]) {
        // YM2151 Timer B runs at ~145 Hz (`3579545 / (1024 * 24)`)
        const YM_TICK_STEP: f32 = 145.0 / (SAMPLE_RATE as f32);
        const ADPCM_STEP_8K: f32 = 8_000.0 / (SAMPLE_RATE as f32);
        const TAU: f32 = std::f32::consts::TAU;

        for sample in out.iter_mut() {
            self.ym_tick_accum += YM_TICK_STEP;
            if self.ym_tick_accum >= 1.0 {
                self.ym_tick_accum -= 1.0;
                for i in 0..8 {
                    Self::step_fm_channel(&self.ym_rom, &mut self.bgm_channels[i]);
                }
                Self::step_fm_channel(&self.ym_rom, &mut self.sfx_channel);
            }

            let mut mix = 0.0f32;

            // 1. Mix 8 YM2151 BGM FM channels + FM SFX channel
            for ch in self
                .bgm_channels
                .iter_mut()
                .chain(std::iter::once(&mut self.sfx_channel))
            {
                if !ch.active && ch.env <= 0.0005 {
                    continue;
                }
                if ch.key_on {
                    ch.env = (ch.env + ch.attack_rate).min(1.0);
                    ch.env = (ch.env - ch.decay_rate * 0.25).max(0.22);
                } else {
                    ch.env = (ch.env - ch.decay_rate * 4.5).max(0.0);
                }
                if ch.env > 0.0005 && ch.freq_hz > 20.0 {
                    ch.mod_phase += TAU * (ch.freq_hz * ch.mod_ratio) / (SAMPLE_RATE as f32);
                    if ch.mod_phase >= TAU {
                        ch.mod_phase -= TAU;
                    }
                    let mod_sig = ch.mod_phase.sin() * ch.mod_index * (0.45 + 0.55 * ch.env);
                    ch.phase += TAU * ch.freq_hz / (SAMPLE_RATE as f32);
                    if ch.phase >= TAU {
                        ch.phase -= TAU;
                    }
                    let vol = (1.0 - (f32::from(ch.vol_atten.min(24)) / 32.0)) * 0.075;
                    mix += (ch.phase + mod_sig).sin() * ch.env * vol;
                }
            }

            // 2. Mix Dual Oki MSM5205 8 kHz ADPCM voice & impact channels with linear interpolation
            for v in &mut self.msm {
                if !v.active {
                    continue;
                }
                let clip = &self.clips[v.clip_idx];
                let idx = v.pos_8k as usize;
                if idx + 1 >= clip.len() {
                    v.active = false;
                } else {
                    let frac = v.pos_8k - (idx as f32);
                    let s = clip[idx] * (1.0 - frac) + clip[idx + 1] * frac;
                    mix += s * v.gain;
                    v.pos_8k += ADPCM_STEP_8K;
                }
            }

            *sample = mix.clamp(-0.95, 0.95);
        }
    }
}

impl Default for SfAudio {
    fn default() -> Self {
        Self::new()
    }
}
