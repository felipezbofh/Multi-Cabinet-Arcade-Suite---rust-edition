#![allow(dead_code, unused_imports, clippy::all)]
//! Hardware GPU detection and compute offload for the 320x224 arcade RGBA framebuffer.
//!
//! On macOS, directly links `Metal.framework` and `Foundation.framework`, queries
//! `MTLCreateSystemDefaultDevice()`, reads the GPU `name` (e.g. `"Apple M5"`) and
//! `hasUnifiedMemory`, compiles an inline Metal Shading Language (`MSL`) compute
//! kernel (`arcade_present_pass`) into a `MTLComputePipelineState` backed by a
//! persistent shared `MTLBuffer`, and dispatches per-frame compute passes inside an
//! `objc_autoreleasePoolPush` / `objc_autoreleasePoolPop` scope using exact arm64-safe
//! `objc_msgSend` function pointer casts.
//!
//! Automatically falls back to deterministic CPU software processing if no Metal GPU
//! is present or if GPU offload is manually toggled off.

pub const ARCADE_WIDTH: usize = 320;
pub const ARCADE_HEIGHT: usize = 224;
pub const ARCADE_FB_BYTES: usize = ARCADE_WIDTH * ARCADE_HEIGHT * 4;

/// Inline Metal Shading Language compute kernel (`arcade_present_pass`).
pub const MSL_ARCADE_PRESENT_SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct PresentParams {
    uint width;
    uint height;
    uint scanlines;
    uint enhance;
};

kernel void arcade_present_pass(
    device uchar4* pixels [[buffer(0)]],
    constant PresentParams& params [[buffer(1)]],
    uint gid [[thread_position_in_grid]]
) {
    uint total = params.width * params.height;
    if (gid >= total) {
        return;
    }

    uchar4 px = pixels[gid];
    uint r = uint(px.x);
    uint g = uint(px.y);
    uint b = uint(px.z);

    if (params.enhance != 0u) {
        // Subtle arcade video DAC phosphor gain (+1.17% highlight vibrancy, preserves pure black)
        r = min(255u, (r * 259u) >> 8);
        g = min(255u, (g * 259u) >> 8);
        b = min(255u, (b * 259u) >> 8);
    }

    if (params.scanlines != 0u) {
        uint y = gid / params.width;
        if ((y & 1u) == 1u) {
            r = (r * 194u) >> 8;
            g = (g * 194u) >> 8;
            b = (b * 194u) >> 8;
        }
    }

    pixels[gid] = uchar4(uchar(r), uchar(g), uchar(b), uchar(255u));
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct PresentParams {
    width: u32,
    height: u32,
    scanlines: u32,
    enhance: u32,
}

/// CPU fallback implementation matching the exact integer arithmetic of `arcade_present_pass`.
pub fn cpu_present_pass(fb: &mut [u8], width: usize, height: usize, scanlines: bool, enhance: bool) {
    let total = width.saturating_mul(height);
    let max_bytes = total.saturating_mul(4).min(fb.len());
    for (idx, px) in fb[..max_bytes].chunks_exact_mut(4).enumerate() {
        let mut r = px[0] as u32;
        let mut g = px[1] as u32;
        let mut b = px[2] as u32;

        if enhance {
            r = ((r * 259) >> 8).min(255);
            g = ((g * 259) >> 8).min(255);
            b = ((b * 259) >> 8).min(255);
        }

        if scanlines && width > 0 {
            let y = idx / width;
            if (y & 1) == 1 {
                r = (r * 194) >> 8;
                g = (g * 194) >> 8;
                b = (b * 194) >> 8;
            }
        }

        px[0] = r as u8;
        px[1] = g as u8;
        px[2] = b as u8;
        px[3] = 255;
    }
}

pub struct GpuOffload {
    pub hardware_available: bool,
    pub enabled: bool,
    pub device_name: String,
    pub backend_name: &'static str,
    pub unified_memory: bool,
    pub enhance_dac: bool,
    pub frames_dispatched: u64,
    pub cpu_fallback_frames: u64,
    #[cfg(target_os = "macos")]
    metal: Option<macos_metal::MetalComputeContext>,
}

impl GpuOffload {
    /// Probes for a hardware GPU (Metal on macOS) and automatically activates GPU offload
    /// if available, falling back cleanly to CPU otherwise.
    pub fn new() -> Self {
        #[cfg(target_os = "macos")]
        {
            if let Some(ctx) = macos_metal::MetalComputeContext::init(ARCADE_FB_BYTES) {
                let device_name = ctx.device_name.clone();
                let unified_memory = ctx.unified_memory;
                return Self {
                    hardware_available: true,
                    enabled: true,
                    device_name,
                    backend_name: "Metal",
                    unified_memory,
                    enhance_dac: true,
                    frames_dispatched: 0,
                    cpu_fallback_frames: 0,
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
                    hardware_available: true,
                    enabled: true,
                    device_name,
                    backend_name,
                    unified_memory,
                    enhance_dac: true,
                    frames_dispatched: 0,
                    cpu_fallback_frames: 0,
                };
            }
        }

        Self::new_cpu_fallback()
    }

    /// Creates an explicit CPU-only fallback instance (also useful for testing fallback parity).
    pub fn new_cpu_fallback() -> Self {
        Self {
            hardware_available: false,
            enabled: false,
            device_name: "CPU Software".to_string(),
            backend_name: "CPU",
            unified_memory: false,
            enhance_dac: true,
            frames_dispatched: 0,
            cpu_fallback_frames: 0,
            #[cfg(target_os = "macos")]
            metal: None,
        }
    }

    /// True when a hardware GPU compute pipeline is present and active.
    pub fn is_gpu_active(&self) -> bool {
        self.hardware_available && self.enabled
    }

    /// Human-readable status string for the `[Tab]` Status & Controller panel,
    /// e.g. `"ON (Apple M5 Metal)"` or `"OFF (CPU Fallback)"`.
    pub fn status_label(&self) -> String {
        if self.is_gpu_active() {
            format!("ON ({} {})", self.device_name, self.backend_name)
        } else if self.hardware_available {
            format!("OFF ({} {} — CPU Fallback)", self.device_name, self.backend_name)
        } else {
            "OFF (CPU Software Fallback)".to_string()
        }
    }

    /// Processes the `width x height` RGBA framebuffer on the GPU via `arcade_present_pass`
    /// when active, or via deterministic CPU software fallback when no GPU is active.
    /// Returns `true` if executed on the hardware GPU.
    pub fn process_framebuffer(
        &mut self,
        fb: &mut [u8],
        width: usize,
        height: usize,
        scanlines: bool,
    ) -> bool {
        let required = width.saturating_mul(height).saturating_mul(4);
        if required == 0 || fb.len() < required {
            return false;
        }

        #[cfg(target_os = "macos")]
        if self.is_gpu_active() {
            if let Some(ctx) = self.metal.as_mut() {
                let params = PresentParams {
                    width: width as u32,
                    height: height as u32,
                    scanlines: u32::from(scanlines),
                    enhance: u32::from(self.enhance_dac),
                };
                if ctx.dispatch(&mut fb[..required], params) {
                    self.frames_dispatched += 1;
                    return true;
                }
            }
        }

        #[cfg(not(target_os = "macos"))]
        if self.is_gpu_active() {
            let scanline_mul = if scanlines { 194 } else { 256 };
            let enhance_mul = if self.enhance_dac { 259 } else { 256 };
            if crate::gpu_shared::wgpu_compute::present_rgba(
                &mut fb[..required],
                width,
                height,
                scanline_mul,
                enhance_mul,
            ) {
                self.frames_dispatched += 1;
                return true;
            }
        }

        cpu_present_pass(&mut fb[..required], width, height, scanlines, self.enhance_dac);
        self.cpu_fallback_frames += 1;
        false
    }
}

impl Default for GpuOffload {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "macos")]
mod macos_metal {
    use super::{PresentParams, MSL_ARCADE_PRESENT_SOURCE};
    use std::ffi::{c_void, CStr, CString};
    use std::mem::transmute;
    use std::os::raw::c_char;
    use std::ptr;

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct MTLSize {
        width: usize,
        height: usize,
        depth: usize,
    }

    const MTL_RESOURCE_STORAGE_MODE_SHARED: usize = 0;
    const MTL_COMMAND_BUFFER_STATUS_COMPLETED: usize = 4;

    #[link(name = "Metal", kind = "framework")]
    extern "C" {
        fn MTLCreateSystemDefaultDevice() -> *mut c_void;
    }

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    #[link(name = "objc", kind = "dylib")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }

    // Exact arm64-safe function pointer signatures for objc_msgSend
    type MsgId0 = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    type MsgVoid0 = unsafe extern "C" fn(*mut c_void, *mut c_void);
    type MsgU8_0 = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u8;
    type MsgUsize0 = unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize;
    type MsgResponds = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> u8;
    type MsgCStr = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_char;
    type MsgStrWithUtf8 =
        unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> *mut c_void;
    type MsgNewLib = unsafe extern "C" fn(
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut *mut c_void,
    ) -> *mut c_void;
    type MsgNewFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void;
    type MsgNewPipeline = unsafe extern "C" fn(
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut *mut c_void,
    ) -> *mut c_void;
    type MsgNewBuffer =
        unsafe extern "C" fn(*mut c_void, *mut c_void, usize, usize) -> *mut c_void;
    type MsgSetPipeline = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);
    type MsgSetBuffer =
        unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, usize, usize);
    type MsgDispatch = unsafe extern "C" fn(*mut c_void, *mut c_void, MTLSize, MTLSize);

    pub struct MetalComputeContext {
        pub device_name: String,
        pub unified_memory: bool,
        device: *mut c_void,
        command_queue: *mut c_void,
        library: *mut c_void,
        function: *mut c_void,
        pipeline: *mut c_void,
        pixel_buffer: *mut c_void,
        pixel_buffer_capacity: usize,
        param_buffer: *mut c_void,
        // Cached Objective-C selectors for zero-overhead per-frame dispatch
        sel_new_buffer: *mut c_void,
        sel_contents: *mut c_void,
        sel_command_buffer: *mut c_void,
        sel_compute_encoder: *mut c_void,
        sel_set_pipeline: *mut c_void,
        sel_set_buffer: *mut c_void,
        sel_dispatch_groups: *mut c_void,
        sel_end_encoding: *mut c_void,
        sel_commit: *mut c_void,
        sel_wait_completed: *mut c_void,
        sel_status: *mut c_void,
        sel_release: *mut c_void,
    }

    unsafe impl Send for MetalComputeContext {}

    impl MetalComputeContext {
        pub fn init(initial_bytes: usize) -> Option<Self> {
            unsafe {
                let pool = objc_autoreleasePoolPush();
                let res = Self::init_inner(initial_bytes.max(16));
                objc_autoreleasePoolPop(pool);
                res
            }
        }

        unsafe fn sel(name: &[u8]) -> *mut c_void {
            sel_registerName(name.as_ptr() as *const c_char)
        }

        unsafe fn release_obj(obj: *mut c_void, sel_release: *mut c_void) {
            if !obj.is_null() {
                let msg_release: MsgVoid0 =
                    transmute(objc_msgSend as unsafe extern "C" fn());
                msg_release(obj, sel_release);
            }
        }

        unsafe fn init_inner(initial_bytes: usize) -> Option<Self> {
            let device = MTLCreateSystemDefaultDevice();
            if device.is_null() {
                return None;
            }

            let sel_release = Self::sel(b"release\0");
            let sel_name = Self::sel(b"name\0");
            let sel_utf8 = Self::sel(b"UTF8String\0");
            let sel_responds = Self::sel(b"respondsToSelector:\0");
            let sel_unified = Self::sel(b"hasUnifiedMemory\0");

            let msg_id0: MsgId0 = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_cstr: MsgCStr = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_responds: MsgResponds = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_u8_0: MsgU8_0 = transmute(objc_msgSend as unsafe extern "C" fn());

            let name_ns = msg_id0(device, sel_name);
            let device_name = if !name_ns.is_null() {
                let c_ptr = msg_cstr(name_ns, sel_utf8);
                if !c_ptr.is_null() {
                    CStr::from_ptr(c_ptr).to_string_lossy().into_owned()
                } else {
                    "Apple Metal GPU".to_string()
                }
            } else {
                "Apple Metal GPU".to_string()
            };

            let unified_memory = if msg_responds(device, sel_responds, sel_unified) != 0 {
                msg_u8_0(device, sel_unified) != 0
            } else {
                false
            };

            let sel_new_queue = Self::sel(b"newCommandQueue\0");
            let command_queue = msg_id0(device, sel_new_queue);
            if command_queue.is_null() {
                Self::release_obj(device, sel_release);
                return None;
            }

            let cls_nsstring = objc_getClass(b"NSString\0".as_ptr() as *const c_char);
            if cls_nsstring.is_null() {
                Self::release_obj(command_queue, sel_release);
                Self::release_obj(device, sel_release);
                return None;
            }

            let sel_str_utf8 = Self::sel(b"stringWithUTF8String:\0");
            let msg_str: MsgStrWithUtf8 = transmute(objc_msgSend as unsafe extern "C" fn());

            let src_c = CString::new(MSL_ARCADE_PRESENT_SOURCE).ok()?;
            let src_ns = msg_str(cls_nsstring, sel_str_utf8, src_c.as_ptr());
            if src_ns.is_null() {
                Self::release_obj(command_queue, sel_release);
                Self::release_obj(device, sel_release);
                return None;
            }

            let sel_new_lib = Self::sel(b"newLibraryWithSource:options:error:\0");
            let msg_new_lib: MsgNewLib = transmute(objc_msgSend as unsafe extern "C" fn());
            let mut err: *mut c_void = ptr::null_mut();
            let library = msg_new_lib(device, sel_new_lib, src_ns, ptr::null_mut(), &mut err);
            if library.is_null() {
                Self::release_obj(command_queue, sel_release);
                Self::release_obj(device, sel_release);
                return None;
            }

            let fn_ns = msg_str(
                cls_nsstring,
                sel_str_utf8,
                b"arcade_present_pass\0".as_ptr() as *const c_char,
            );
            let sel_new_fn = Self::sel(b"newFunctionWithName:\0");
            let msg_new_fn: MsgNewFn = transmute(objc_msgSend as unsafe extern "C" fn());
            let function = msg_new_fn(library, sel_new_fn, fn_ns);
            if function.is_null() {
                Self::release_obj(library, sel_release);
                Self::release_obj(command_queue, sel_release);
                Self::release_obj(device, sel_release);
                return None;
            }

            let sel_new_pipe = Self::sel(b"newComputePipelineStateWithFunction:error:\0");
            let msg_new_pipe: MsgNewPipeline = transmute(objc_msgSend as unsafe extern "C" fn());
            let mut pipe_err: *mut c_void = ptr::null_mut();
            let pipeline = msg_new_pipe(device, sel_new_pipe, function, &mut pipe_err);
            if pipeline.is_null() {
                Self::release_obj(function, sel_release);
                Self::release_obj(library, sel_release);
                Self::release_obj(command_queue, sel_release);
                Self::release_obj(device, sel_release);
                return None;
            }

            let sel_new_buffer = Self::sel(b"newBufferWithLength:options:\0");
            let msg_new_buf: MsgNewBuffer = transmute(objc_msgSend as unsafe extern "C" fn());
            let pixel_buffer = msg_new_buf(
                device,
                sel_new_buffer,
                initial_bytes,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            let param_buffer = msg_new_buf(
                device,
                sel_new_buffer,
                std::mem::size_of::<PresentParams>(),
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );

            if pixel_buffer.is_null() || param_buffer.is_null() {
                Self::release_obj(param_buffer, sel_release);
                Self::release_obj(pixel_buffer, sel_release);
                Self::release_obj(pipeline, sel_release);
                Self::release_obj(function, sel_release);
                Self::release_obj(library, sel_release);
                Self::release_obj(command_queue, sel_release);
                Self::release_obj(device, sel_release);
                return None;
            }

            Some(Self {
                device_name,
                unified_memory,
                device,
                command_queue,
                library,
                function,
                pipeline,
                pixel_buffer,
                pixel_buffer_capacity: initial_bytes,
                param_buffer,
                sel_new_buffer,
                sel_contents: Self::sel(b"contents\0"),
                sel_command_buffer: Self::sel(b"commandBuffer\0"),
                sel_compute_encoder: Self::sel(b"computeCommandEncoder\0"),
                sel_set_pipeline: Self::sel(b"setComputePipelineState:\0"),
                sel_set_buffer: Self::sel(b"setBuffer:offset:atIndex:\0"),
                sel_dispatch_groups: Self::sel(b"dispatchThreadgroups:threadsPerThreadgroup:\0"),
                sel_end_encoding: Self::sel(b"endEncoding\0"),
                sel_commit: Self::sel(b"commit\0"),
                sel_wait_completed: Self::sel(b"waitUntilCompleted\0"),
                sel_status: Self::sel(b"status\0"),
                sel_release,
            })
        }

        pub fn dispatch(&mut self, fb: &mut [u8], params: PresentParams) -> bool {
            unsafe {
                let pool = objc_autoreleasePoolPush();
                let ok = self.dispatch_inner(fb, params);
                objc_autoreleasePoolPop(pool);
                ok
            }
        }

        unsafe fn dispatch_inner(&mut self, fb: &mut [u8], params: PresentParams) -> bool {
            let byte_len = fb.len();
            if byte_len > self.pixel_buffer_capacity {
                let msg_new_buf: MsgNewBuffer = transmute(objc_msgSend as unsafe extern "C" fn());
                let new_buf = msg_new_buf(
                    self.device,
                    self.sel_new_buffer,
                    byte_len,
                    MTL_RESOURCE_STORAGE_MODE_SHARED,
                );
                if new_buf.is_null() {
                    return false;
                }
                Self::release_obj(self.pixel_buffer, self.sel_release);
                self.pixel_buffer = new_buf;
                self.pixel_buffer_capacity = byte_len;
            }

            let msg_id0: MsgId0 = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_void0: MsgVoid0 = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_usize0: MsgUsize0 = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_set_pipe: MsgSetPipeline = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_set_buf: MsgSetBuffer = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_dispatch: MsgDispatch = transmute(objc_msgSend as unsafe extern "C" fn());

            let px_ptr = msg_id0(self.pixel_buffer, self.sel_contents) as *mut u8;
            let prm_ptr = msg_id0(self.param_buffer, self.sel_contents) as *mut PresentParams;
            if px_ptr.is_null() || prm_ptr.is_null() {
                return false;
            }

            ptr::copy_nonoverlapping(fb.as_ptr(), px_ptr, byte_len);
            ptr::write(prm_ptr, params);

            let cmd_buf = msg_id0(self.command_queue, self.sel_command_buffer);
            if cmd_buf.is_null() {
                return false;
            }

            let encoder = msg_id0(cmd_buf, self.sel_compute_encoder);
            if encoder.is_null() {
                return false;
            }

            msg_set_pipe(encoder, self.sel_set_pipeline, self.pipeline);
            msg_set_buf(encoder, self.sel_set_buffer, self.pixel_buffer, 0, 0);
            msg_set_buf(encoder, self.sel_set_buffer, self.param_buffer, 0, 1);

            let total_pixels = (params.width as usize).saturating_mul(params.height as usize);
            let group_w = 256usize;
            let num_groups = total_pixels.div_ceil(group_w).max(1);
            let threadgroups = MTLSize {
                width: num_groups,
                height: 1,
                depth: 1,
            };
            let threads_per_group = MTLSize {
                width: group_w,
                height: 1,
                depth: 1,
            };
            msg_dispatch(
                encoder,
                self.sel_dispatch_groups,
                threadgroups,
                threads_per_group,
            );

            msg_void0(encoder, self.sel_end_encoding);
            msg_void0(cmd_buf, self.sel_commit);
            msg_void0(cmd_buf, self.sel_wait_completed);

            let status = msg_usize0(cmd_buf, self.sel_status);
            if status != MTL_COMMAND_BUFFER_STATUS_COMPLETED {
                return false;
            }

            ptr::copy_nonoverlapping(px_ptr, fb.as_mut_ptr(), byte_len);
            true
        }
    }

    impl Drop for MetalComputeContext {
        fn drop(&mut self) {
            unsafe {
                Self::release_obj(self.param_buffer, self.sel_release);
                Self::release_obj(self.pixel_buffer, self.sel_release);
                Self::release_obj(self.pipeline, self.sel_release);
                Self::release_obj(self.function, self.sel_release);
                Self::release_obj(self.library, self.sel_release);
                Self::release_obj(self.command_queue, self.sel_release);
                Self::release_obj(self.device, self.sel_release);
            }
        }
    }
}
