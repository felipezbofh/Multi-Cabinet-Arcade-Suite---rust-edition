use crate::canvas::Color;
use crate::game::RumbleRequest;
use gilrs::{Axis, Button, Gilrs};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::fs;
use std::path::PathBuf;

/// Explicit controller profiles required across the arcade cabinet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ControllerProfileKind {
    Ps5DualSense,
    Xbox,
    Generic,
}

impl ControllerProfileKind {
    pub const ALL: [ControllerProfileKind; 3] = [
        ControllerProfileKind::Ps5DualSense,
        ControllerProfileKind::Xbox,
        ControllerProfileKind::Generic,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Ps5DualSense => "PS5 DualSense",
            Self::Xbox => "Xbox Controller",
            Self::Generic => "Generic Controller",
        }
    }

    pub fn button_labels(self) -> ProfileLabels {
        match self {
            Self::Ps5DualSense => ProfileLabels {
                action1: "✕ Cross",
                action2: "○ Circle",
                action3: "□ Square",
                action4: "△ Triangle",
                start: "Options",
                menu: "Touchpad / Create",
                l1: "L1",
                r1: "R1",
                l2: "L2",
                r2: "R2",
            },
            Self::Xbox => ProfileLabels {
                action1: "A",
                action2: "B",
                action3: "X",
                action4: "Y",
                start: "Menu ☰",
                menu: "View ⧉",
                l1: "LB",
                r1: "RB",
                l2: "LT",
                r2: "RT",
            },
            Self::Generic => ProfileLabels {
                action1: "Btn 1 (South)",
                action2: "Btn 2 (East)",
                action3: "Btn 3 (West)",
                action4: "Btn 4 (North)",
                start: "Start",
                menu: "Select / Mode",
                l1: "L1",
                r1: "R1",
                l2: "L2",
                r2: "R2",
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ProfileLabels {
    pub action1: &'static str,
    pub action2: &'static str,
    pub action3: &'static str,
    pub action4: &'static str,
    pub start: &'static str,
    pub menu: &'static str,
    pub l1: &'static str,
    pub r1: &'static str,
    pub l2: &'static str,
    pub r2: &'static str,
}

/// Physical controller button slot that can be mapped to logical arcade inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PhysicalButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Start,
    Back,
    Guide,
    Touchpad,
    LeftStickClick,
    RightStickClick,
}

impl PhysicalButton {
    pub const ALL: [PhysicalButton; 14] = [
        PhysicalButton::South,
        PhysicalButton::East,
        PhysicalButton::West,
        PhysicalButton::North,
        PhysicalButton::LeftShoulder,
        PhysicalButton::RightShoulder,
        PhysicalButton::LeftTrigger,
        PhysicalButton::RightTrigger,
        PhysicalButton::Start,
        PhysicalButton::Back,
        PhysicalButton::Guide,
        PhysicalButton::Touchpad,
        PhysicalButton::LeftStickClick,
        PhysicalButton::RightStickClick,
    ];

    pub fn label_for(self, profile: ControllerProfileKind) -> &'static str {
        let l = profile.button_labels();
        match self {
            Self::South => l.action1,
            Self::East => l.action2,
            Self::West => l.action3,
            Self::North => l.action4,
            Self::LeftShoulder => l.l1,
            Self::RightShoulder => l.r1,
            Self::LeftTrigger => l.l2,
            Self::RightTrigger => l.r2,
            Self::Start => l.start,
            Self::Back => l.menu,
            Self::Guide => "Home / PS / Xbox",
            Self::Touchpad => "Touchpad Click",
            Self::LeftStickClick => "L3",
            Self::RightStickClick => "R3",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfileMapping {
    pub action1: PhysicalButton,
    pub action2: PhysicalButton,
    pub action3: PhysicalButton,
    pub action4: PhysicalButton,
    pub start: PhysicalButton,
    pub menu: PhysicalButton,
    pub alt_left: PhysicalButton,
    pub alt_right: PhysicalButton,
    pub deadzone: f32,
    pub stick_sensitivity: f32,
}

impl ProfileMapping {
    pub fn default_for(kind: ControllerProfileKind) -> Self {
        match kind {
            ControllerProfileKind::Ps5DualSense => Self {
                action1: PhysicalButton::South,
                action2: PhysicalButton::East,
                action3: PhysicalButton::West,
                action4: PhysicalButton::North,
                start: PhysicalButton::Start,
                menu: PhysicalButton::Back,
                alt_left: PhysicalButton::LeftShoulder,
                alt_right: PhysicalButton::RightShoulder,
                deadzone: 0.16,
                stick_sensitivity: 1.0,
            },
            ControllerProfileKind::Xbox => Self {
                action1: PhysicalButton::South,
                action2: PhysicalButton::East,
                action3: PhysicalButton::West,
                action4: PhysicalButton::North,
                start: PhysicalButton::Start,
                menu: PhysicalButton::Back,
                alt_left: PhysicalButton::LeftShoulder,
                alt_right: PhysicalButton::RightShoulder,
                deadzone: 0.18,
                stick_sensitivity: 1.0,
            },
            ControllerProfileKind::Generic => Self {
                action1: PhysicalButton::South,
                action2: PhysicalButton::East,
                action3: PhysicalButton::West,
                action4: PhysicalButton::North,
                start: PhysicalButton::Start,
                menu: PhysicalButton::Back,
                alt_left: PhysicalButton::LeftShoulder,
                alt_right: PhysicalButton::RightShoulder,
                deadzone: 0.22,
                stick_sensitivity: 1.0,
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ControllerConfig {
    pub selected_profile: ControllerProfileKind,
    pub auto_detect: bool,
    pub rumble_enabled: bool,
    pub rumble_strength: f32,
    pub dualsense_lightbar: bool,
    pub ps5: ProfileMapping,
    pub xbox: ProfileMapping,
    pub generic: ProfileMapping,
}

impl Default for ControllerConfig {
    fn default() -> Self {
        Self {
            selected_profile: ControllerProfileKind::Ps5DualSense,
            auto_detect: true,
            rumble_enabled: true,
            rumble_strength: 0.85,
            dualsense_lightbar: true,
            ps5: ProfileMapping::default_for(ControllerProfileKind::Ps5DualSense),
            xbox: ProfileMapping::default_for(ControllerProfileKind::Xbox),
            generic: ProfileMapping::default_for(ControllerProfileKind::Generic),
        }
    }
}

impl ControllerConfig {
    pub fn path() -> PathBuf {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("rust-arcade").join("controller_config.json")
    }

    pub fn load() -> Self {
        if let Ok(txt) = fs::read_to_string(Self::path()) {
            if let Ok(cfg) = serde_json::from_str(&txt) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(txt) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, txt);
        }
    }

    pub fn mapping(&self, kind: ControllerProfileKind) -> &ProfileMapping {
        match kind {
            ControllerProfileKind::Ps5DualSense => &self.ps5,
            ControllerProfileKind::Xbox => &self.xbox,
            ControllerProfileKind::Generic => &self.generic,
        }
    }

    pub fn mapping_mut(&mut self, kind: ControllerProfileKind) -> &mut ProfileMapping {
        match kind {
            ControllerProfileKind::Ps5DualSense => &mut self.ps5,
            ControllerProfileKind::Xbox => &mut self.xbox,
            ControllerProfileKind::Generic => &mut self.generic,
        }
    }
}

/// Digital + analog snapshot for one player in one frame.
#[derive(Clone, Debug, Default)]
pub struct InputState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub action1: bool,
    pub action2: bool,
    pub action3: bool,
    pub action4: bool,
    pub start: bool,
    pub menu: bool,
    pub alt_left: bool,
    pub alt_right: bool,
    pub l2: bool,
    pub r2: bool,

    // Edge-triggered pressed-this-frame flags
    pub up_just: bool,
    pub down_just: bool,
    pub left_just: bool,
    pub right_just: bool,
    pub action1_just: bool,
    pub action2_just: bool,
    pub action3_just: bool,
    pub action4_just: bool,
    pub start_just: bool,
    pub menu_just: bool,

    // Analog axes (-1.0 .. 1.0) + trigger values (0.0 .. 1.0)
    pub axis_x: f32,
    pub axis_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    pub trigger_l: f32,
    pub trigger_r: f32,

    // Mouse aim normalized (-1..1) when user moves mouse over game canvas
    pub pointer_active: bool,
    pub pointer_x: f32,
    pub pointer_y: f32,
    pub pointer_click: bool,
    pub pointer_right_click: bool,
}

impl InputState {
    pub fn compute_edges(&mut self, prev: &InputState) {
        self.up_just = self.up && !prev.up;
        self.down_just = self.down && !prev.down;
        self.left_just = self.left && !prev.left;
        self.right_just = self.right && !prev.right;
        self.action1_just = self.action1 && !prev.action1;
        self.action2_just = self.action2 && !prev.action2;
        self.action3_just = self.action3 && !prev.action3;
        self.action4_just = self.action4 && !prev.action4;
        self.start_just = self.start && !prev.start;
        self.menu_just = self.menu && !prev.menu;
    }

    pub fn any_primary_just(&self) -> bool {
        self.start_just || self.action1_just
    }
}

/// Raw snapshot of one connected physical controller for diagnostics & mapping.
#[derive(Clone, Debug)]
pub struct ConnectedGamepadInfo {
    pub index: usize,
    pub name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub detected_profile: ControllerProfileKind,
    pub backend: &'static str,
    pub pressed_buttons: Vec<PhysicalButton>,
    pub dpad: [bool; 4],
    pub left_stick: [f32; 2],
    pub right_stick: [f32; 2],
    pub triggers: [f32; 2],
}

#[derive(Clone, Debug, Default)]
pub struct KeyboardSnapshot {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub action1: bool,
    pub action2: bool,
    pub action3: bool,
    pub action4: bool,
    pub start: bool,
    pub menu: bool,
    pub alt_left: bool,
    pub alt_right: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_action1: bool,
    pub p2_action2: bool,
    pub p2_start: bool,
    pub pointer_active: bool,
    pub pointer_x: f32,
    pub pointer_y: f32,
    pub pointer_click: bool,
    pub pointer_right_click: bool,
}

// ============================================================================
// Dynamic SDL3 Gamepad FFI (supports DualSense LED, Rumble, Xbox, Generic)
// ============================================================================
const SDL_INIT_GAMEPAD: u32 = 0x0000_2000;
const SDL_GAMEPAD_TYPE_XBOX360: c_int = 2;
const SDL_GAMEPAD_TYPE_XBOXONE: c_int = 3;
const SDL_GAMEPAD_TYPE_PS5: c_int = 6;

const SDL_BTN_SOUTH: c_int = 0;
const SDL_BTN_EAST: c_int = 1;
const SDL_BTN_WEST: c_int = 2;
const SDL_BTN_NORTH: c_int = 3;
const SDL_BTN_BACK: c_int = 4;
const SDL_BTN_GUIDE: c_int = 5;
const SDL_BTN_START: c_int = 6;
const SDL_BTN_LEFT_STICK: c_int = 7;
const SDL_BTN_RIGHT_STICK: c_int = 8;
const SDL_BTN_LEFT_SHOULDER: c_int = 9;
const SDL_BTN_RIGHT_SHOULDER: c_int = 10;
const SDL_BTN_DPAD_UP: c_int = 11;
const SDL_BTN_DPAD_DOWN: c_int = 12;
const SDL_BTN_DPAD_LEFT: c_int = 13;
const SDL_BTN_DPAD_RIGHT: c_int = 14;
const SDL_BTN_TOUCHPAD: c_int = 20;

const SDL_AXIS_LEFTX: c_int = 0;
const SDL_AXIS_LEFTY: c_int = 1;
const SDL_AXIS_RIGHTX: c_int = 2;
const SDL_AXIS_RIGHTY: c_int = 3;
const SDL_AXIS_LT: c_int = 4;
const SDL_AXIS_RT: c_int = 5;

struct Sdl3Api {
    _lib: libloading::Library,
    init_sub_system: unsafe extern "C" fn(u32) -> bool,
    _set_hint: unsafe extern "C" fn(*const c_char, *const c_char) -> bool,
    update_gamepads: unsafe extern "C" fn(),
    get_gamepads: unsafe extern "C" fn(*mut c_int) -> *mut u32,
    open_gamepad: unsafe extern "C" fn(u32) -> *mut c_void,
    close_gamepad: unsafe extern "C" fn(*mut c_void),
    get_name: unsafe extern "C" fn(*mut c_void) -> *const c_char,
    get_vendor: unsafe extern "C" fn(*mut c_void) -> u16,
    get_product: unsafe extern "C" fn(*mut c_void) -> u16,
    get_type: unsafe extern "C" fn(*mut c_void) -> c_int,
    get_button: unsafe extern "C" fn(*mut c_void, c_int) -> bool,
    get_axis: unsafe extern "C" fn(*mut c_void, c_int) -> i16,
    rumble: unsafe extern "C" fn(*mut c_void, u16, u16, u32) -> bool,
    set_led: unsafe extern "C" fn(*mut c_void, u8, u8, u8) -> bool,
    sdl_free: unsafe extern "C" fn(*mut c_void),
}

struct Sdl3Backend {
    api: Sdl3Api,
    handles: HashMap<u32, *mut c_void>,
}

unsafe impl Send for Sdl3Backend {}

impl Sdl3Backend {
    fn try_load() -> Option<Self> {
        let candidates = [
            "/opt/homebrew/lib/libSDL3.dylib",
            "/usr/local/lib/libSDL3.dylib",
            "libSDL3.0.dylib",
            "libSDL3.dylib",
        ];
        for path in candidates {
            if let Ok(lib) = unsafe { libloading::Library::new(path) } {
                unsafe {
                    let init_sub_system = *lib.get::<unsafe extern "C" fn(u32) -> bool>(b"SDL_InitSubSystem\0").ok()?;
                    let set_hint = *lib.get::<unsafe extern "C" fn(*const c_char, *const c_char) -> bool>(b"SDL_SetHint\0").ok()?;
                    let update_gamepads = *lib.get::<unsafe extern "C" fn()>(b"SDL_UpdateGamepads\0").ok()?;
                    let get_gamepads = *lib.get::<unsafe extern "C" fn(*mut c_int) -> *mut u32>(b"SDL_GetGamepads\0").ok()?;
                    let open_gamepad = *lib.get::<unsafe extern "C" fn(u32) -> *mut c_void>(b"SDL_OpenGamepad\0").ok()?;
                    let close_gamepad = *lib.get::<unsafe extern "C" fn(*mut c_void)>(b"SDL_CloseGamepad\0").ok()?;
                    let get_name = *lib.get::<unsafe extern "C" fn(*mut c_void) -> *const c_char>(b"SDL_GetGamepadName\0").ok()?;
                    let get_vendor = *lib.get::<unsafe extern "C" fn(*mut c_void) -> u16>(b"SDL_GetGamepadVendor\0").ok()?;
                    let get_product = *lib.get::<unsafe extern "C" fn(*mut c_void) -> u16>(b"SDL_GetGamepadProduct\0").ok()?;
                    let get_type = *lib.get::<unsafe extern "C" fn(*mut c_void) -> c_int>(b"SDL_GetGamepadType\0").ok()?;
                    let get_button = *lib.get::<unsafe extern "C" fn(*mut c_void, c_int) -> bool>(b"SDL_GetGamepadButton\0").ok()?;
                    let get_axis = *lib.get::<unsafe extern "C" fn(*mut c_void, c_int) -> i16>(b"SDL_GetGamepadAxis\0").ok()?;
                    let rumble = *lib.get::<unsafe extern "C" fn(*mut c_void, u16, u16, u32) -> bool>(b"SDL_RumbleGamepad\0").ok()?;
                    let set_led = *lib.get::<unsafe extern "C" fn(*mut c_void, u8, u8, u8) -> bool>(b"SDL_SetGamepadLED\0").ok()?;
                    let sdl_free = *lib.get::<unsafe extern "C" fn(*mut c_void)>(b"SDL_free\0").ok()?;

                    set_hint(
                        b"SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS\0".as_ptr() as *const c_char,
                        b"1\0".as_ptr() as *const c_char,
                    );
                    // Avoid SDL3 HIDAPI running CFRunLoopRunInMode inside winit's macOS EventHandler;
                    // macOS MFI (GCController) + IOKit still support DualSense, Xbox, and Generic pads cleanly.
                    set_hint(
                        b"SDL_JOYSTICK_HIDAPI\0".as_ptr() as *const c_char,
                        b"0\0".as_ptr() as *const c_char,
                    );
                    if !init_sub_system(SDL_INIT_GAMEPAD) {
                        return None;
                    }
                    let api = Sdl3Api {
                        _lib: lib,
                        init_sub_system,
                        _set_hint: set_hint,
                        update_gamepads,
                        get_gamepads,
                        open_gamepad,
                        close_gamepad,
                        get_name,
                        get_vendor,
                        get_product,
                        get_type,
                        get_button,
                        get_axis,
                        rumble,
                        set_led,
                        sdl_free,
                    };
                    let _ = api.init_sub_system;
                    return Some(Self {
                        api,
                        handles: HashMap::new(),
                    });
                }
            }
        }
        None
    }

    fn poll(&mut self) -> Vec<(u32, *mut c_void, ConnectedGamepadInfo)> {
        unsafe {
            (self.api.update_gamepads)();
            let mut count: c_int = 0;
            let ids_ptr = (self.api.get_gamepads)(&mut count);
            let mut active_ids = Vec::new();
            if !ids_ptr.is_null() && count > 0 {
                let slice = std::slice::from_raw_parts(ids_ptr, count as usize);
                active_ids.extend_from_slice(slice);
            }
            if !ids_ptr.is_null() {
                (self.api.sdl_free)(ids_ptr as *mut c_void);
            }

            // Close removed gamepads
            self.handles.retain(|id, ptr| {
                if active_ids.contains(id) {
                    true
                } else {
                    (self.api.close_gamepad)(*ptr);
                    false
                }
            });

            let mut out = Vec::new();
            for (idx, id) in active_ids.into_iter().enumerate() {
                let ptr = *self.handles.entry(id).or_insert_with(|| (self.api.open_gamepad)(id));
                if ptr.is_null() {
                    continue;
                }
                // SDL3 (>= 3.4): SDL_GetGamepadName returns a persistent string,
                // so `cname` must NOT be SDL_free'd. Re-check if linking older SDL3.
                let cname = (self.api.get_name)(ptr);
                let name = if cname.is_null() {
                    "Controller".to_string()
                } else {
                    CStr::from_ptr(cname).to_string_lossy().into_owned()
                };
                let vid = (self.api.get_vendor)(ptr);
                let pid = (self.api.get_product)(ptr);
                let gtype = (self.api.get_type)(ptr);
                let detected_profile = classify_gamepad(vid, pid, gtype, &name);

                let btn = |b: c_int| (self.api.get_button)(ptr, b);
                let ax = |a: c_int| ((self.api.get_axis)(ptr, a) as f32) / 32767.0;

                let lt = ax(SDL_AXIS_LT).clamp(0.0, 1.0);
                let rt = ax(SDL_AXIS_RT).clamp(0.0, 1.0);
                let mut pressed = Vec::new();
                if btn(SDL_BTN_SOUTH) { pressed.push(PhysicalButton::South); }
                if btn(SDL_BTN_EAST) { pressed.push(PhysicalButton::East); }
                if btn(SDL_BTN_WEST) { pressed.push(PhysicalButton::West); }
                if btn(SDL_BTN_NORTH) { pressed.push(PhysicalButton::North); }
                if btn(SDL_BTN_LEFT_SHOULDER) { pressed.push(PhysicalButton::LeftShoulder); }
                if btn(SDL_BTN_RIGHT_SHOULDER) { pressed.push(PhysicalButton::RightShoulder); }
                if lt > 0.35 { pressed.push(PhysicalButton::LeftTrigger); }
                if rt > 0.35 { pressed.push(PhysicalButton::RightTrigger); }
                if btn(SDL_BTN_START) { pressed.push(PhysicalButton::Start); }
                if btn(SDL_BTN_BACK) { pressed.push(PhysicalButton::Back); }
                if btn(SDL_BTN_GUIDE) { pressed.push(PhysicalButton::Guide); }
                if btn(SDL_BTN_TOUCHPAD) { pressed.push(PhysicalButton::Touchpad); }
                if btn(SDL_BTN_LEFT_STICK) { pressed.push(PhysicalButton::LeftStickClick); }
                if btn(SDL_BTN_RIGHT_STICK) { pressed.push(PhysicalButton::RightStickClick); }

                let info = ConnectedGamepadInfo {
                    index: idx,
                    name,
                    vendor_id: vid,
                    product_id: pid,
                    detected_profile,
                    backend: "SDL3 Gamepad",
                    pressed_buttons: pressed,
                    dpad: [
                        btn(SDL_BTN_DPAD_UP),
                        btn(SDL_BTN_DPAD_DOWN),
                        btn(SDL_BTN_DPAD_LEFT),
                        btn(SDL_BTN_DPAD_RIGHT),
                    ],
                    left_stick: [ax(SDL_AXIS_LEFTX).clamp(-1.0, 1.0), ax(SDL_AXIS_LEFTY).clamp(-1.0, 1.0)],
                    right_stick: [ax(SDL_AXIS_RIGHTX).clamp(-1.0, 1.0), ax(SDL_AXIS_RIGHTY).clamp(-1.0, 1.0)],
                    triggers: [lt, rt],
                };
                out.push((id, ptr, info));
            }
            out
        }
    }

    fn rumble(&self, ptr: *mut c_void, low: f32, high: f32, duration_ms: u32) {
        if !ptr.is_null() {
            unsafe {
                let lo = (low.clamp(0.0, 1.0) * 65535.0) as u16;
                let hi = (high.clamp(0.0, 1.0) * 65535.0) as u16;
                (self.api.rumble)(ptr, lo, hi, duration_ms);
            }
        }
    }

    fn set_led(&self, ptr: *mut c_void, color: Color) {
        if !ptr.is_null() {
            unsafe {
                (self.api.set_led)(ptr, color.r, color.g, color.b);
            }
        }
    }
}

impl Drop for Sdl3Backend {
    fn drop(&mut self) {
        unsafe {
            for (_, ptr) in self.handles.drain() {
                if !ptr.is_null() {
                    (self.api.close_gamepad)(ptr);
                }
            }
        }
    }
}

pub fn classify_gamepad(vid: u16, _pid: u16, sdl_type: c_int, name: &str) -> ControllerProfileKind {
    let lower = name.to_ascii_lowercase();
    if vid == 0x054c || sdl_type == SDL_GAMEPAD_TYPE_PS5 || lower.contains("dualsense") || lower.contains("ps5") || lower.contains("sony") {
        ControllerProfileKind::Ps5DualSense
    } else if vid == 0x045e
        || sdl_type == SDL_GAMEPAD_TYPE_XBOXONE
        || sdl_type == SDL_GAMEPAD_TYPE_XBOX360
        || lower.contains("xbox")
        || lower.contains("xinput")
    {
        ControllerProfileKind::Xbox
    } else {
        ControllerProfileKind::Generic
    }
}

pub struct InputManager {
    pub config: ControllerConfig,
    sdl: Option<Sdl3Backend>,
    gilrs: Option<Gilrs>,
    pub connected: Vec<ConnectedGamepadInfo>,
    sdl_ptrs: Vec<*mut c_void>,
    prev_p1: InputState,
    prev_p2: InputState,
    pub p1: InputState,
    pub p2: InputState,
    last_led: Option<Color>,
    pub backend_label: String,
}

unsafe impl Send for InputManager {}

impl InputManager {
    pub fn new() -> Self {
        let config = ControllerConfig::load();
        let sdl = Sdl3Backend::try_load();
        let (gilrs, backend_label) = if sdl.is_some() {
            (None, "SDL3 Native Gamepad (DualSense / Xbox / Generic)".to_string())
        } else {
            let g = Gilrs::new().ok();
            let lbl = if g.is_some() {
                "gilrs Pure-Rust Gamepad".to_string()
            } else {
                "Keyboard / Mouse Only".to_string()
            };
            (g, lbl)
        };
        Self {
            config,
            sdl,
            gilrs,
            connected: Vec::new(),
            sdl_ptrs: Vec::new(),
            prev_p1: InputState::default(),
            prev_p2: InputState::default(),
            p1: InputState::default(),
            p2: InputState::default(),
            last_led: None,
            backend_label,
        }
    }

    pub fn active_profile(&self) -> ControllerProfileKind {
        if self.config.auto_detect {
            if let Some(first) = self.connected.first() {
                return first.detected_profile;
            }
        }
        self.config.selected_profile
    }

    pub fn poll(&mut self, kb: &KeyboardSnapshot) {
        self.prev_p1 = self.p1.clone();
        self.prev_p2 = self.p2.clone();
        self.connected.clear();
        self.sdl_ptrs.clear();

        if let Some(sdl) = &mut self.sdl {
            let pads = sdl.poll();
            for (_id, ptr, info) in pads {
                self.sdl_ptrs.push(ptr);
                self.connected.push(info);
            }
        } else if let Some(gilrs) = &mut self.gilrs {
            while let Some(_ev) = gilrs.next_event() {}
            for (idx, (_id, gp)) in gilrs.gamepads().filter(|(_, g)| g.is_connected()).enumerate() {
                let name = gp.name().to_string();
                let vid = gp.vendor_id().unwrap_or(0);
                let pid = gp.product_id().unwrap_or(0);
                let detected_profile = classify_gamepad(vid, pid, 0, &name);

                let mut pressed = Vec::new();
                let check_b = |b: Button| gp.is_pressed(b);
                if check_b(Button::South) { pressed.push(PhysicalButton::South); }
                if check_b(Button::East) { pressed.push(PhysicalButton::East); }
                if check_b(Button::West) { pressed.push(PhysicalButton::West); }
                if check_b(Button::North) { pressed.push(PhysicalButton::North); }
                if check_b(Button::LeftTrigger) { pressed.push(PhysicalButton::LeftShoulder); }
                if check_b(Button::RightTrigger) { pressed.push(PhysicalButton::RightShoulder); }
                let lt = gp.button_data(Button::LeftTrigger2).map(|d| d.value()).unwrap_or(0.0);
                let rt = gp.button_data(Button::RightTrigger2).map(|d| d.value()).unwrap_or(0.0);
                if lt > 0.35 || check_b(Button::LeftTrigger2) { pressed.push(PhysicalButton::LeftTrigger); }
                if rt > 0.35 || check_b(Button::RightTrigger2) { pressed.push(PhysicalButton::RightTrigger); }
                if check_b(Button::Start) { pressed.push(PhysicalButton::Start); }
                if check_b(Button::Select) { pressed.push(PhysicalButton::Back); }
                if check_b(Button::Mode) { pressed.push(PhysicalButton::Guide); }
                if check_b(Button::LeftThumb) { pressed.push(PhysicalButton::LeftStickClick); }
                if check_b(Button::RightThumb) { pressed.push(PhysicalButton::RightStickClick); }

                self.connected.push(ConnectedGamepadInfo {
                    index: idx,
                    name,
                    vendor_id: vid,
                    product_id: pid,
                    detected_profile,
                    backend: "gilrs",
                    pressed_buttons: pressed,
                    dpad: [
                        check_b(Button::DPadUp),
                        check_b(Button::DPadDown),
                        check_b(Button::DPadLeft),
                        check_b(Button::DPadRight),
                    ],
                    left_stick: [
                        gp.value(Axis::LeftStickX).clamp(-1.0, 1.0),
                        -gp.value(Axis::LeftStickY).clamp(-1.0, 1.0),
                    ],
                    right_stick: [
                        gp.value(Axis::RightStickX).clamp(-1.0, 1.0),
                        -gp.value(Axis::RightStickY).clamp(-1.0, 1.0),
                    ],
                    triggers: [lt, rt],
                });
            }
        }

        let profile = self.active_profile();
        let map = self.config.mapping(profile).clone();

        let mut p1 = InputState::default();
        if let Some(gp) = self.connected.first() {
            apply_gamepad(&mut p1, gp, &map);
        }
        // Merge keyboard P1
        p1.up |= kb.up;
        p1.down |= kb.down;
        p1.left |= kb.left;
        p1.right |= kb.right;
        p1.action1 |= kb.action1;
        p1.action2 |= kb.action2;
        p1.action3 |= kb.action3;
        p1.action4 |= kb.action4;
        p1.start |= kb.start;
        p1.menu |= kb.menu;
        p1.alt_left |= kb.alt_left;
        p1.alt_right |= kb.alt_right;
        if kb.left && !kb.right { p1.axis_x = -1.0; } else if kb.right && !kb.left { p1.axis_x = 1.0; }
        if kb.up && !kb.down { p1.axis_y = -1.0; } else if kb.down && !kb.up { p1.axis_y = 1.0; }
        p1.pointer_active = kb.pointer_active;
        p1.pointer_x = kb.pointer_x;
        p1.pointer_y = kb.pointer_y;
        p1.pointer_click = kb.pointer_click;
        p1.pointer_right_click = kb.pointer_right_click;
        p1.compute_edges(&self.prev_p1);

        let mut p2 = InputState::default();
        if let Some(gp2) = self.connected.get(1) {
            let p2_map = self.config.mapping(if self.config.auto_detect {
                gp2.detected_profile
            } else {
                self.config.selected_profile
            });
            apply_gamepad(&mut p2, gp2, p2_map);
        }
        p2.up |= kb.p2_up;
        p2.down |= kb.p2_down;
        p2.left |= kb.p2_left;
        p2.right |= kb.p2_right;
        p2.action1 |= kb.p2_action1;
        p2.action2 |= kb.p2_action2;
        p2.start |= kb.p2_start;
        p2.compute_edges(&self.prev_p2);

        self.p1 = p1;
        self.p2 = p2;
    }

    pub fn dispatch_rumble(&self, reqs: &[RumbleRequest]) {
        if !self.config.rumble_enabled {
            return;
        }
        let Some(sdl) = &self.sdl else {
            return;
        };
        let strength = self.config.rumble_strength.clamp(0.0, 1.0);
        for req in reqs {
            if let Some(&ptr) = self.sdl_ptrs.get(req.player) {
                sdl.rumble(ptr, req.low_freq * strength, req.high_freq * strength, req.duration_ms);
            }
        }
    }

    pub fn update_dualsense_led(&mut self, color: Color) {
        if !self.config.dualsense_lightbar {
            return;
        }
        if self.last_led == Some(color) {
            return;
        }
        let Some(sdl) = &self.sdl else {
            return;
        };
        for (idx, info) in self.connected.iter().enumerate() {
            if info.detected_profile == ControllerProfileKind::Ps5DualSense {
                if let Some(&ptr) = self.sdl_ptrs.get(idx) {
                    sdl.set_led(ptr, color);
                }
            }
        }
        self.last_led = Some(color);
    }
}

impl Default for InputManager {
    fn default() -> Self {
        Self::new()
    }
}

fn apply_gamepad(out: &mut InputState, gp: &ConnectedGamepadInfo, map: &ProfileMapping) {
    let dz = map.deadzone.clamp(0.05, 0.6);
    let lx = if gp.left_stick[0].abs() < dz { 0.0 } else {
        ((gp.left_stick[0].abs() - dz) / (1.0 - dz) * map.stick_sensitivity).clamp(0.0, 1.0) * gp.left_stick[0].signum()
    };
    let ly = if gp.left_stick[1].abs() < dz { 0.0 } else {
        ((gp.left_stick[1].abs() - dz) / (1.0 - dz) * map.stick_sensitivity).clamp(0.0, 1.0) * gp.left_stick[1].signum()
    };
    out.axis_x = lx;
    out.axis_y = ly;
    out.right_x = if gp.right_stick[0].abs() < dz { 0.0 } else { gp.right_stick[0] };
    out.right_y = if gp.right_stick[1].abs() < dz { 0.0 } else { gp.right_stick[1] };
    out.trigger_l = gp.triggers[0];
    out.trigger_r = gp.triggers[1];
    out.l2 = gp.triggers[0] > 0.35;
    out.r2 = gp.triggers[1] > 0.35;

    out.up = gp.dpad[0] || ly < -0.45;
    out.down = gp.dpad[1] || ly > 0.45;
    out.left = gp.dpad[2] || lx < -0.45;
    out.right = gp.dpad[3] || lx > 0.45;

    let has = |pb: PhysicalButton| gp.pressed_buttons.contains(&pb);
    out.action1 = has(map.action1);
    out.action2 = has(map.action2);
    out.action3 = has(map.action3);
    out.action4 = has(map.action4);
    out.start = has(map.start);
    out.menu = has(map.menu) || has(PhysicalButton::Guide) || has(PhysicalButton::Touchpad);
    out.alt_left = has(map.alt_left) || out.l2;
    out.alt_right = has(map.alt_right) || out.r2;
}
