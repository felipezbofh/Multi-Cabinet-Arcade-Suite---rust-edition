#![allow(dead_code, unused_imports, clippy::all)]
//! Hardware GPU detection and Metal compute offload for RGBA framebuffer presentation,
//! with automatic fallback to CPU processing when no supported GPU is available.

/// CPU reference implementation matching the `arcade_present_pass` Metal compute kernel.
pub fn cpu_present_pass(
    src_rgba: &[u8],
    dst_rgba: &mut [u8],
    width: usize,
    height: usize,
    scanlines: bool,
) {
    let total_bytes = width.saturating_mul(height).saturating_mul(4);
    let n = total_bytes.min(src_rgba.len()).min(dst_rgba.len()) & !3;
    let row_stride = width.saturating_mul(4);

    for i in (0..n).step_by(4) {
        let mut r = src_rgba[i] as u32;
        let mut g = src_rgba[i + 1] as u32;
        let mut b = src_rgba[i + 2] as u32;

        if scanlines && row_stride > 0 {
            let row = i / row_stride;
            if (row & 1) == 1 {
                r = (r * 192) >> 8;
                g = (g * 192) >> 8;
                b = (b * 192) >> 8;
            }
        }

        dst_rgba[i] = r as u8;
        dst_rgba[i + 1] = g as u8;
        dst_rgba[i + 2] = b as u8;
        dst_rgba[i + 3] = 255;
    }
}

/// Hardware-accelerated RGBA framebuffer processor with automatic CPU fallback.
pub struct GpuPresenter {
    width: usize,
    height: usize,
    device_name: String,
    backend_name: &'static str,
    unified_memory: bool,
    gpu_frames: u64,
    cpu_frames: u64,
    #[cfg(target_os = "macos")]
    metal: Option<macos_metal::MetalComputeContext>,
    #[cfg(not(target_os = "macos"))]
    wgpu_active: bool,
}

unsafe impl Send for GpuPresenter {}

impl GpuPresenter {
    /// Detects system GPU hardware (Metal on macOS, wgpu DX12/Vulkan on Windows & Linux) and compiles
    /// the presentation compute pipeline, falling back cleanly to CPU mode if no GPU device is available.
    pub fn new(width: usize, height: usize) -> Self {
        #[cfg(target_os = "macos")]
        {
            if let Some(ctx) = macos_metal::MetalComputeContext::new(width, height) {
                let device_name = ctx.device_name.clone();
                let unified_memory = ctx.unified_memory;
                return Self {
                    width,
                    height,
                    device_name,
                    backend_name: "Metal",
                    unified_memory,
                    gpu_frames: 0,
                    cpu_frames: 0,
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
                    gpu_frames: 0,
                    cpu_frames: 0,
                    wgpu_active: true,
                };
            }
        }

        Self::new_cpu_fallback(width, height)
    }

    /// Creates an explicit CPU-fallback presenter without allocating GPU resources.
    pub fn new_cpu_fallback(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            device_name: "CPU Software".to_string(),
            backend_name: "CPU",
            unified_memory: false,
            gpu_frames: 0,
            cpu_frames: 0,
            #[cfg(target_os = "macos")]
            metal: None,
            #[cfg(not(target_os = "macos"))]
            wgpu_active: false,
        }
    }

    /// Returns `true` when hardware GPU compute offload is active.
    pub fn is_active(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            return self.metal.is_some();
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.wgpu_active
        }
    }

    pub fn backend_name(&self) -> &'static str {
        self.backend_name
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn has_unified_memory(&self) -> bool {
        self.unified_memory
    }

    pub fn gpu_frames_processed(&self) -> u64 {
        self.gpu_frames
    }

    pub fn cpu_frames_processed(&self) -> u64 {
        self.cpu_frames
    }

    /// Formatted human-readable status string for the `[Tab]` Machine Status panel.
    pub fn status_label(&self) -> String {
        if self.is_active() {
            format!("ON ({} {})", self.device_name, self.backend_name)
        } else {
            "OFF (CPU Fallback)".to_string()
        }
    }

    /// Processes `src_rgba` into `dst_rgba` using the Metal or wgpu WGSL GPU compute kernel when active,
    /// or CPU fallback otherwise. Returns `true` if processed on the GPU.
    pub fn process_frame(
        &mut self,
        src_rgba: &[u8],
        dst_rgba: &mut [u8],
        scanlines: bool,
    ) -> bool {
        #[cfg(target_os = "macos")]
        {
            if let Some(ref mut ctx) = self.metal {
                if ctx.process_rgba(src_rgba, dst_rgba, self.width, self.height, scanlines) {
                    self.gpu_frames = self.gpu_frames.saturating_add(1);
                    return true;
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        if self.wgpu_active {
            let total_bytes = self.width.saturating_mul(self.height).saturating_mul(4);
            if src_rgba.len() >= total_bytes && dst_rgba.len() >= total_bytes {
                dst_rgba[..total_bytes].copy_from_slice(&src_rgba[..total_bytes]);
                let scanline_mul = if scanlines { 192 } else { 256 };
                if crate::gpu_shared::wgpu_compute::present_rgba(
                    &mut dst_rgba[..total_bytes],
                    self.width,
                    self.height,
                    scanline_mul,
                    256,
                ) {
                    self.gpu_frames = self.gpu_frames.saturating_add(1);
                    return true;
                }
            }
        }

        cpu_present_pass(src_rgba, dst_rgba, self.width, self.height, scanlines);
        self.cpu_frames = self.cpu_frames.saturating_add(1);
        false
    }
}

#[cfg(target_os = "macos")]
mod macos_metal {
    use objc::runtime::{BOOL, NO};
    use std::ffi::{c_void, CStr, CString};
    use std::mem::transmute;
    use std::os::raw::c_char;
    use std::ptr;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTLSize {
        width: usize,
        height: usize,
        depth: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PresentParams {
        width: u32,
        height: u32,
        scanlines: u32,
        total_pixels: u32,
    }

    const MTL_STORAGE_MODE_SHARED: usize = 0;
    const MTL_COMMAND_BUFFER_STATUS_COMPLETED: usize = 4;

    const MSL_KERNEL_SRC: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct PresentParams {
    uint width;
    uint height;
    uint scanlines;
    uint total_pixels;
};

kernel void arcade_present_pass(
    device uchar4 *pixels [[buffer(0)]],
    constant PresentParams &params [[buffer(1)]],
    uint gid [[thread_position_in_grid]]
) {
    if (gid >= params.total_pixels) {
        return;
    }
    uchar4 px = pixels[gid];
    uint r = uint(px.x);
    uint g = uint(px.y);
    uint b = uint(px.z);
    if (params.scanlines != 0u) {
        uint row = gid / params.width;
        if ((row & 1u) == 1u) {
            r = (r * 192u) >> 8u;
            g = (g * 192u) >> 8u;
            b = (b * 192u) >> 8u;
        }
    }
    pixels[gid] = uchar4(uchar(r), uchar(g), uchar(b), uchar(255u));
}
"#;

    #[link(name = "Metal", kind = "framework")]
    extern "C" {
        fn MTLCreateSystemDefaultDevice() -> *mut c_void;
    }

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }

    unsafe fn sel(name: &[u8]) -> *mut c_void {
        sel_registerName(name.as_ptr() as *const c_char)
    }

    unsafe fn cls(name: &[u8]) -> *mut c_void {
        objc_getClass(name.as_ptr() as *const c_char)
    }

    unsafe fn objc_release(obj: *mut c_void) {
        if !obj.is_null() {
            let f: unsafe extern "C" fn(*mut c_void, *mut c_void) =
                transmute(objc_msgSend as unsafe extern "C" fn());
            f(obj, sel(b"release\0"));
        }
    }

    unsafe fn nsstring_from_str(s: &str) -> Option<*mut c_void> {
        let ns_cls = cls(b"NSString\0");
        if ns_cls.is_null() {
            return None;
        }
        let c_str = CString::new(s).ok()?;
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> *mut c_void =
            transmute(objc_msgSend as unsafe extern "C" fn());
        let obj = f(ns_cls, sel(b"stringWithUTF8String:\0"), c_str.as_ptr());
        if obj.is_null() {
            None
        } else {
            Some(obj)
        }
    }

    unsafe fn nsstring_to_rust(ns: *mut c_void) -> String {
        if ns.is_null() {
            return String::new();
        }
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_char =
            transmute(objc_msgSend as unsafe extern "C" fn());
        let utf8 = f(ns, sel(b"UTF8String\0"));
        if utf8.is_null() {
            String::new()
        } else {
            CStr::from_ptr(utf8).to_string_lossy().into_owned()
        }
    }

    pub struct MetalComputeContext {
        device: *mut c_void,
        queue: *mut c_void,
        pipeline: *mut c_void,
        pixel_buf: *mut c_void,
        param_buf: *mut c_void,
        byte_capacity: usize,
        pub device_name: String,
        pub unified_memory: bool,
        // Cached selectors for zero per-frame lookup overhead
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
    }

    impl MetalComputeContext {
        pub fn new(width: usize, height: usize) -> Option<Self> {
            let byte_capacity = width.checked_mul(height)?.checked_mul(4)?;
            if byte_capacity == 0 {
                return None;
            }

            unsafe {
                let pool = objc_autoreleasePoolPush();
                let result = Self::init_inner(byte_capacity);
                objc_autoreleasePoolPop(pool);
                result
            }
        }

        unsafe fn init_inner(byte_capacity: usize) -> Option<Self> {
            let device = MTLCreateSystemDefaultDevice();
            if device.is_null() {
                return None;
            }

            let msg_obj: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_responds: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> BOOL =
                transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_bool: unsafe extern "C" fn(*mut c_void, *mut c_void) -> BOOL =
                transmute(objc_msgSend as unsafe extern "C" fn());

            let name_ns = msg_obj(device, sel(b"name\0"));
            let mut device_name = nsstring_to_rust(name_ns);
            if device_name.is_empty() {
                device_name = "Apple GPU".to_string();
            }

            let sel_unified = sel(b"hasUnifiedMemory\0");
            let unified_memory = if msg_responds(device, sel(b"respondsToSelector:\0"), sel_unified) != NO {
                msg_bool(device, sel_unified) != NO
            } else {
                false
            };

            let Some(src_ns) = nsstring_from_str(MSL_KERNEL_SRC) else {
                objc_release(device);
                return None;
            };

            let msg_new_lib: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut *mut c_void,
            ) -> *mut c_void = transmute(objc_msgSend as unsafe extern "C" fn());

            let mut err: *mut c_void = ptr::null_mut();
            let library = msg_new_lib(
                device,
                sel(b"newLibraryWithSource:options:error:\0"),
                src_ns,
                ptr::null_mut(),
                &mut err,
            );
            if library.is_null() {
                objc_release(device);
                return None;
            }

            let Some(fn_name_ns) = nsstring_from_str("arcade_present_pass") else {
                objc_release(library);
                objc_release(device);
                return None;
            };

            let msg_new_fn: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
            ) -> *mut c_void = transmute(objc_msgSend as unsafe extern "C" fn());
            let kernel_fn = msg_new_fn(library, sel(b"newFunctionWithName:\0"), fn_name_ns);
            if kernel_fn.is_null() {
                objc_release(library);
                objc_release(device);
                return None;
            }

            let msg_new_pipe: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut *mut c_void,
            ) -> *mut c_void = transmute(objc_msgSend as unsafe extern "C" fn());
            let mut pipe_err: *mut c_void = ptr::null_mut();
            let pipeline = msg_new_pipe(
                device,
                sel(b"newComputePipelineStateWithFunction:error:\0"),
                kernel_fn,
                &mut pipe_err,
            );

            objc_release(kernel_fn);
            objc_release(library);

            if pipeline.is_null() {
                objc_release(device);
                return None;
            }

            let queue = msg_obj(device, sel(b"newCommandQueue\0"));
            if queue.is_null() {
                objc_release(pipeline);
                objc_release(device);
                return None;
            }

            let msg_new_buf: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                usize,
                usize,
            ) -> *mut c_void = transmute(objc_msgSend as unsafe extern "C" fn());
            let sel_new_buf = sel(b"newBufferWithLength:options:\0");

            let pixel_buf = msg_new_buf(device, sel_new_buf, byte_capacity, MTL_STORAGE_MODE_SHARED);
            if pixel_buf.is_null() {
                objc_release(queue);
                objc_release(pipeline);
                objc_release(device);
                return None;
            }

            let param_buf = msg_new_buf(
                device,
                sel_new_buf,
                std::mem::size_of::<PresentParams>(),
                MTL_STORAGE_MODE_SHARED,
            );
            if param_buf.is_null() {
                objc_release(pixel_buf);
                objc_release(queue);
                objc_release(pipeline);
                objc_release(device);
                return None;
            }

            Some(Self {
                device,
                queue,
                pipeline,
                pixel_buf,
                param_buf,
                byte_capacity,
                device_name,
                unified_memory,
                sel_contents: sel(b"contents\0"),
                sel_command_buffer: sel(b"commandBuffer\0"),
                sel_compute_encoder: sel(b"computeCommandEncoder\0"),
                sel_set_pipeline: sel(b"setComputePipelineState:\0"),
                sel_set_buffer: sel(b"setBuffer:offset:atIndex:\0"),
                sel_dispatch_groups: sel(b"dispatchThreadgroups:threadsPerThreadgroup:\0"),
                sel_end_encoding: sel(b"endEncoding\0"),
                sel_commit: sel(b"commit\0"),
                sel_wait_completed: sel(b"waitUntilCompleted\0"),
                sel_status: sel(b"status\0"),
            })
        }

        pub fn process_rgba(
            &mut self,
            src_rgba: &[u8],
            dst_rgba: &mut [u8],
            width: usize,
            height: usize,
            scanlines: bool,
        ) -> bool {
            let total_pixels = width.saturating_mul(height);
            let total_bytes = total_pixels.saturating_mul(4);
            if total_bytes == 0
                || total_bytes > self.byte_capacity
                || src_rgba.len() < total_bytes
                || dst_rgba.len() < total_bytes
            {
                return false;
            }

            unsafe {
                let pool = objc_autoreleasePoolPush();
                let ok = self.encode_and_run(src_rgba, dst_rgba, width, height, total_pixels, total_bytes, scanlines);
                objc_autoreleasePoolPop(pool);
                ok
            }
        }

        unsafe fn encode_and_run(
            &mut self,
            src_rgba: &[u8],
            dst_rgba: &mut [u8],
            width: usize,
            height: usize,
            total_pixels: usize,
            total_bytes: usize,
            scanlines: bool,
        ) -> bool {
            let msg_ptr: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_void: unsafe extern "C" fn(*mut c_void, *mut c_void) =
                transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_set_pipe: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) =
                transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_set_buf: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                usize,
                usize,
            ) = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_dispatch: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                MTLSize,
                MTLSize,
            ) = transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_usize: unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize =
                transmute(objc_msgSend as unsafe extern "C" fn());

            let pixel_ptr = msg_ptr(self.pixel_buf, self.sel_contents) as *mut u8;
            let param_ptr = msg_ptr(self.param_buf, self.sel_contents) as *mut PresentParams;
            if pixel_ptr.is_null() || param_ptr.is_null() {
                return false;
            }

            ptr::copy_nonoverlapping(src_rgba.as_ptr(), pixel_ptr, total_bytes);
            ptr::write(
                param_ptr,
                PresentParams {
                    width: width as u32,
                    height: height as u32,
                    scanlines: u32::from(scanlines),
                    total_pixels: total_pixels as u32,
                },
            );

            let cmd_buf = msg_ptr(self.queue, self.sel_command_buffer);
            if cmd_buf.is_null() {
                return false;
            }

            let encoder = msg_ptr(cmd_buf, self.sel_compute_encoder);
            if encoder.is_null() {
                return false;
            }

            msg_set_pipe(encoder, self.sel_set_pipeline, self.pipeline);
            msg_set_buf(encoder, self.sel_set_buffer, self.pixel_buf, 0, 0);
            msg_set_buf(encoder, self.sel_set_buffer, self.param_buf, 0, 1);

            let threads_per_group = 256usize;
            let group_count = (total_pixels + threads_per_group - 1) / threads_per_group;
            msg_dispatch(
                encoder,
                self.sel_dispatch_groups,
                MTLSize {
                    width: group_count,
                    height: 1,
                    depth: 1,
                },
                MTLSize {
                    width: threads_per_group,
                    height: 1,
                    depth: 1,
                },
            );

            msg_void(encoder, self.sel_end_encoding);
            msg_void(cmd_buf, self.sel_commit);
            msg_void(cmd_buf, self.sel_wait_completed);

            if msg_usize(cmd_buf, self.sel_status) != MTL_COMMAND_BUFFER_STATUS_COMPLETED {
                return false;
            }

            ptr::copy_nonoverlapping(pixel_ptr, dst_rgba.as_mut_ptr(), total_bytes);
            true
        }
    }

    impl Drop for MetalComputeContext {
        fn drop(&mut self) {
            unsafe {
                objc_release(self.param_buf);
                objc_release(self.pixel_buf);
                objc_release(self.queue);
                objc_release(self.pipeline);
                objc_release(self.device);
            }
        }
    }
}
