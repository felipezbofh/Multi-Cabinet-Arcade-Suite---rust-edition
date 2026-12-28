#![allow(dead_code, unused_imports, clippy::all)]
//! Hardware GPU detection and Metal compute offload for the `768x640` Amplifone
//! color-vector phosphor persistence decay, 13-tap RGB bloom halo, white-hot beam core,
//! and RGBA8 tonemapping pass — with automatic CPU software fallback if no GPU is present.

/// Runtime GPU compute accelerator with seamless CPU software fallback.
pub struct GpuAccelerator {
    width: usize,
    height: usize,
    device_name: String,
    backend_name: &'static str,
    unified_memory: bool,
    force_cpu: bool,
    dispatched_frames: u64,
    #[cfg(target_os = "macos")]
    metal: Option<macos::MetalAmplifoneContext>,
    #[cfg(not(target_os = "macos"))]
    wgpu_active: bool,
}

impl GpuAccelerator {
    /// Probes system hardware for a Metal-capable GPU on macOS or wgpu DX12/Vulkan GPU on
    /// Windows & Linux; falls back cleanly to CPU software processing if unavailable.
    pub fn new(width: usize, height: usize) -> Self {
        #[cfg(target_os = "macos")]
        {
            if let Some(ctx) = macos::MetalAmplifoneContext::new(width, height) {
                let device_name = ctx.device_name.clone();
                let unified_memory = ctx.unified_memory;
                return Self {
                    width,
                    height,
                    device_name,
                    backend_name: "Metal",
                    unified_memory,
                    force_cpu: false,
                    dispatched_frames: 0,
                    metal: Some(ctx),
                };
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            if let Some((device_name, backend_name, unified_memory)) =
                crate::gpu_shared::wgpu_compute::probe_info()
            {
                return Self {
                    width,
                    height,
                    device_name,
                    backend_name,
                    unified_memory,
                    force_cpu: false,
                    dispatched_frames: 0,
                    wgpu_active: true,
                };
            }
        }

        Self {
            width,
            height,
            device_name: "CPU Software Fallback".to_string(),
            backend_name: "CPU",
            unified_memory: false,
            force_cpu: false,
            dispatched_frames: 0,
            #[cfg(target_os = "macos")]
            metal: None,
            #[cfg(not(target_os = "macos"))]
            wgpu_active: false,
        }
    }

    /// Creates an explicitly CPU-only instance (useful for fallback parity testing).
    pub fn new_cpu_only(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            device_name: "CPU Software Fallback".to_string(),
            backend_name: "CPU",
            unified_memory: false,
            force_cpu: true,
            dispatched_frames: 0,
            #[cfg(target_os = "macos")]
            metal: None,
            #[cfg(not(target_os = "macos"))]
            wgpu_active: false,
        }
    }

    /// Whether hardware GPU compute offload is currently active.
    pub fn is_active(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            !self.force_cpu && self.metal.is_some()
        }
        #[cfg(not(target_os = "macos"))]
        {
            !self.force_cpu && self.wgpu_active
        }
    }

    /// Allows toggling CPU fallback at runtime or in tests.
    pub fn set_force_cpu(&mut self, force_cpu: bool) {
        self.force_cpu = force_cpu;
    }

    /// Detected hardware GPU name (e.g. `"Apple M5"`), or `"CPU Software Fallback"`.
    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    /// Whether the detected GPU shares unified memory with the CPU.
    pub fn has_unified_memory(&self) -> bool {
        self.unified_memory
    }

    /// Number of frames processed through the hardware GPU compute pipeline.
    pub fn dispatched_frames(&self) -> u64 {
        self.dispatched_frames
    }

    /// Formatted status string for the `[Tab]` Machine & Controller Status panel.
    pub fn status_label(&self) -> String {
        if self.is_active() {
            format!("ON ({} {})", self.device_name, self.backend_name)
        } else {
            "OFF (CPU Software Fallback)".to_string()
        }
    }

    /// Runs the `width x height` RGB Amplifone phosphor persistence decay + 13-tap bloom halo +
    /// white-hot core + RGBA8 tonemapping pass on the GPU if active, or on the CPU otherwise.
    pub fn process_amplifone_frame(
        &mut self,
        beam_rgb: &[u8],
        phosphor_rgb: &mut [u8],
        out_rgba: &mut [u8],
        decay_mul: u8,
        bloom_mul: u16,
    ) {
        let byte_len = self.width * self.height * 4;
        debug_assert_eq!(beam_rgb.len(), byte_len);
        debug_assert_eq!(phosphor_rgb.len(), byte_len);
        debug_assert_eq!(out_rgba.len(), byte_len);

        #[cfg(target_os = "macos")]
        if !self.force_cpu {
            if let Some(ctx) = self.metal.as_mut() {
                if ctx.dispatch(beam_rgb, phosphor_rgb, out_rgba, decay_mul, bloom_mul) {
                    self.dispatched_frames += 1;
                    return;
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        if !self.force_cpu
            && self.wgpu_active
            && crate::gpu_shared::wgpu_compute::process_amplifone(
                self.width,
                self.height,
                decay_mul as u32,
                bloom_mul as u32,
                beam_rgb,
                phosphor_rgb,
                out_rgba,
            )
        {
            self.dispatched_frames += 1;
            return;
        }

        cpu_process_amplifone(
            self.width,
            self.height,
            beam_rgb,
            phosphor_rgb,
            out_rgba,
            decay_mul,
            bloom_mul,
        );
    }
}

/// Pure-Rust CPU software reference / fallback implementation matching the Metal compute kernel.
pub fn cpu_process_amplifone(
    width: usize,
    height: usize,
    beam_rgb: &[u8],
    phosphor_rgb: &mut [u8],
    out_rgba: &mut [u8],
    decay_mul: u8,
    bloom_mul: u16,
) {
    let dm = decay_mul as u32;
    let total_px = width * height;

    // Pass 1: Phosphor persistence decay + new RGB electron beam accumulation
    for i in 0..total_px {
        let off = i * 4;
        let pr = ((phosphor_rgb[off] as u32 * dm) >> 8) + beam_rgb[off] as u32;
        let pg = ((phosphor_rgb[off + 1] as u32 * dm) >> 8) + beam_rgb[off + 1] as u32;
        let pb = ((phosphor_rgb[off + 2] as u32 * dm) >> 8) + beam_rgb[off + 2] as u32;
        phosphor_rgb[off] = pr.min(255) as u8;
        phosphor_rgb[off + 1] = pg.min(255) as u8;
        phosphor_rgb[off + 2] = pb.min(255) as u8;
        phosphor_rgb[off + 3] = 255;
    }

    // Pass 2: 13-tap 2-ring Amplifone RGB bloom halo + white-hot beam core + RGBA8 tonemap
    let bloom_k = bloom_mul as f32 / 256.0;
    for y in 0..height {
        let ym1 = y.saturating_sub(1);
        let yp1 = (y + 1).min(height - 1);
        let ym2 = y.saturating_sub(2);
        let yp2 = (y + 2).min(height - 1);

        for x in 0..width {
            let idx = (y * width + x) * 4;
            let xm1 = x.saturating_sub(1);
            let xp1 = (x + 1).min(width - 1);
            let xm2 = x.saturating_sub(2);
            let xp2 = (x + 2).min(width - 1);

            let c_r = phosphor_rgb[idx] as f32;
            let c_g = phosphor_rgb[idx + 1] as f32;
            let c_b = phosphor_rgb[idx + 2] as f32;

            let i_l1 = (y * width + xm1) * 4;
            let i_r1 = (y * width + xp1) * 4;
            let i_u1 = (ym1 * width + x) * 4;
            let i_d1 = (yp1 * width + x) * 4;

            // Fast early-out for pure black deep-space background pixels
            let quick_sum = phosphor_rgb[idx] as u32
                + phosphor_rgb[idx + 1] as u32
                + phosphor_rgb[idx + 2] as u32
                + phosphor_rgb[i_l1] as u32
                + phosphor_rgb[i_l1 + 1] as u32
                + phosphor_rgb[i_l1 + 2] as u32
                + phosphor_rgb[i_r1] as u32
                + phosphor_rgb[i_r1 + 1] as u32
                + phosphor_rgb[i_r1 + 2] as u32
                + phosphor_rgb[i_u1] as u32
                + phosphor_rgb[i_u1 + 1] as u32
                + phosphor_rgb[i_u1 + 2] as u32
                + phosphor_rgb[i_d1] as u32
                + phosphor_rgb[i_d1 + 1] as u32
                + phosphor_rgb[i_d1 + 2] as u32;

            let i_l2 = (y * width + xm2) * 4;
            let i_r2 = (y * width + xp2) * 4;
            let i_u2 = (ym2 * width + x) * 4;
            let i_d2 = (yp2 * width + x) * 4;

            if quick_sum == 0
                && phosphor_rgb[i_l2] == 0
                && phosphor_rgb[i_l2 + 1] == 0
                && phosphor_rgb[i_l2 + 2] == 0
                && phosphor_rgb[i_r2] == 0
                && phosphor_rgb[i_r2 + 1] == 0
                && phosphor_rgb[i_r2 + 2] == 0
                && phosphor_rgb[i_u2] == 0
                && phosphor_rgb[i_u2 + 1] == 0
                && phosphor_rgb[i_u2 + 2] == 0
                && phosphor_rgb[i_d2] == 0
                && phosphor_rgb[i_d2 + 1] == 0
                && phosphor_rgb[i_d2 + 2] == 0
            {
                let i_ul = (ym1 * width + xm1) * 4;
                let i_ur = (ym1 * width + xp1) * 4;
                let i_dl = (yp1 * width + xm1) * 4;
                let i_dr = (yp1 * width + xp1) * 4;
                let diag_any = phosphor_rgb[i_ul]
                    | phosphor_rgb[i_ul + 1]
                    | phosphor_rgb[i_ul + 2]
                    | phosphor_rgb[i_ur]
                    | phosphor_rgb[i_ur + 1]
                    | phosphor_rgb[i_ur + 2]
                    | phosphor_rgb[i_dl]
                    | phosphor_rgb[i_dl + 1]
                    | phosphor_rgb[i_dl + 2]
                    | phosphor_rgb[i_dr]
                    | phosphor_rgb[i_dr + 1]
                    | phosphor_rgb[i_dr + 2];
                if diag_any == 0 {
                    out_rgba[idx] = 0;
                    out_rgba[idx + 1] = 0;
                    out_rgba[idx + 2] = 0;
                    out_rgba[idx + 3] = 255;
                    continue;
                }
            }

            let i_ul = (ym1 * width + xm1) * 4;
            let i_ur = (ym1 * width + xp1) * 4;
            let i_dl = (yp1 * width + xm1) * 4;
            let i_dr = (yp1 * width + xp1) * 4;

            let sample_chan = |ch: usize| -> f32 {
                let r1 = phosphor_rgb[i_l1 + ch] as f32
                    + phosphor_rgb[i_r1 + ch] as f32
                    + phosphor_rgb[i_u1 + ch] as f32
                    + phosphor_rgb[i_d1 + ch] as f32;
                let d1 = phosphor_rgb[i_ul + ch] as f32
                    + phosphor_rgb[i_ur + ch] as f32
                    + phosphor_rgb[i_dl + ch] as f32
                    + phosphor_rgb[i_dr + ch] as f32;
                let r2 = phosphor_rgb[i_l2 + ch] as f32
                    + phosphor_rgb[i_r2 + ch] as f32
                    + phosphor_rgb[i_u2 + ch] as f32
                    + phosphor_rgb[i_d2 + ch] as f32;
                (r1 * 0.145 + d1 * 0.085 + r2 * 0.055) * bloom_k
            };

            let mut r = c_r * 1.06 + sample_chan(0);
            let mut g = c_g * 1.06 + sample_chan(1);
            let mut b = c_b * 1.06 + sample_chan(2);

            let peak = r.max(g).max(b);
            if peak > 215.0 {
                let hot = (peak - 215.0) * 0.55;
                r += hot;
                g += hot;
                b += hot;
            }

            out_rgba[idx] = r.clamp(0.0, 255.0) as u8;
            out_rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            out_rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            out_rgba[idx + 3] = 255;
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use objc::runtime::{Class, Object, Sel, BOOL, NO};
    use objc::{sel, sel_impl};
    use std::ffi::{c_void, CStr, CString};
    use std::mem::transmute;
    use std::os::raw::c_char;
    use std::ptr;

    #[link(name = "Metal", kind = "framework")]
    extern "C" {
        fn MTLCreateSystemDefaultDevice() -> *mut Object;
    }

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    #[link(name = "objc")]
    extern "C" {
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
        fn objc_msgSend();
    }

    const MTL_RESOURCE_STORAGE_MODE_SHARED: usize = 0;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTLSize {
        width: usize,
        height: usize,
        depth: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct AmplifoneParams {
        width: u32,
        height: u32,
        decay_mul: u32,
        bloom_mul: u32,
    }

    // Exact arm64 C ABI function pointer signatures for objc_msgSend
    type MsgId0 = unsafe extern "C" fn(*mut Object, Sel) -> *mut Object;
    type MsgId1 = unsafe extern "C" fn(*mut Object, Sel, *mut Object) -> *mut Object;
    type MsgClsStr = unsafe extern "C" fn(*const Class, Sel, *const c_char) -> *mut Object;
    type MsgCStr = unsafe extern "C" fn(*mut Object, Sel) -> *const c_char;
    type MsgBool = unsafe extern "C" fn(*mut Object, Sel) -> BOOL;
    type MsgResponds = unsafe extern "C" fn(*mut Object, Sel, Sel) -> BOOL;
    type MsgNewLib =
        unsafe extern "C" fn(*mut Object, Sel, *mut Object, *mut Object, *mut *mut Object) -> *mut Object;
    type MsgNewPso =
        unsafe extern "C" fn(*mut Object, Sel, *mut Object, *mut *mut Object) -> *mut Object;
    type MsgNewBuf = unsafe extern "C" fn(*mut Object, Sel, usize, usize) -> *mut Object;
    type MsgContents = unsafe extern "C" fn(*mut Object, Sel) -> *mut c_void;
    type MsgVoid0 = unsafe extern "C" fn(*mut Object, Sel);
    type MsgSetPso = unsafe extern "C" fn(*mut Object, Sel, *mut Object);
    type MsgSetBuf = unsafe extern "C" fn(*mut Object, Sel, *mut Object, usize, usize);
    type MsgDispatch = unsafe extern "C" fn(*mut Object, Sel, MTLSize, MTLSize);

    const AMPLIFONE_MSL_SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct AmplifoneParams {
    uint width;
    uint height;
    uint decay_mul;
    uint bloom_mul;
};

kernel void amplifone_decay_accum(
    device const uchar4* beam [[buffer(0)]],
    device uchar4* phosphor [[buffer(1)]],
    constant AmplifoneParams& p [[buffer(2)]],
    uint2 gid [[thread_position_in_grid]]
) {
    if (gid.x >= p.width || gid.y >= p.height) {
        return;
    }
    uint idx = gid.y * p.width + gid.x;
    uint4 prev = uint4(phosphor[idx]);
    uint4 cur = uint4(beam[idx]);
    uint4 dec = (prev * p.decay_mul) >> 8;
    uint4 sum = min(dec + cur, uint4(255u));
    phosphor[idx] = uchar4(uchar(sum.x), uchar(sum.y), uchar(sum.z), 255);
}

kernel void amplifone_bloom_tonemap(
    device const uchar4* phosphor [[buffer(0)]],
    device uchar4* out_rgba [[buffer(1)]],
    constant AmplifoneParams& p [[buffer(2)]],
    uint2 gid [[thread_position_in_grid]]
) {
    if (gid.x >= p.width || gid.y >= p.height) {
        return;
    }
    int w = int(p.width);
    int h = int(p.height);
    int x = int(gid.x);
    int y = int(gid.y);

    float3 c = float3(phosphor[y * w + x].xyz);

    int xm1 = max(x - 1, 0);
    int xp1 = min(x + 1, w - 1);
    int ym1 = max(y - 1, 0);
    int yp1 = min(y + 1, h - 1);
    int xm2 = max(x - 2, 0);
    int xp2 = min(x + 2, w - 1);
    int ym2 = max(y - 2, 0);
    int yp2 = min(y + 2, h - 1);

    float3 ring1 =
        float3(phosphor[y * w + xm1].xyz) +
        float3(phosphor[y * w + xp1].xyz) +
        float3(phosphor[ym1 * w + x].xyz) +
        float3(phosphor[yp1 * w + x].xyz);

    float3 diag1 =
        float3(phosphor[ym1 * w + xm1].xyz) +
        float3(phosphor[ym1 * w + xp1].xyz) +
        float3(phosphor[yp1 * w + xm1].xyz) +
        float3(phosphor[yp1 * w + xp1].xyz);

    float3 ring2 =
        float3(phosphor[y * w + xm2].xyz) +
        float3(phosphor[y * w + xp2].xyz) +
        float3(phosphor[ym2 * w + x].xyz) +
        float3(phosphor[yp2 * w + x].xyz);

    float bloom_k = float(p.bloom_mul) / 256.0f;
    float3 halo = (ring1 * 0.145f + diag1 * 0.085f + ring2 * 0.055f) * bloom_k;
    float3 rgb = c * 1.06f + halo;

    float peak = max(rgb.x, max(rgb.y, rgb.z));
    if (peak > 215.0f) {
        float hot = (peak - 215.0f) * 0.55f;
        rgb += float3(hot);
    }

    uint3 u = uint3(clamp(rgb, 0.0f, 255.0f));
    out_rgba[y * w + x] = uchar4(uchar(u.x), uchar(u.y), uchar(u.z), 255);
}
"#;

    pub struct MetalAmplifoneContext {
        pub device_name: String,
        pub unified_memory: bool,
        width: usize,
        height: usize,
        device: *mut Object,
        queue: *mut Object,
        library: *mut Object,
        pso_decay: *mut Object,
        pso_bloom: *mut Object,
        beam_buf: *mut Object,
        phosphor_buf: *mut Object,
        out_buf: *mut Object,
        params_buf: *mut Object,
    }

    unsafe impl Send for MetalAmplifoneContext {}

    unsafe fn release_obj(obj: *mut Object) {
        if !obj.is_null() {
            let msg_void: MsgVoid0 = transmute(objc_msgSend as *const ());
            msg_void(obj, sel!(release));
        }
    }

    unsafe fn make_nsstring(s: &str) -> Option<*mut Object> {
        let cls = Class::get("NSString")?;
        let cstr = CString::new(s).ok()?;
        let msg_str: MsgClsStr = transmute(objc_msgSend as *const ());
        let ns = msg_str(cls as *const Class, sel!(stringWithUTF8String:), cstr.as_ptr());
        if ns.is_null() {
            None
        } else {
            Some(ns)
        }
    }

    impl MetalAmplifoneContext {
        pub fn new(width: usize, height: usize) -> Option<Self> {
            unsafe {
                let pool = objc_autoreleasePoolPush();
                let res = Self::init_inner(width, height);
                objc_autoreleasePoolPop(pool);
                res
            }
        }

        unsafe fn init_inner(width: usize, height: usize) -> Option<Self> {
            let device = MTLCreateSystemDefaultDevice();
            if device.is_null() {
                return None;
            }

            let msg_id0: MsgId0 = transmute(objc_msgSend as *const ());
            let msg_id1: MsgId1 = transmute(objc_msgSend as *const ());
            let msg_cstr: MsgCStr = transmute(objc_msgSend as *const ());
            let msg_bool: MsgBool = transmute(objc_msgSend as *const ());
            let msg_resp: MsgResponds = transmute(objc_msgSend as *const ());
            let msg_new_lib: MsgNewLib = transmute(objc_msgSend as *const ());
            let msg_new_pso: MsgNewPso = transmute(objc_msgSend as *const ());
            let msg_new_buf: MsgNewBuf = transmute(objc_msgSend as *const ());

            let name_ns = msg_id0(device, sel!(name));
            let device_name = if !name_ns.is_null() {
                let cptr = msg_cstr(name_ns, sel!(UTF8String));
                if !cptr.is_null() {
                    CStr::from_ptr(cptr).to_string_lossy().into_owned()
                } else {
                    "Apple Metal GPU".to_string()
                }
            } else {
                "Apple Metal GPU".to_string()
            };

            let unified_memory = if msg_resp(device, sel!(respondsToSelector:), sel!(hasUnifiedMemory)) != NO {
                msg_bool(device, sel!(hasUnifiedMemory)) != NO
            } else {
                false
            };

            let queue = msg_id0(device, sel!(newCommandQueue));
            if queue.is_null() {
                release_obj(device);
                return None;
            }

            let Some(src_ns) = make_nsstring(AMPLIFONE_MSL_SOURCE) else {
                release_obj(queue);
                release_obj(device);
                return None;
            };

            let mut err: *mut Object = ptr::null_mut();
            let library = msg_new_lib(
                device,
                sel!(newLibraryWithSource:options:error:),
                src_ns,
                ptr::null_mut(),
                &mut err,
            );
            if library.is_null() {
                release_obj(queue);
                release_obj(device);
                return None;
            }

            let Some(fn1_name) = make_nsstring("amplifone_decay_accum") else {
                release_obj(library);
                release_obj(queue);
                release_obj(device);
                return None;
            };
            let Some(fn2_name) = make_nsstring("amplifone_bloom_tonemap") else {
                release_obj(library);
                release_obj(queue);
                release_obj(device);
                return None;
            };

            let fn_decay = msg_id1(library, sel!(newFunctionWithName:), fn1_name);
            let fn_bloom = msg_id1(library, sel!(newFunctionWithName:), fn2_name);
            if fn_decay.is_null() || fn_bloom.is_null() {
                release_obj(fn_decay);
                release_obj(fn_bloom);
                release_obj(library);
                release_obj(queue);
                release_obj(device);
                return None;
            }

            let mut err1: *mut Object = ptr::null_mut();
            let pso_decay = msg_new_pso(
                device,
                sel!(newComputePipelineStateWithFunction:error:),
                fn_decay,
                &mut err1,
            );
            let mut err2: *mut Object = ptr::null_mut();
            let pso_bloom = msg_new_pso(
                device,
                sel!(newComputePipelineStateWithFunction:error:),
                fn_bloom,
                &mut err2,
            );
            release_obj(fn_decay);
            release_obj(fn_bloom);

            if pso_decay.is_null() || pso_bloom.is_null() {
                release_obj(pso_decay);
                release_obj(pso_bloom);
                release_obj(library);
                release_obj(queue);
                release_obj(device);
                return None;
            }

            let byte_len = width * height * 4;
            let beam_buf = msg_new_buf(
                device,
                sel!(newBufferWithLength:options:),
                byte_len,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            let phosphor_buf = msg_new_buf(
                device,
                sel!(newBufferWithLength:options:),
                byte_len,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            let out_buf = msg_new_buf(
                device,
                sel!(newBufferWithLength:options:),
                byte_len,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            let params_buf = msg_new_buf(
                device,
                sel!(newBufferWithLength:options:),
                std::mem::size_of::<AmplifoneParams>(),
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );

            if beam_buf.is_null()
                || phosphor_buf.is_null()
                || out_buf.is_null()
                || params_buf.is_null()
            {
                release_obj(beam_buf);
                release_obj(phosphor_buf);
                release_obj(out_buf);
                release_obj(params_buf);
                release_obj(pso_decay);
                release_obj(pso_bloom);
                release_obj(library);
                release_obj(queue);
                release_obj(device);
                return None;
            }

            Some(Self {
                device_name,
                unified_memory,
                width,
                height,
                device,
                queue,
                library,
                pso_decay,
                pso_bloom,
                beam_buf,
                phosphor_buf,
                out_buf,
                params_buf,
            })
        }

        pub fn dispatch(
            &mut self,
            beam_rgb: &[u8],
            phosphor_rgb: &mut [u8],
            out_rgba: &mut [u8],
            decay_mul: u8,
            bloom_mul: u16,
        ) -> bool {
            unsafe {
                let pool = objc_autoreleasePoolPush();
                let ok = self.dispatch_inner(beam_rgb, phosphor_rgb, out_rgba, decay_mul, bloom_mul);
                objc_autoreleasePoolPop(pool);
                ok
            }
        }

        unsafe fn dispatch_inner(
            &mut self,
            beam_rgb: &[u8],
            phosphor_rgb: &mut [u8],
            out_rgba: &mut [u8],
            decay_mul: u8,
            bloom_mul: u16,
        ) -> bool {
            let msg_contents: MsgContents = transmute(objc_msgSend as *const ());
            let msg_id0: MsgId0 = transmute(objc_msgSend as *const ());
            let msg_void0: MsgVoid0 = transmute(objc_msgSend as *const ());
            let msg_set_pso: MsgSetPso = transmute(objc_msgSend as *const ());
            let msg_set_buf: MsgSetBuf = transmute(objc_msgSend as *const ());
            let msg_dispatch: MsgDispatch = transmute(objc_msgSend as *const ());

            let byte_len = self.width * self.height * 4;
            let beam_ptr = msg_contents(self.beam_buf, sel!(contents)) as *mut u8;
            let phos_ptr = msg_contents(self.phosphor_buf, sel!(contents)) as *mut u8;
            let out_ptr = msg_contents(self.out_buf, sel!(contents)) as *mut u8;
            let params_ptr = msg_contents(self.params_buf, sel!(contents)) as *mut AmplifoneParams;

            if beam_ptr.is_null() || phos_ptr.is_null() || out_ptr.is_null() || params_ptr.is_null() {
                return false;
            }

            ptr::copy_nonoverlapping(beam_rgb.as_ptr(), beam_ptr, byte_len);
            ptr::copy_nonoverlapping(phosphor_rgb.as_ptr(), phos_ptr, byte_len);
            *params_ptr = AmplifoneParams {
                width: self.width as u32,
                height: self.height as u32,
                decay_mul: decay_mul as u32,
                bloom_mul: bloom_mul as u32,
            };

            let cmd_buf = msg_id0(self.queue, sel!(commandBuffer));
            if cmd_buf.is_null() {
                return false;
            }
            let enc = msg_id0(cmd_buf, sel!(computeCommandEncoder));
            if enc.is_null() {
                return false;
            }

            let threads_per_group = MTLSize {
                width: 16,
                height: 16,
                depth: 1,
            };
            let threadgroups = MTLSize {
                width: self.width.div_ceil(16),
                height: self.height.div_ceil(16),
                depth: 1,
            };

            // Pass 1: Phosphor persistence decay + new beam accumulation
            msg_set_pso(enc, sel!(setComputePipelineState:), self.pso_decay);
            msg_set_buf(enc, sel!(setBuffer:offset:atIndex:), self.beam_buf, 0, 0);
            msg_set_buf(enc, sel!(setBuffer:offset:atIndex:), self.phosphor_buf, 0, 1);
            msg_set_buf(enc, sel!(setBuffer:offset:atIndex:), self.params_buf, 0, 2);
            msg_dispatch(
                enc,
                sel!(dispatchThreadgroups:threadsPerThreadgroup:),
                threadgroups,
                threads_per_group,
            );

            // Pass 2: 13-tap Amplifone RGB bloom halo + white-hot core + RGBA8 tonemapping
            msg_set_pso(enc, sel!(setComputePipelineState:), self.pso_bloom);
            msg_set_buf(enc, sel!(setBuffer:offset:atIndex:), self.phosphor_buf, 0, 0);
            msg_set_buf(enc, sel!(setBuffer:offset:atIndex:), self.out_buf, 0, 1);
            msg_set_buf(enc, sel!(setBuffer:offset:atIndex:), self.params_buf, 0, 2);
            msg_dispatch(
                enc,
                sel!(dispatchThreadgroups:threadsPerThreadgroup:),
                threadgroups,
                threads_per_group,
            );

            msg_void0(enc, sel!(endEncoding));
            msg_void0(cmd_buf, sel!(commit));
            msg_void0(cmd_buf, sel!(waitUntilCompleted));

            ptr::copy_nonoverlapping(phos_ptr, phosphor_rgb.as_mut_ptr(), byte_len);
            ptr::copy_nonoverlapping(out_ptr, out_rgba.as_mut_ptr(), byte_len);
            true
        }
    }

    impl Drop for MetalAmplifoneContext {
        fn drop(&mut self) {
            unsafe {
                release_obj(self.params_buf);
                release_obj(self.out_buf);
                release_obj(self.phosphor_buf);
                release_obj(self.beam_buf);
                release_obj(self.pso_bloom);
                release_obj(self.pso_decay);
                release_obj(self.library);
                release_obj(self.queue);
                release_obj(self.device);
            }
        }
    }
}
