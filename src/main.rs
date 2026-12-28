use arcade_core::{
    ArcadeGame, AudioEngine, AudioEvent, Canvas, Color, ControllerProfileKind, GameContext, GameId,
    HighScoreStore, InputManager, InputState, KeyboardSnapshot, PhysicalButton, RumbleRequest,
    STREAM_SAMPLE_RATE,
};
use arcade_games::{create_game, gpu_shared::gpu_offload_summary};
use eframe::egui;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "macos")]
mod macos_loop {
    use std::ffi::{c_char, c_void};
    use std::ptr;
    use std::sync::atomic::{AtomicPtr, Ordering};

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFRunLoopCommonModes: *const c_void;
        fn CFAbsoluteTimeGetCurrent() -> f64;
        fn CFRunLoopGetMain() -> *mut c_void;
        fn CFRunLoopWakeUp(rl: *mut c_void);
        fn CFRunLoopTimerCreate(
            allocator: *const c_void,
            fire_date: f64,
            interval: f64,
            flags: usize,
            order: isize,
            callout: extern "C" fn(*mut c_void, *mut c_void),
            context: *mut c_void,
        ) -> *mut c_void;
        fn CFRunLoopAddTimer(rl: *mut c_void, timer: *mut c_void, mode: *const c_void);
        fn CFRunLoopTimerInvalidate(timer: *mut c_void);
        fn CFRelease(cf: *const c_void);
    }

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
        fn objc_retain(obj: *mut c_void) -> *mut c_void;
        fn objc_release(obj: *mut c_void);
    }

    static TIMER: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
    static ACTIVITY_TOKEN: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

    extern "C" fn timer_tick(_timer: *mut c_void, _info: *mut c_void) {}

    /// Install a lightweight CoreFoundation main-runloop timer and hold a
    /// `NSActivityUserInitiatedAllowingIdleSystemSleep | NSActivityLatencyCritical` token
    /// so macOS never coalesces timers or naps Cocoa when the mouse is idle.
    pub fn install_frame_pacer() {
        unsafe {
            if TIMER.load(Ordering::Relaxed).is_null() {
                let now = CFAbsoluteTimeGetCurrent();
                let timer = CFRunLoopTimerCreate(
                    ptr::null(),
                    now + 0.008,
                    0.008,
                    0,
                    0,
                    timer_tick,
                    ptr::null_mut(),
                );
                if !timer.is_null() {
                    CFRunLoopAddTimer(CFRunLoopGetMain(), timer, kCFRunLoopCommonModes);
                    TIMER.store(timer, Ordering::Relaxed);
                }
            }
            if ACTIVITY_TOKEN.load(Ordering::Relaxed).is_null() {
                let msg_cls0: extern "C" fn(*const c_void, *const c_void) -> *mut c_void =
                    std::mem::transmute(objc_msgSend as *const c_void);
                let msg_cls_str: extern "C" fn(*const c_void, *const c_void, *const c_char) -> *mut c_void =
                    std::mem::transmute(objc_msgSend as *const c_void);

                // ObjC helpers from src/macos_activity.m (built via build.rs on macOS).
                unsafe extern "C" {
                    fn arc_activity_begin(pinfo: *mut c_void, opts: u64, reason: *mut c_void) -> *mut c_void;
                    fn arc_activity_begin3(
                        pinfo: *mut c_void,
                        opts: u64,
                        reason: *mut c_void,
                        exp_block: *mut c_void,
                    ) -> *mut c_void;
                    fn arc_noop_block() -> *mut c_void;
                    fn arc_pinfo_supports3(pinfo: *mut c_void) -> i32;
                    fn arc_exc_threw() -> i32;
                    fn arc_exc_name() -> *const c_char;
                    fn arc_exc_reason() -> *const c_char;
                }

                let proc_cls = objc_getClass(c"NSProcessInfo".as_ptr());
                let str_cls = objc_getClass(c"NSString".as_ptr());
                if !proc_cls.is_null() && !str_cls.is_null() {
                    let pinfo = msg_cls0(proc_cls, sel_registerName(c"processInfo".as_ptr()));
                    let reason = msg_cls_str(
                        str_cls,
                        sel_registerName(c"stringWithUTF8String:".as_ptr()),
                        c"Rust Arcade 60/120Hz frame pacing".as_ptr(),
                    );
                    if !pinfo.is_null() && !reason.is_null() {
                        let opts: u64 = (0x00FF_FFFF & !(1 << 20)) | 0xFF00_0000_0000;
                        let token = if arc_pinfo_supports3(pinfo) != 0 {
                            let blk = arc_noop_block();
                            let t = arc_activity_begin3(pinfo, opts, reason, blk);
                            if t.is_null() {
                                objc_release(blk);
                                arc_activity_begin(pinfo, 0x00FF_FFFF, reason)
                            } else {
                                objc_release(blk);
                                t
                            }
                        } else {
                            arc_activity_begin(pinfo, 0x00FF_FFFF, reason)
                        };
                        if token.is_null() && arc_exc_threw() != 0 {
                            eprintln!(
                                "ARC: NSActivity begin threw: {} — {}",
                                std::ffi::CStr::from_ptr(arc_exc_name()).to_string_lossy(),
                                std::ffi::CStr::from_ptr(arc_exc_reason()).to_string_lossy(),
                            );
                        }
                        if !token.is_null() {
                            ACTIVITY_TOKEN.store(objc_retain(token), Ordering::Relaxed);
                        }
                    }
                }
            }
        }
    }

    pub fn stop_frame_pacer() {
        unsafe {
            let timer = TIMER.swap(ptr::null_mut(), Ordering::Relaxed);
            if !timer.is_null() {
                CFRunLoopTimerInvalidate(timer);
                CFRelease(timer);
            }
            let token = ACTIVITY_TOKEN.swap(ptr::null_mut(), Ordering::Relaxed);
            if !token.is_null() {
                let proc_cls = objc_getClass(c"NSProcessInfo".as_ptr());
                if !proc_cls.is_null() {
                    let msg_cls0: extern "C" fn(*const c_void, *const c_void) -> *mut c_void =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    let msg_end: extern "C" fn(*mut c_void, *const c_void, *mut c_void) =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    let pinfo = msg_cls0(proc_cls, sel_registerName(c"processInfo".as_ptr()));
                    if !pinfo.is_null() {
                        msg_end(pinfo, sel_registerName(c"endActivity:".as_ptr()), token);
                    }
                }
                objc_release(token);
            }
        }
    }

    pub fn wake_main_loop() {
        unsafe {
            CFRunLoopWakeUp(CFRunLoopGetMain());
        }
    }
}
/// Darken alternating scanlines in-place on an RGBA8888 framebuffer without GPU line tessellation.
fn apply_crt_scanlines(pixels: &mut [u8], width: usize, height: usize) {
    let row_bytes = width * 4;
    for y in (1..height).step_by(2) {
        let start = y * row_bytes;
        if start + row_bytes > pixels.len() {
            break;
        }
        for px in pixels[start..start + row_bytes].chunks_exact_mut(4) {
            px[0] = px[0].saturating_sub(px[0] >> 2);
            px[1] = px[1].saturating_sub(px[1] >> 2);
            px[2] = px[2].saturating_sub(px[2] >> 2);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrontendTab {
    Library,
    HighScores,
    Controllers,
    Settings,
}

impl FrontendTab {
    const ALL: [FrontendTab; 4] = [
        FrontendTab::Library,
        FrontendTab::HighScores,
        FrontendTab::Controllers,
        FrontendTab::Settings,
    ];
    fn title(self) -> &'static str {
        match self {
            Self::Library => "Arcade Cabinets (21)",
            Self::HighScores => "High Scores",
            Self::Controllers => "Controller Profiles",
            Self::Settings => "Display & Audio",
        }
    }
}

struct HighScorePrompt {
    game_id: GameId,
    score: u64,
    stage: u32,
    letters: [usize; 3],
    cursor: usize,
    submitted: bool,
}

impl HighScorePrompt {
    const ALPHABET: &'static [char] = &[
        'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R',
        'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
    ];

    fn new(game_id: GameId, score: u64, stage: u32) -> Self {
        Self {
            game_id,
            score,
            stage,
            letters: [0, 0, 0],
            cursor: 0,
            submitted: false,
        }
    }

    fn initials(&self) -> String {
        self.letters.iter().map(|&i| Self::ALPHABET[i]).collect()
    }
}

struct ArcadeApp {
    tab: FrontendTab,
    selected_idx: usize,
    carousel_pos: f32,
    active_game: Option<Box<dyn ArcadeGame>>,
    paused: bool,
    pause_cursor: usize,
    canvas: Canvas,
    game_texture: Option<egui::TextureHandle>,
    thumbnails: HashMap<GameId, egui::TextureHandle>,
    backdrops: HashMap<GameId, egui::TextureHandle>,
    preview_id: Option<GameId>,
    preview_game: Option<Box<dyn ArcadeGame>>,
    preview_canvas: Canvas,
    preview_tex: Option<egui::TextureHandle>,
    preview_last: Instant,
    preview_accum: f32,
    preview_audio_dummy: Vec<AudioEvent>,
    preview_pcm_dummy: Vec<f32>,
    preview_rumble_dummy: Vec<RumbleRequest>,
    audio: AudioEngine,
    input: InputManager,
    highscores: HighScoreStore,
    hs_game_tab: usize,
    hs_prompt: Option<HighScorePrompt>,
    crt_scanlines: bool,
    last_scanlines: bool,
    integer_scale: bool,
    last_frame: Instant,
    sim_accum: f32,
    p1_edges: EdgeLatch,
    p2_edges: EdgeLatch,
    fps_accum: f32,
    fps_frames: u32,
    fps_display: f32,
    was_game_over: bool,
    pending_pointer: Option<(f32, f32, bool, bool)>,
    pointer_active_until: Option<Instant>,
    launch_ignore_clicks: u8,
    app_start: Instant,
    last_update_ms: Arc<AtomicU64>,
    watchdog_stop: Arc<AtomicBool>,
    watchdog_started: bool,
}

impl Drop for ArcadeApp {
    fn drop(&mut self) {
        self.watchdog_stop.store(true, Ordering::Relaxed);
        #[cfg(target_os = "macos")]
        macos_loop::stop_frame_pacer();
    }
}

#[derive(Default, Clone, Copy)]
struct EdgeLatch {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    action1: bool,
    action2: bool,
    action3: bool,
    action4: bool,
    start: bool,
}

impl EdgeLatch {
    fn capture(&mut self, s: &InputState) {
        self.up |= s.up_just;
        self.down |= s.down_just;
        self.left |= s.left_just;
        self.right |= s.right_just;
        self.action1 |= s.action1_just;
        self.action2 |= s.action2_just;
        self.action3 |= s.action3_just;
        self.action4 |= s.action4_just;
        self.start |= s.start_just;
    }

    fn apply_and_clear(&mut self, base: &InputState, consume_edges: bool) -> InputState {
        let mut out = base.clone();
        if consume_edges {
            out.up_just = self.up;
            out.down_just = self.down;
            out.left_just = self.left;
            out.right_just = self.right;
            out.action1_just = self.action1;
            out.action2_just = self.action2;
            out.action3_just = self.action3;
            out.action4_just = self.action4;
            out.start_just = self.start;
            *self = Self::default();
        } else {
            out.up_just = false;
            out.down_just = false;
            out.left_just = false;
            out.right_just = false;
            out.action1_just = false;
            out.action2_just = false;
            out.action3_just = false;
            out.action4_just = false;
            out.start_just = false;
        }
        out
    }
}

impl ArcadeApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        audio: AudioEngine,
        input: InputManager,
        highscores: HighScoreStore,
    ) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::from_rgb(9, 11, 18);
        visuals.panel_fill = egui::Color32::from_rgb(12, 15, 24);
        visuals.extreme_bg_color = egui::Color32::from_rgb(6, 8, 14);
        visuals.faint_bg_color = egui::Color32::from_rgb(16, 20, 34);
        visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(16, 20, 34);
        visuals.widgets.noninteractive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(215, 224, 242));
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(24, 30, 48);
        visuals.widgets.inactive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(225, 232, 248));
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(38, 48, 76);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(48, 66, 108);
        cc.egui_ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
        let mut style = (*cc.egui_ctx.style_of(egui::Theme::Dark)).clone();
        style.visuals = visuals;
        cc.egui_ctx.set_style_of(egui::Theme::Dark, style);

        // Pre-render library cover thumbnails and soft-focus ambient backdrops.
        let mut thumbnails = HashMap::new();
        let mut backdrops = HashMap::new();
        for &id in &GameId::ALL {
            let meta = id.meta();
            let mut game = create_game(id);
            let mut c = Canvas::new(meta.width, meta.height);
            let mut audio_dummy = Vec::new();
            let mut pcm_dummy = Vec::new();
            let mut rumble_dummy = Vec::new();
            let inp_none = InputState::default();
            for _ in 0..45 {
                audio_dummy.clear();
                pcm_dummy.clear();
                rumble_dummy.clear();
                let mut gctx = GameContext {
                    dt: 1.0 / 60.0,
                    input: &inp_none,
                    p2_input: &inp_none,
                    profile: ControllerProfileKind::Ps5DualSense,
                    high_score: 0,
                    sample_rate: STREAM_SAMPLE_RATE,
                    audio_events: &mut audio_dummy,
                    pcm_out: &mut pcm_dummy,
                    rumble_events: &mut rumble_dummy,
                };
                game.update(&mut gctx);
            }
            game.render(&mut c, ControllerProfileKind::Ps5DualSense);
            let img = egui::ColorImage::from_rgba_premultiplied([c.width, c.height], &c.pixels);
            let opts = if meta.is_vector {
                egui::TextureOptions::LINEAR
            } else {
                egui::TextureOptions::NEAREST
            };
            let tex = cc.egui_ctx.load_texture(format!("thumb_{}", id.slug()), img, opts);
            thumbnails.insert(id, tex);

            // Build soft blurred ambient backdrop (160x96) for Clean Cover theme
            let bw = 160usize;
            let bh = 96usize;
            let mut bg_buf = vec![0u8; bw * bh * 4];
            for y in 0..bh {
                let sy = (y * c.height) / bh;
                for x in 0..bw {
                    let sx = (x * c.width) / bw;
                    let si = (sy * c.width + sx) * 4;
                    let di = (y * bw + x) * 4;
                    bg_buf[di] = c.pixels[si];
                    bg_buf[di + 1] = c.pixels[si + 1];
                    bg_buf[di + 2] = c.pixels[si + 2];
                    bg_buf[di + 3] = 255;
                }
            }
            // Two-pass 3x3 box blur + subtle accent tint for silky atmospheric backdrop
            let mut tmp = vec![0u8; bw * bh * 4];
            for _ in 0..3 {
                for y in 0..bh {
                    for x in 0..bw {
                        let (mut r, mut g, mut b, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                        for dy in -1i32..=1 {
                            let ny = (y as i32 + dy).clamp(0, bh as i32 - 1) as usize;
                            for dx in -1i32..=1 {
                                let nx = (x as i32 + dx).clamp(0, bw as i32 - 1) as usize;
                                let si = (ny * bw + nx) * 4;
                                r += bg_buf[si] as u32;
                                g += bg_buf[si + 1] as u32;
                                b += bg_buf[si + 2] as u32;
                                cnt += 1;
                            }
                        }
                        let di = (y * bw + x) * 4;
                        tmp[di] = (r / cnt) as u8;
                        tmp[di + 1] = (g / cnt) as u8;
                        tmp[di + 2] = (b / cnt) as u8;
                        tmp[di + 3] = 255;
                    }
                }
                bg_buf.copy_from_slice(&tmp);
            }
            // Blend subtle ambient tint so even dark-background vector games have rich atmosphere
            for px in bg_buf.chunks_exact_mut(4) {
                let r = ((px[0] as u16 * 3 + meta.accent.r as u16 / 3) / 4).min(255) as u8;
                let g = ((px[1] as u16 * 3 + meta.accent.g as u16 / 3) / 4).min(255) as u8;
                let b = ((px[2] as u16 * 3 + meta.accent.b as u16 / 3) / 4).min(255) as u8;
                px[0] = r;
                px[1] = g;
                px[2] = b;
            }
            let bg_img = egui::ColorImage::from_rgba_premultiplied([bw, bh], &bg_buf);
            let bg_tex = cc.egui_ctx.load_texture(
                format!("backdrop_{}", id.slug()),
                bg_img,
                egui::TextureOptions::LINEAR,
            );
            backdrops.insert(id, bg_tex);
        }

        let app_start = Instant::now();
        Self {
            tab: FrontendTab::Library,
            selected_idx: 0,
            carousel_pos: 0.0,
            active_game: None,
            paused: false,
            pause_cursor: 0,
            canvas: Canvas::new(320, 240),
            game_texture: None,
            thumbnails,
            backdrops,
            preview_id: None,
            preview_game: None,
            preview_canvas: Canvas::new(320, 224),
            preview_tex: None,
            preview_last: Instant::now(),
            preview_accum: 0.0,
            preview_audio_dummy: Vec::new(),
            preview_pcm_dummy: Vec::new(),
            preview_rumble_dummy: Vec::new(),
            audio,
            input,
            highscores,
            hs_game_tab: 0,
            hs_prompt: None,
            crt_scanlines: false,
            last_scanlines: false,
            integer_scale: false,
            last_frame: Instant::now(),
            sim_accum: 0.0,
            p1_edges: EdgeLatch::default(),
            p2_edges: EdgeLatch::default(),
            fps_accum: 0.0,
            fps_frames: 0,
            fps_display: 60.0,
            was_game_over: false,
            pending_pointer: None,
            pointer_active_until: None,
            launch_ignore_clicks: 0,
            app_start,
            last_update_ms: Arc::new(AtomicU64::new(0)),
            watchdog_stop: Arc::new(AtomicBool::new(false)),
            watchdog_started: false,
        }
    }

    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.audio.clear_pcm();
            self.sim_accum = 0.0;
        } else {
            self.last_frame = Instant::now();
            self.p1_edges = EdgeLatch::default();
            self.p2_edges = EdgeLatch::default();
        }
    }

    fn launch_game(&mut self, id: GameId) {
        let meta = id.meta();
        self.canvas.resize(meta.width, meta.height);
        self.game_texture = None;
        let mut game = create_game(id);
        let mut audio_dummy = Vec::new();
        let mut pcm_dummy = Vec::new();
        let mut rumble_dummy = Vec::new();
        let inp_none = InputState::default();
        let mut gctx = GameContext {
            dt: 1.0 / 60.0,
            input: &inp_none,
            p2_input: &inp_none,
            profile: self.input.active_profile(),
            high_score: self.highscores.top_score(id.slug()),
            sample_rate: STREAM_SAMPLE_RATE,
            audio_events: &mut audio_dummy,
            pcm_out: &mut pcm_dummy,
            rumble_events: &mut rumble_dummy,
        };
        game.update(&mut gctx);
        self.active_game = Some(game);
        self.preview_game = None;
        self.preview_id = None;
        self.preview_tex = None;
        self.paused = false;
        self.pause_cursor = 0;
        self.last_frame = Instant::now();
        self.sim_accum = 0.0;
        self.p1_edges = EdgeLatch::default();
        self.p2_edges = EdgeLatch::default();
        self.fps_accum = 0.0;
        self.fps_frames = 0;
        self.was_game_over = false;
        self.hs_prompt = None;
        self.pending_pointer = None;
        self.pointer_active_until = None;
        self.launch_ignore_clicks = 10;
        self.audio.clear_pcm();
        self.audio.push(&[AudioEvent::StopAll]);
        self.input.update_dualsense_led(meta.accent);
    }

    fn exit_to_library(&mut self) {
        self.active_game = None;
        self.preview_last = Instant::now();
        self.preview_accum = 0.0;
        self.paused = false;
        self.hs_prompt = None;
        self.sim_accum = 0.0;
        self.audio.clear_pcm();
        self.audio.push(&[AudioEvent::StopAll]);
        self.input.update_dualsense_led(Color::rgb(65, 165, 255));
    }

    fn read_keyboard(&mut self, ctx: &egui::Context) -> KeyboardSnapshot {
        ctx.input(|i| {
            let down = |k: egui::Key| i.key_down(k);
            let up = down(egui::Key::ArrowUp) || down(egui::Key::W);
            let dn = down(egui::Key::ArrowDown) || down(egui::Key::S);
            let lf = down(egui::Key::ArrowLeft) || down(egui::Key::A);
            let rt = down(egui::Key::ArrowRight) || down(egui::Key::D);
            if up || dn || lf || rt {
                self.pointer_active_until = None;
            }
            let ptr_alive = self
                .pointer_active_until
                .map_or(false, |until| Instant::now() < until);
            let ptr = self.pending_pointer.unwrap_or((0.0, 0.0, false, false));
            let allow_click = self.launch_ignore_clicks == 0;
            KeyboardSnapshot {
                up,
                down: dn,
                left: lf,
                right: rt,
                action1: down(egui::Key::Space) || down(egui::Key::Z),
                action2: down(egui::Key::X) || i.modifiers.shift,
                action3: down(egui::Key::C),
                action4: down(egui::Key::V) || down(egui::Key::U) || down(egui::Key::Semicolon),
                start: down(egui::Key::Enter) || down(egui::Key::Num1),
                menu: down(egui::Key::Escape),
                alt_left: down(egui::Key::Q),
                alt_right: down(egui::Key::E),
                p2_up: down(egui::Key::I),
                p2_down: down(egui::Key::K),
                p2_left: down(egui::Key::J),
                p2_right: down(egui::Key::L),
                p2_action1: down(egui::Key::Comma),
                p2_action2: down(egui::Key::Period),
                p2_start: down(egui::Key::Slash),
                pointer_active: ptr_alive && self.pending_pointer.is_some(),
                pointer_x: ptr.0,
                pointer_y: ptr.1,
                pointer_click: allow_click && ptr.2,
                pointer_right_click: allow_click && ptr.3,
            }
        })
    }

    fn handle_frontend_gamepad_nav(&mut self, ctx: &egui::Context) {
        // Action 3 (□ / X / C) cycles frontend tabs
        if self.input.p1.action3_just {
            let cur = FrontendTab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0);
            self.tab = FrontendTab::ALL[(cur + 1) % FrontendTab::ALL.len()];
        }
        match self.tab {
            FrontendTab::Library => {
                let n = GameId::ALL.len();
                if self.input.p1.right_just || self.input.p1.down_just {
                    self.selected_idx = (self.selected_idx + 1) % n;
                } else if self.input.p1.left_just || self.input.p1.up_just {
                    self.selected_idx = (self.selected_idx + n - 1) % n;
                }
                // Support mouse wheel scrolling sideways through the cover carousel
                let scroll_delta = ctx.input(|i| i.smooth_scroll_delta);
                let scroll_axis = if scroll_delta.x.abs() > scroll_delta.y.abs() {
                    scroll_delta.x
                } else {
                    scroll_delta.y
                };
                if scroll_axis > 18.0 {
                    self.selected_idx = (self.selected_idx + n - 1) % n;
                } else if scroll_axis < -18.0 {
                    self.selected_idx = (self.selected_idx + 1) % n;
                }
                if self.input.p1.start_just || self.input.p1.action1_just {
                    let id = GameId::ALL[self.selected_idx];
                    self.launch_game(id);
                }
            }
            FrontendTab::HighScores => {
                if self.input.p1.left_just {
                    self.hs_game_tab = (self.hs_game_tab + GameId::ALL.len() - 1) % GameId::ALL.len();
                } else if self.input.p1.right_just {
                    self.hs_game_tab = (self.hs_game_tab + 1) % GameId::ALL.len();
                }
                if self.input.p1.action2_just {
                    self.tab = FrontendTab::Library;
                }
            }
            FrontendTab::Controllers | FrontendTab::Settings => {
                if self.input.p1.action2_just {
                    self.tab = FrontendTab::Library;
                }
            }
        }
        let _ = ctx;
    }

    fn current_timestamp() -> String {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let days = secs / 86400;
        format!("DAY-{}", days)
    }

    fn draw_top_bar(&mut self, root_ui: &mut egui::Ui) {
        egui::Panel::top("top_bar")
            .exact_size(50.0)
            .show(root_ui, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.heading(
                        egui::RichText::new("RUST ARCADE 21")
                            .strong()
                            .size(20.0)
                            .color(egui::Color32::from_rgb(90, 230, 255)),
                    );
                    ui.label(
                        egui::RichText::new("  FREE PLAY  ")
                            .strong()
                            .background_color(egui::Color32::from_rgb(20, 95, 45))
                            .color(egui::Color32::from_rgb(130, 255, 160)),
                    );
                    ui.label(
                        egui::RichText::new(format!("  GPU: {}  ", gpu_offload_summary()))
                            .small()
                            .strong()
                            .background_color(egui::Color32::from_rgb(24, 58, 108))
                            .color(egui::Color32::from_rgb(145, 225, 255)),
                    );
                    ui.separator();

                    if self.active_game.is_none() {
                        for &t in &FrontendTab::ALL {
                            let selected = self.tab == t;
                            if ui.selectable_label(selected, t.title()).clicked() {
                                self.tab = t;
                            }
                        }
                    } else if let Some(id) = self.active_game.as_ref().map(|g| g.id()) {
                        let meta = id.meta();
                        ui.label(
                            egui::RichText::new(format!("{} ({})", meta.title, meta.year))
                                .strong()
                                .color(egui::Color32::from_rgb(meta.accent.r, meta.accent.g, meta.accent.b)),
                        );
                        ui.label(
                            egui::RichText::new(format!("  {:.0} FPS", self.fps_display))
                                .small()
                                .color(egui::Color32::from_rgb(130, 235, 175)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Exit to Library (Esc)").clicked() {
                                self.exit_to_library();
                            }
                            if ui.button(if self.paused { "Resume" } else { "Pause" }).clicked() {
                                self.set_paused(!self.paused);
                            }
                            if ui.button("Restart Free Play").clicked() {
                                self.launch_game(id);
                            }
                        });
                        return;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let prof = self.input.active_profile();
                        let pad_txt = if let Some(c) = self.input.connected.first() {
                            format!("🎮 {} [{}]", prof.display_name(), c.name)
                        } else {
                            format!("⌨ Keyboard + [{}]", prof.display_name())
                        };
                        ui.label(
                            egui::RichText::new(pad_txt)
                                .small()
                                .color(egui::Color32::from_rgb(200, 215, 255)),
                        );
                        let muted = self.audio.is_muted();
                        if ui.button(if muted { "🔇 Muted" } else { "🔊 Sound" }).clicked() {
                            self.audio.set_muted(!muted);
                        }
                    });
                });
            });
    }

    fn step_focused_attract_preview(&mut self, ctx: &egui::Context, selected_id: GameId) {
        let meta = selected_id.meta();
        let profile = self.input.active_profile();
        let hi = self.highscores.top_score(selected_id.slug());
        let idle = InputState::default();
        let opts = if meta.is_vector {
            egui::TextureOptions::LINEAR
        } else {
            egui::TextureOptions::NEAREST
        };

        if self.preview_id != Some(selected_id) || self.preview_game.is_none() {
            let mut game = create_game(selected_id);
            self.preview_canvas.resize(meta.width, meta.height);
            // Warm up 15 frames so boot/fade-in settles immediately onto live attract art
            for _ in 0..15 {
                self.preview_audio_dummy.clear();
                self.preview_pcm_dummy.clear();
                self.preview_rumble_dummy.clear();
                let mut gctx = GameContext {
                    dt: 1.0 / 60.0,
                    input: &idle,
                    p2_input: &idle,
                    profile,
                    high_score: hi,
                    sample_rate: STREAM_SAMPLE_RATE,
                    audio_events: &mut self.preview_audio_dummy,
                    pcm_out: &mut self.preview_pcm_dummy,
                    rumble_events: &mut self.preview_rumble_dummy,
                };
                game.update(&mut gctx);
            }
            game.render(&mut self.preview_canvas, profile);
            let img = egui::ColorImage::from_rgba_premultiplied(
                [self.preview_canvas.width, self.preview_canvas.height],
                &self.preview_canvas.pixels,
            );
            self.preview_tex = Some(ctx.load_texture(
                format!("live_preview_{}", selected_id.slug()),
                img,
                opts,
            ));
            self.preview_game = Some(game);
            self.preview_id = Some(selected_id);
            self.preview_last = Instant::now();
            self.preview_accum = 0.0;
            return;
        }

        const PREVIEW_DT: f32 = 1.0 / 60.0;
        let now = Instant::now();
        let dt = (now - self.preview_last).as_secs_f32().clamp(0.0, 0.08);
        self.preview_last = now;
        self.preview_accum = (self.preview_accum + dt).min(PREVIEW_DT * 3.0);

        let mut stepped = false;
        let mut steps = 0usize;
        if let Some(game) = &mut self.preview_game {
            while self.preview_accum >= PREVIEW_DT && steps < 2 {
                self.preview_accum -= PREVIEW_DT;
                self.preview_audio_dummy.clear();
                self.preview_pcm_dummy.clear();
                self.preview_rumble_dummy.clear();
                let mut gctx = GameContext {
                    dt: PREVIEW_DT,
                    input: &idle,
                    p2_input: &idle,
                    profile,
                    high_score: hi,
                    sample_rate: STREAM_SAMPLE_RATE,
                    audio_events: &mut self.preview_audio_dummy,
                    pcm_out: &mut self.preview_pcm_dummy,
                    rumble_events: &mut self.preview_rumble_dummy,
                };
                game.update(&mut gctx);
                steps += 1;
                stepped = true;
            }
            if stepped {
                game.render(&mut self.preview_canvas, profile);
                let img = egui::ColorImage::from_rgba_premultiplied(
                    [self.preview_canvas.width, self.preview_canvas.height],
                    &self.preview_canvas.pixels,
                );
                if let Some(tex) = &mut self.preview_tex {
                    tex.set(img, opts);
                } else {
                    self.preview_tex = Some(ctx.load_texture(
                        format!("live_preview_{}", selected_id.slug()),
                        img,
                        opts,
                    ));
                }
            }
        }
    }

    fn draw_library(&mut self, root_ui: &mut egui::Ui) {
        let ctx = &root_ui.ctx().clone();
        let count = GameId::ALL.len();
        let count_f = count as f32;
        let selected_id = GameId::ALL[self.selected_idx];
        let meta = selected_id.meta();
        let prof = self.input.active_profile();
        let lbl = prof.button_labels();
        let top_score = self.highscores.top_score(selected_id.slug());

        // Step live attract mode animation for the currently focused game!
        self.step_focused_attract_preview(ctx, selected_id);
        ctx.request_repaint();

        // Smooth shortest-path circular interpolation for sideways scrolling
        let target = self.selected_idx as f32;
        let mut diff = target - self.carousel_pos;
        if diff > count_f * 0.5 {
            diff -= count_f;
        } else if diff < -count_f * 0.5 {
            diff += count_f;
        }
        if diff.abs() < 0.002 {
            self.carousel_pos = target;
        } else {
            self.carousel_pos = (self.carousel_pos + diff * 0.22).rem_euclid(count_f);
            ctx.request_repaint();
        }

        let mut clicked_idx: Option<usize> = None;
        let mut launch_id: Option<GameId> = None;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(8, 10, 16)))
            .show(root_ui, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter_at(rect);

                // 1. Full-bleed blurred ambient backdrop of the selected game
                if let Some(bg_tex) = self.backdrops.get(&selected_id) {
                    let bg_aspect = 160.0_f32 / 96.0_f32;
                    let view_aspect = rect.width() / rect.height().max(1.0);
                    let uv = if view_aspect > bg_aspect {
                        let h = bg_aspect / view_aspect;
                        let y0 = (1.0 - h) * 0.5;
                        egui::Rect::from_min_max(egui::pos2(0.0, y0), egui::pos2(1.0, y0 + h))
                    } else {
                        let w = view_aspect / bg_aspect;
                        let x0 = (1.0 - w) * 0.5;
                        egui::Rect::from_min_max(egui::pos2(x0, 0.0), egui::pos2(x0 + w, 1.0))
                    };
                    painter.image(
                        bg_tex.id(),
                        rect,
                        uv,
                        egui::Color32::from_rgba_unmultiplied(185, 192, 210, 255),
                    );
                }

                // Rich dark vignette & top/bottom gradient scrims for crisp readability
                painter.rect_filled(
                    rect,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(8, 11, 18, 145),
                );
                let top_scrim = egui::Rect::from_min_max(
                    rect.min,
                    egui::pos2(rect.max.x, rect.min.y + rect.height() * 0.26),
                );
                painter.rect_filled(
                    top_scrim,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(6, 9, 15, 110),
                );
                let bot_scrim = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x, rect.max.y - rect.height() * 0.22),
                    rect.max,
                );
                painter.rect_filled(
                    bot_scrim,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(6, 9, 15, 135),
                );

                // 2. Top-left: Large clean title + subtle metadata subtitle
                let pad_x = (rect.width() * 0.042).clamp(28.0, 64.0);
                let pad_top = (rect.height() * 0.045).clamp(22.0, 44.0);
                painter.text(
                    egui::pos2(rect.min.x + pad_x, rect.min.y + pad_top),
                    egui::Align2::LEFT_TOP,
                    meta.title,
                    egui::FontId::proportional(38.0),
                    egui::Color32::from_rgb(245, 248, 255),
                );
                let subtitle = format!(
                    "{}  •  {}  •  High Score: {}",
                    meta.genre, meta.year, top_score
                );
                painter.text(
                    egui::pos2(rect.min.x + pad_x, rect.min.y + pad_top + 48.0),
                    egui::Align2::LEFT_TOP,
                    subtitle,
                    egui::FontId::proportional(14.0),
                    egui::Color32::from_rgb(192, 202, 220),
                );

                // 3. Top-right: Clean collection summary
                let right_summary = format!(
                    "All games  •  {} / {}  •  Free Play",
                    self.selected_idx + 1,
                    count
                );
                painter.text(
                    egui::pos2(rect.max.x - pad_x, rect.min.y + pad_top + 10.0),
                    egui::Align2::RIGHT_TOP,
                    right_summary,
                    egui::FontId::proportional(13.5),
                    egui::Color32::from_rgb(205, 214, 230),
                );

                // 4. Center: Sideways-scrolling Clean Cover portrait carousel (5 visible covers)
                let center_x = rect.center().x;
                let center_y = rect.min.y + rect.height() * 0.50;
                let base_h = (rect.height() * 0.45).clamp(205.0, 345.0);
                let base_w = base_h * 0.68;
                let spacing = (rect.width() * 0.188).clamp(base_w * 1.12, base_w * 1.38);

                // Collect visible cards sorted back-to-front so the center cover renders on top
                let mut draw_order: Vec<(usize, f32)> = (0..count)
                    .map(|idx| {
                        let mut delta = idx as f32 - self.carousel_pos;
                        if delta > count_f * 0.5 {
                            delta -= count_f;
                        } else if delta < -count_f * 0.5 {
                            delta += count_f;
                        }
                        (idx, delta)
                    })
                    .filter(|&(_, delta)| delta.abs() <= 3.1)
                    .collect();
                draw_order.sort_by(|a, b| {
                    b.1.abs()
                        .partial_cmp(&a.1.abs())
                        .unwrap_or(std::cmp::Ordering::Equal)
                });

                for (idx, delta) in draw_order {
                    let id = GameId::ALL[idx];
                    let m = id.meta();
                    let dist = delta.abs();
                    // Smooth focus curve: center card pops up to 1.18x scale
                    let focus = (1.0 - dist).clamp(0.0, 1.0);
                    let smooth_focus = focus * focus * (3.0 - 2.0 * focus);
                    let scale = 1.0 + 0.18 * smooth_focus;
                    let w = base_w * scale;
                    let h = base_h * scale;
                    let x = center_x + delta * spacing;
                    let y = center_y - 4.0 * smooth_focus;
                    let card_rect = egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(w, h));
                    let alpha = (1.0 - ((dist - 2.1).max(0.0) / 1.0)).clamp(0.0, 1.0);
                    let a_u8 = (alpha * 255.0) as u8;
                    let rounding = 10.0;

                    // Soft layered drop shadow behind each cover card
                    let shadow_expand = 6.0 + 10.0 * smooth_focus;
                    let shadow_rect = card_rect
                        .translate(egui::vec2(0.0, 8.0 + 6.0 * smooth_focus))
                        .expand(shadow_expand * 0.5);
                    painter.rect_filled(
                        shadow_rect,
                        rounding + 4.0,
                        egui::Color32::from_rgba_unmultiplied(
                            0,
                            0,
                            0,
                            ((85.0 + 80.0 * smooth_focus) * alpha) as u8,
                        ),
                    );

                    // Card cover base with subtle game-accented dark background
                    let card_bg = egui::Color32::from_rgba_unmultiplied(
                        (14 + m.accent.r / 12).min(48),
                        (16 + m.accent.g / 12).min(48),
                        (24 + m.accent.b / 12).min(56),
                        a_u8,
                    );
                    painter.rect_filled(card_rect, rounding, card_bg);

                    // Cover artwork: live animated attract mode for focused game, static cover for flanking cards
                    let tex_opt = if idx == self.selected_idx {
                        self.preview_tex.as_ref().or_else(|| self.thumbnails.get(&id))
                    } else {
                        self.thumbnails.get(&id)
                    };
                    if let Some(tex) = tex_opt {
                        let art_rect = card_rect.shrink(2.0);
                        let src_aspect = m.width as f32 / m.height as f32;
                        let dst_aspect = art_rect.width() / art_rect.height().max(1.0);
                        // Gentle cover-crop so both portrait and landscape games look crisp
                        let uv = if src_aspect > dst_aspect {
                            let vis_w = (dst_aspect / src_aspect).clamp(0.48, 1.0);
                            let x0 = (1.0 - vis_w) * 0.5;
                            egui::Rect::from_min_max(egui::pos2(x0, 0.0), egui::pos2(x0 + vis_w, 1.0))
                        } else {
                            let vis_h = (src_aspect / dst_aspect).clamp(0.55, 1.0);
                            let y0 = (1.0 - vis_h) * 0.5;
                            egui::Rect::from_min_max(egui::pos2(0.0, y0), egui::pos2(1.0, y0 + vis_h))
                        };
                        let tint_v = (210.0 + 45.0 * smooth_focus) as u8;
                        painter.image(
                            tex.id(),
                            art_rect,
                            uv,
                            egui::Color32::from_rgba_unmultiplied(tint_v, tint_v, tint_v, a_u8),
                        );
                    }

                    // Bottom cover title plate gradient for poster-like legibility
                    let plate_h = h * 0.28;
                    let plate_rect = egui::Rect::from_min_max(
                        egui::pos2(card_rect.min.x + 1.0, card_rect.max.y - plate_h),
                        egui::pos2(card_rect.max.x - 1.0, card_rect.max.y - 1.0),
                    );
                    painter.rect_filled(
                        plate_rect,
                        egui::CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: rounding as u8,
                            se: rounding as u8,
                        },
                        egui::Color32::from_rgba_unmultiplied(8, 10, 16, (215.0 * alpha) as u8),
                    );

                    // Subtle accent stripe above title plate
                    let stripe_rect = egui::Rect::from_min_max(
                        egui::pos2(card_rect.min.x + 14.0, plate_rect.min.y + 4.0),
                        egui::pos2(card_rect.max.x - 14.0, plate_rect.min.y + 6.0),
                    );
                    painter.rect_filled(
                        stripe_rect,
                        1.0,
                        egui::Color32::from_rgba_unmultiplied(
                            m.accent.r,
                            m.accent.g,
                            m.accent.b,
                            ((140.0 + 115.0 * smooth_focus) * alpha) as u8,
                        ),
                    );

                    // Cover title & year
                    painter.text(
                        egui::pos2(card_rect.center().x, plate_rect.min.y + plate_h * 0.42),
                        egui::Align2::CENTER_CENTER,
                        m.title,
                        egui::FontId::proportional(14.5 + 3.0 * smooth_focus),
                        egui::Color32::from_rgba_unmultiplied(245, 248, 255, a_u8),
                    );
                    painter.text(
                        egui::pos2(card_rect.center().x, plate_rect.max.y - 14.0),
                        egui::Align2::CENTER_CENTER,
                        format!("{}", m.year),
                        egui::FontId::proportional(11.0 + 1.0 * smooth_focus),
                        egui::Color32::from_rgba_unmultiplied(178, 190, 212, a_u8),
                    );

                    // Subtle crisp border highlight (brighter on center selected card)
                    let border_col = if smooth_focus > 0.5 {
                        egui::Color32::from_rgba_unmultiplied(
                            235,
                            242,
                            255,
                            ((160.0 * smooth_focus) * alpha) as u8,
                        )
                    } else {
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, (38.0 * alpha) as u8)
                    };
                    painter.rect_stroke(
                        card_rect,
                        rounding,
                        egui::Stroke::new(1.0 + 1.2 * smooth_focus, border_col),
                        egui::StrokeKind::Inside,
                    );

                    // Interactive hit-testing for click / double-click
                    let resp = ui.interact(
                        card_rect,
                        ui.scope_id().with(("cover_card", idx)),
                        egui::Sense::click(),
                    );
                    if resp.double_clicked() || (resp.clicked() && idx == self.selected_idx) {
                        launch_id = Some(id);
                    } else if resp.clicked() {
                        clicked_idx = Some(idx);
                    }
                }

                // 5. Sleek thin horizontal progress bar below the center cover
                let bar_w = (rect.width() * 0.19).clamp(160.0, 280.0);
                let bar_h = 4.0;
                let bar_y = center_y + (base_h * 1.18) * 0.5 + 34.0;
                let track_rect = egui::Rect::from_center_size(
                    egui::pos2(center_x, bar_y),
                    egui::vec2(bar_w, bar_h),
                );
                painter.rect_filled(
                    track_rect,
                    2.0,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 55),
                );
                let thumb_w = (bar_w / count_f).max(26.0);
                let frac = if count > 1 {
                    (self.carousel_pos.rem_euclid(count_f)) / (count_f - 1.0)
                } else {
                    0.0
                }
                .clamp(0.0, 1.0);
                let thumb_x = track_rect.min.x + frac * (bar_w - thumb_w);
                let thumb_rect = egui::Rect::from_min_size(
                    egui::pos2(thumb_x, track_rect.min.y),
                    egui::vec2(thumb_w, bar_h),
                );
                painter.rect_filled(
                    thumb_rect,
                    2.0,
                    egui::Color32::from_rgba_unmultiplied(238, 244, 255, 230),
                );

                // 6. Bottom-center translucent control hint pill (Pegasus Clean Cover style)
                let pill_text = format!(
                    "● {}/Enter  Launch     ● ← / →  Navigate     ● {}  Tabs     ● Click Center  Play",
                    lbl.start, lbl.action3
                );
                let pill_font = egui::FontId::proportional(13.0);
                let pill_galley = painter.layout_no_wrap(
                    pill_text,
                    pill_font,
                    egui::Color32::from_rgb(228, 234, 245),
                );
                let pill_size = pill_galley.size() + egui::vec2(36.0, 16.0);
                let pill_rect = egui::Rect::from_center_size(
                    egui::pos2(center_x, rect.max.y - 34.0),
                    pill_size,
                );
                painter.rect_filled(
                    pill_rect,
                    8.0,
                    egui::Color32::from_rgba_unmultiplied(8, 10, 16, 195),
                );
                painter.rect_stroke(
                    pill_rect,
                    8.0,
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
                    egui::StrokeKind::Inside,
                );
                painter.galley(
                    pill_rect.center() - pill_galley.size() * 0.5,
                    pill_galley,
                    egui::Color32::WHITE,
                );
            });

        if let Some(idx) = clicked_idx {
            self.selected_idx = idx;
        }
        if let Some(id) = launch_id {
            self.launch_game(id);
        }
    }

    fn draw_high_scores(&mut self, root_ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(root_ui, |ui| {
            ui.heading("Arcade Hall of Fame (Persistent High Scores)");
            ui.label(format!(
                "Saved locally at: {}",
                HighScoreStore::data_path().display()
            ));
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                for (idx, &id) in GameId::ALL.iter().enumerate() {
                    let m = id.meta();
                    if ui.selectable_label(self.hs_game_tab == idx, m.title).clicked() {
                        self.hs_game_tab = idx;
                    }
                }
            });
            ui.separator();

            let id = GameId::ALL[self.hs_game_tab];
            let m = id.meta();
            ui.horizontal(|ui| {
                ui.heading(m.title);
                if ui.button("Play This Game").clicked() {
                    self.launch_game(id);
                }
                if ui.button("Reset Table to Defaults").clicked() {
                    self.highscores.reset_player_scores(Some(id.slug()));
                }
            });
            ui.add_space(8.0);

            if let Some(entries) = self.highscores.tables.get(id.slug()) {
                egui::Grid::new("hs_table")
                    .striped(true)
                    .spacing([28.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("RANK").strong());
                        ui.label(egui::RichText::new("PLAYER").strong());
                        ui.label(egui::RichText::new("SCORE").strong());
                        ui.label(egui::RichText::new("STAGE").strong());
                        ui.label(egui::RichText::new("SOURCE").strong());
                        ui.end_row();

                        for (rank, e) in entries.iter().enumerate() {
                            let col = if e.is_player {
                                egui::Color32::from_rgb(255, 225, 85)
                            } else {
                                egui::Color32::from_rgb(195, 205, 225)
                            };
                            ui.label(egui::RichText::new(format!("#{}", rank + 1)).color(col));
                            ui.label(
                                egui::RichText::new(format!("{} {}", if e.is_player { "★" } else { " " }, e.initials))
                                    .strong()
                                    .color(col),
                            );
                            ui.label(egui::RichText::new(format!("{:>8}", e.score)).strong().color(col));
                            ui.label(egui::RichText::new(format!("Stage {}", e.stage)).color(col));
                            ui.label(egui::RichText::new(&e.timestamp).color(col));
                            ui.end_row();
                        }
                    });
            }
        });
    }

    fn draw_controllers(&mut self, root_ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(root_ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Controller Profiles & Live Diagnostics");
                ui.label(format!("Driver Backend: {}", self.input.backend_label));
                ui.add_space(6.0);

                // Profile Selector
                let mut changed = false;
                ui.horizontal(|ui| {
                    changed |= ui
                        .checkbox(&mut self.input.config.auto_detect, "Auto-Detect Connected Controller Profile")
                        .changed();
                    ui.separator();
                    ui.label("Active Profile:");
                    for &pk in &ControllerProfileKind::ALL {
                        let sel = self.input.config.selected_profile == pk;
                        if ui.selectable_label(sel, pk.display_name()).clicked() {
                            self.input.config.selected_profile = pk;
                            self.input.config.auto_detect = false;
                            changed = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(&mut self.input.config.rumble_enabled, "Rumble / Haptics").changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut self.input.config.rumble_strength, 0.0..=1.0).text("Rumble Strength"))
                        .changed();
                    changed |= ui
                        .checkbox(&mut self.input.config.dualsense_lightbar, "PS5 DualSense LED Lightbar")
                        .changed();
                    if ui.button("Test Rumble").clicked() {
                        self.input.dispatch_rumble(&[arcade_core::RumbleRequest {
                            player: 0,
                            low_freq: 0.75,
                            high_freq: 0.65,
                            duration_ms: 280,
                        }]);
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.heading("Connected Hardware");
                if self.input.connected.is_empty() {
                    ui.label("No USB/Bluetooth gamepad detected right now. Plug in or pair a PS5 DualSense, Xbox, or Generic controller (keyboard is always active!).");
                } else {
                    for gp in &self.input.connected {
                        egui::Frame::NONE
                            .fill(egui::Color32::from_rgb(20, 26, 44))
                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(80, 145, 255)))
                            .corner_radius(6.0)
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Port {} — {} (VID {:04x}:PID {:04x}) • Profile: {} • {}",
                                        gp.index + 1,
                                        gp.name,
                                        gp.vendor_id,
                                        gp.product_id,
                                        gp.detected_profile.display_name(),
                                        gp.backend
                                    ))
                                    .strong(),
                                );
                                ui.label(format!(
                                    "L-Stick: ({:+.2}, {:+.2})  R-Stick: ({:+.2}, {:+.2})  Triggers: L={:.2} R={:.2}",
                                    gp.left_stick[0], gp.left_stick[1], gp.right_stick[0], gp.right_stick[1], gp.triggers[0], gp.triggers[1]
                                ));
                                let btns: Vec<&str> = gp
                                    .pressed_buttons
                                    .iter()
                                    .map(|b| b.label_for(gp.detected_profile))
                                    .collect();
                                ui.label(format!(
                                    "Pressed: {} | D-Pad: U={} D={} L={} R={}",
                                    if btns.is_empty() { "None".to_string() } else { btns.join(", ") },
                                    gp.dpad[0] as u8,
                                    gp.dpad[1] as u8,
                                    gp.dpad[2] as u8,
                                    gp.dpad[3] as u8
                                ));
                            });
                    }
                }

                ui.add_space(12.0);
                ui.separator();
                let edit_profile = self.input.active_profile();
                ui.heading(format!("Edit Mapping for {} Profile", edit_profile.display_name()));

                let map = self.input.config.mapping_mut(edit_profile);
                changed |= ui
                    .add(egui::Slider::new(&mut map.deadzone, 0.05..=0.50).text("Analog Stick Deadzone"))
                    .changed();
                changed |= ui
                    .add(egui::Slider::new(&mut map.stick_sensitivity, 0.5..=2.0).text("Stick Sensitivity"))
                    .changed();

                let mut btn_combo = |ui: &mut egui::Ui, label: &str, val: &mut PhysicalButton| {
                    ui.horizontal(|ui| {
                        ui.label(format!("{label:<22}"));
                        egui::ComboBox::from_id_salt(format!("map_{}_{}", edit_profile.display_name(), label))
                            .selected_text(val.label_for(edit_profile))
                            .show_ui(ui, |ui| {
                                for &pb in &PhysicalButton::ALL {
                                    if ui.selectable_value(val, pb, pb.label_for(edit_profile)).changed() {
                                        changed = true;
                                    }
                                }
                            });
                    });
                };

                btn_combo(ui, "Action 1 (Fire/Jump):", &mut map.action1);
                btn_combo(ui, "Action 2 (Bomb/Special):", &mut map.action2);
                btn_combo(ui, "Action 3 (Alt/Reverse):", &mut map.action3);
                btn_combo(ui, "Action 4 (Super/Hyper):", &mut map.action4);
                btn_combo(ui, "Free-Play Start:", &mut map.start);
                btn_combo(ui, "Pause / Menu:", &mut map.menu);

                if ui.button("Reset Profile to Defaults").clicked() {
                    *map = arcade_core::ProfileMapping::default_for(edit_profile);
                    changed = true;
                }

                if changed {
                    self.input.config.save();
                }
            });
        });
    }

    fn draw_settings(&mut self, root_ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(root_ui, |ui| {
            ui.heading("Display, GPU & Audio Settings");
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(format!(
                    "Hardware GPU Offload (All 21 Cabinets): {}",
                    gpu_offload_summary()
                ))
                .strong()
                .color(egui::Color32::from_rgb(120, 230, 255)),
            );
            ui.add_space(6.0);
            ui.checkbox(&mut self.crt_scanlines, "CRT Arcade Scanlines Overlay (Default: OFF)");
            ui.checkbox(&mut self.integer_scale, "Prefer Crisp Integer Pixel Scaling");
            ui.add_space(10.0);
            ui.label(format!("Audio Engine: {}", self.audio.backend_status));
            let mut vol = self.audio.volume();
            if ui.add(egui::Slider::new(&mut vol, 0.0..=1.0).text("Master Volume")).changed() {
                self.audio.set_volume(vol);
            }
            let mut muted = self.audio.is_muted();
            if ui.checkbox(&mut muted, "Mute Audio").changed() {
                self.audio.set_muted(muted);
            }
        });
    }

    fn draw_active_game(&mut self, root_ui: &mut egui::Ui) {
        let ctx = &root_ui.ctx().clone();
        const FIXED_DT: f32 = 1.0 / 60.0;
        let now = Instant::now();
        let raw_dt = (now - self.last_frame).as_secs_f32().clamp(0.0, 0.10);
        self.last_frame = now;
        if !self.paused && raw_dt > 0.0 {
            self.fps_accum += raw_dt;
            self.fps_frames += 1;
            if self.fps_accum >= 0.4 {
                self.fps_display = self.fps_frames as f32 / self.fps_accum;
                self.fps_accum = 0.0;
                self.fps_frames = 0;
            }
        }
        if !self.paused && self.hs_prompt.is_none() {
            self.sim_accum = (self.sim_accum + raw_dt).min(FIXED_DT * 4.0);
            self.p1_edges.capture(&self.input.p1);
            self.p2_edges.capture(&self.input.p2);
        }

        // Toggle pause via Esc or controller Menu button
        if self.hs_prompt.is_none() && self.input.p1.menu_just {
            let next = !self.paused;
            self.set_paused(next);
            self.pause_cursor = 0;
        }

        if let Some(game) = &mut self.active_game {
            let game_id = game.id();
            let meta = game_id.meta();
            let profile = self.input.active_profile();

            if let Some(prompt) = &mut self.hs_prompt {
                // High Score Initial Entry Input (Controller OR Keyboard!)
                if self.input.p1.left_just {
                    prompt.cursor = (prompt.cursor + 2) % 3;
                }
                if self.input.p1.right_just {
                    prompt.cursor = (prompt.cursor + 1) % 3;
                }
                if self.input.p1.up_just {
                    let len = HighScorePrompt::ALPHABET.len();
                    prompt.letters[prompt.cursor] = (prompt.letters[prompt.cursor] + 1) % len;
                }
                if self.input.p1.down_just {
                    let len = HighScorePrompt::ALPHABET.len();
                    prompt.letters[prompt.cursor] = (prompt.letters[prompt.cursor] + len - 1) % len;
                }
                ctx.input(|i| {
                    for ev in &i.events {
                        if let egui::Event::Text(txt) = ev {
                            for ch in txt.chars() {
                                let up = ch.to_ascii_uppercase();
                                if let Some(idx) = HighScorePrompt::ALPHABET.iter().position(|&c| c == up) {
                                    prompt.letters[prompt.cursor] = idx;
                                    prompt.cursor = (prompt.cursor + 1) % 3;
                                }
                            }
                        }
                    }
                });
                if self.input.p1.start_just || self.input.p1.action1_just {
                    prompt.submitted = true;
                }
            } else if !self.paused {
                let mut audio_events = Vec::new();
                let mut pcm_out = Vec::with_capacity(4096);
                let mut rumble_events = Vec::new();
                let hi = self.highscores.top_score(game_id.slug());

                let mut steps = 0usize;
                while self.sim_accum >= FIXED_DT && steps < 4 {
                    self.sim_accum -= FIXED_DT;
                    let p1_step = self.p1_edges.apply_and_clear(&self.input.p1, steps == 0);
                    let p2_step = self.p2_edges.apply_and_clear(&self.input.p2, steps == 0);
                    let mut step_pcm = Vec::with_capacity(1024);
                    let mut gctx = GameContext {
                        dt: FIXED_DT,
                        input: &p1_step,
                        p2_input: &p2_step,
                        profile,
                        high_score: hi,
                        sample_rate: STREAM_SAMPLE_RATE,
                        audio_events: &mut audio_events,
                        pcm_out: &mut step_pcm,
                        rumble_events: &mut rumble_events,
                    };
                    let status = game.update(&mut gctx);
                    pcm_out.extend_from_slice(&step_pcm);
                    steps += 1;

                    if status.is_game_over && !self.was_game_over {
                        self.was_game_over = true;
                        if self.highscores.qualifies(game_id.slug(), status.score) {
                            self.hs_prompt = Some(HighScorePrompt::new(game_id, status.score, status.stage));
                            break;
                        }
                    } else if !status.is_game_over {
                        self.was_game_over = false;
                    }
                }
                self.audio.push(&audio_events);
                self.audio.push_pcm_f32(&pcm_out);
                self.input.dispatch_rumble(&rumble_events);
            } else {
                // Pause menu controller navigation
                if self.input.p1.up_just {
                    self.pause_cursor = (self.pause_cursor + 2) % 3;
                } else if self.input.p1.down_just {
                    self.pause_cursor = (self.pause_cursor + 1) % 3;
                } else if self.input.p1.action1_just || self.input.p1.start_just {
                    match self.pause_cursor {
                        0 => self.set_paused(false),
                        1 => {
                            let id = game_id;
                            self.launch_game(id);
                            return;
                        }
                        _ => {
                            self.exit_to_library();
                            return;
                        }
                    }
                }
            }

            // Render active game canvas into texture (skip redundant GPU upload while paused unless scanlines toggled)
            let scanline_changed = self.crt_scanlines != self.last_scanlines;
            if !self.paused || self.game_texture.is_none() || scanline_changed {
                if let Some(game) = &self.active_game {
                    game.render(&mut self.canvas, profile);
                    if self.crt_scanlines {
                        apply_crt_scanlines(
                            &mut self.canvas.pixels,
                            self.canvas.width,
                            self.canvas.height,
                        );
                    }
                    self.last_scanlines = self.crt_scanlines;
                    let img = egui::ColorImage::from_rgba_premultiplied(
                        [self.canvas.width, self.canvas.height],
                        &self.canvas.pixels,
                    );
                    let opts = if meta.is_vector {
                        egui::TextureOptions::LINEAR
                    } else {
                        egui::TextureOptions::NEAREST
                    };
                    if let Some(tex) = &mut self.game_texture {
                        tex.set(img, opts);
                    } else {
                        self.game_texture = Some(ctx.load_texture("active_game_fb", img, opts));
                    }
                }
            }

            // Bottom Controls Strip
            let lbl = profile.button_labels();
            egui::Panel::bottom("game_controls_bar")
                .exact_size(30.0)
                .show(root_ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "[{}]  Move: {}  |  {}: {}  |  {}: {}  |  {}: {}  |  Start: {}  |  Pause: {}",
                                profile.display_name(),
                                meta.controls[0],
                                lbl.action1,
                                meta.controls[1],
                                lbl.action2,
                                meta.controls[2],
                                lbl.action3,
                                meta.controls[3],
                                lbl.start,
                                lbl.menu
                            ))
                            .small()
                            .color(egui::Color32::from_rgb(200, 215, 245)),
                        );
                    });
                });

            // Center Viewport
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(5, 6, 12)))
                .show(root_ui, |ui| {
                    let avail = ui.available_size();
                    let aspect = self.canvas.width as f32 / self.canvas.height as f32;
                    let (mut dw, mut dh) = if avail.x / avail.y > aspect {
                        (avail.y * aspect, avail.y)
                    } else {
                        (avail.x, avail.x / aspect)
                    };
                    if self.integer_scale && !meta.is_vector {
                        let scale = (dw / self.canvas.width as f32).floor().max(1.0);
                        dw = self.canvas.width as f32 * scale;
                        dh = self.canvas.height as f32 * scale;
                    }
                    let center = ui.max_rect().center();
                    let target_rect = egui::Rect::from_center_size(center, egui::vec2(dw, dh));

                    // Pointer tracking (only active while moving mouse or clicking so keyboard/gamepad never freeze!)
                    self.pending_pointer = None;
                    let (moved, click, rclick, any_down) = ctx.input(|i| {
                        (
                            i.pointer.delta().length_sq() > 0.25,
                            i.pointer.primary_clicked(),
                            i.pointer.secondary_clicked(),
                            i.pointer.any_down(),
                        )
                    });
                    if let Some(pos) = ctx.pointer_latest_pos() {
                        if target_rect.contains(pos) {
                            let nx = ((pos.x - target_rect.left()) / target_rect.width()) * 2.0 - 1.0;
                            let ny = ((pos.y - target_rect.top()) / target_rect.height()) * 2.0 - 1.0;
                            self.pending_pointer = Some((nx, ny, click, rclick));
                            if moved || click || rclick || any_down {
                                self.pointer_active_until =
                                    Some(Instant::now() + Duration::from_millis(750));
                            }
                        }
                    }

                    // Bezel glow
                    ui.painter().rect_stroke(
                        target_rect.expand(3.0),
                        4.0,
                        egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(meta.accent.r, meta.accent.g, meta.accent.b)),
                        egui::StrokeKind::Outside,
                    );

                    if let Some(tex) = &self.game_texture {
                        ui.painter().image(
                            tex.id(),
                            target_rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                });

            // High Score Entry Modal
            let mut commit_hs: Option<(GameId, String, u64, u32)> = None;
            if let Some(prompt) = &mut self.hs_prompt {
                egui::Window::new("NEW HIGH SCORE!")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.heading(
                                egui::RichText::new(format!("SCORE: {}  (STAGE {})", prompt.score, prompt.stage))
                                    .color(egui::Color32::YELLOW),
                            );
                            ui.label("Enter your 3-letter arcade initials (D-Pad/Stick or Keyboard):");
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                for idx in 0..3 {
                                    let ch = HighScorePrompt::ALPHABET[prompt.letters[idx]];
                                    let sel = idx == prompt.cursor;
                                    let btn = egui::Button::new(
                                        egui::RichText::new(format!(" {ch} ")).size(26.0).strong(),
                                    )
                                    .stroke(egui::Stroke::new(
                                        2.0_f32,
                                        if sel { egui::Color32::YELLOW } else { egui::Color32::GRAY },
                                    ));
                                    if ui.add(btn).clicked() {
                                        prompt.cursor = idx;
                                    }
                                }
                            });
                            ui.add_space(8.0);
                            if ui.button("Save High Score (Enter / Start)").clicked() || prompt.submitted {
                                commit_hs = Some((
                                    prompt.game_id,
                                    prompt.initials(),
                                    prompt.score,
                                    prompt.stage,
                                ));
                            }
                        });
                    });
            }
            if let Some((gid, ini, sc, st)) = commit_hs {
                self.highscores
                    .submit(gid.slug(), &ini, sc, st, Self::current_timestamp());
                self.hs_prompt = None;
            }

            // Pause Overlay Modal
            if self.paused && self.hs_prompt.is_none() {
                egui::Window::new("CABINET PAUSED")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(280.0);
                        ui.vertical_centered_justified(|ui| {
                            if ui.selectable_label(self.pause_cursor == 0, "▶ Resume Game").clicked() {
                                self.set_paused(false);
                            }
                            if ui.selectable_label(self.pause_cursor == 1, "↻ Restart (Free Play)").clicked() {
                                self.launch_game(game_id);
                                return;
                            }
                            if ui.selectable_label(self.pause_cursor == 2, "⬅ Exit to Arcade Library").clicked() {
                                self.exit_to_library();
                                return;
                            }
                            ui.separator();
                            ui.label("Quick Profile Switch:");
                            ui.horizontal(|ui| {
                                for &pk in &ControllerProfileKind::ALL {
                                    if ui.selectable_label(self.input.active_profile() == pk, pk.display_name()).clicked() {
                                        self.input.config.selected_profile = pk;
                                        self.input.config.auto_detect = false;
                                        self.input.config.save();
                                    }
                                }
                            });
                            ui.checkbox(&mut self.crt_scanlines, "CRT Scanlines");
                        });
                    });
            }
        }
    }
}

impl eframe::App for ArcadeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        let now_ms = self.app_start.elapsed().as_millis() as u64;
        self.last_update_ms.store(now_ms, Ordering::Relaxed);
        if self.launch_ignore_clicks > 0 {
            self.launch_ignore_clicks -= 1;
        }
        if !self.watchdog_started {
            self.watchdog_started = true;
            #[cfg(target_os = "macos")]
            macos_loop::install_frame_pacer();
            let w_ctx = ctx.clone();
            let t0 = self.app_start;
            let last_ms = Arc::clone(&self.last_update_ms);
            let stop = Arc::clone(&self.watchdog_stop);
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(16));
                    let elapsed = t0.elapsed().as_millis() as u64;
                    let prev = last_ms.load(Ordering::Relaxed);
                    if elapsed.saturating_sub(prev) >= 34 {
                        #[cfg(target_os = "macos")]
                        macos_loop::wake_main_loop();
                        w_ctx.request_repaint();
                    }
                }
            });
        }

        let kb = self.read_keyboard(ctx);
        self.input.poll(&kb);

        self.draw_top_bar(ui);

        if self.active_game.is_some() {
            self.draw_active_game(ui);
        } else {
            self.handle_frontend_gamepad_nav(ctx);
            match self.tab {
                FrontendTab::Library => self.draw_library(ui),
                FrontendTab::HighScores => self.draw_high_scores(ui),
                FrontendTab::Controllers => self.draw_controllers(ui),
                FrontendTab::Settings => self.draw_settings(ui),
            }
        }

        if self.active_game.is_some() && !self.paused {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
}

fn main() -> eframe::Result<()> {
    let audio = AudioEngine::new();
    let input = InputManager::new();
    let highscores = HighScoreStore::load();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rust Arcade 21 — Classic Free-Play Collection")
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size([980.0, 660.0]),
        // Use winit's plain `run_app` loop: the `run_app_on_demand` path stalls repaints on macOS
        // until an input event (e.g. mouse move) wakes the run loop.
        run_and_return: false,
        ..Default::default()
    };
    eframe::run_native(
        "Rust Arcade 20",
        options,
        Box::new(move |cc| Ok(Box::new(ArcadeApp::new(cc, audio, input, highscores)))),
    )
}
