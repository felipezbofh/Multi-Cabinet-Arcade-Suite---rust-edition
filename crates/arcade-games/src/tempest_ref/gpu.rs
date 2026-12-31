#![allow(dead_code, unused_imports, clippy::all)]
//! Hardware GPU detection and Color-Quadrascan phosphor + bloom compute offload.
//!
//! On macOS, automatically binds to the system Metal GPU (`MTLCreateSystemDefaultDevice`),
//! compiles an inline Metal Shading Language (MSL) two-pass Color-Quadrascan compute pipeline
//! (`quadrascan_phosphor_decay` + `quadrascan_bloom_tonemap`), and executes the full-frame
//! RGB phosphor persistence decay, 5-tap/9-tap bloom glow, and incandescent CRT hot-core
//! tonemapping pass directly on the Apple GPU using persistent unified-memory `MTLBuffer`s.
//!
//! Falls back transparently to an identical pure-Rust CPU software pipeline if no GPU is
//! available or if GPU offload is manually disabled.

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct QuadrascanParams {
    width: u32,
    height: u32,
    decay: f32,
    bloom_gain: f32,
}

/// Hardware GPU accelerator for the RGB Color-Quadrascan vector framebuffer pass.
pub struct GpuAccelerator {
    enabled: bool,
    device_name: String,
    backend_name: &'static str,
    unified_memory: bool,
    frames_dispatched: u64,
    #[cfg(target_os = "macos")]
    metal: Option<macos_metal::MetalBackend>,
    #[cfg(not(target_os = "macos"))]
    wgpu_active: bool,
}

impl GpuAccelerator {
    /// Probes for a hardware GPU, compiles the compute pipeline if available,
    /// and pre-allocates shared buffers for `width * height` RGBA pixels.
    pub fn new(width: usize, height: usize) -> Self {
        let byte_len = width.saturating_mul(height).saturating_mul(4).max(64);

        #[cfg(target_os = "macos")]
        {
            if let Some(backend) = macos_metal::MetalBackend::new(byte_len) {
                let device_name = backend.device_name.clone();
                let unified_memory = backend.unified_memory;
                return Self {
                    enabled: true,
                    device_name,
                    backend_name: "Metal",
                    unified_memory,
                    frames_dispatched: 0,
                    metal: Some(backend),
                };
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = byte_len;
            if let Some((device_name, backend_name, unified_memory)) =
                crate::gpu_shared::wgpu_compute::probe_info()
            {
                return Self {
                    enabled: true,
                    device_name,
                    backend_name,
                    unified_memory,
                    frames_dispatched: 0,
                    wgpu_active: true,
                };
            }
        }

        Self {
            enabled: false,
            device_name: "CPU Software Rasterizer".to_string(),
            backend_name: "CPU",
            unified_memory: false,
            frames_dispatched: 0,
            #[cfg(target_os = "macos")]
            metal: None,
            #[cfg(not(target_os = "macos"))]
            wgpu_active: false,
        }
    }

    /// Returns `true` when hardware GPU offload is initialized and enabled.
    pub fn is_active(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.enabled && self.metal.is_some()
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.enabled && self.wgpu_active
        }
    }

    /// Returns `true` if a hardware GPU backend was detected at startup.
    pub fn has_hardware_gpu(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.metal.is_some()
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.wgpu_active
        }
    }

    /// Enables or disables GPU offload at runtime (falling back to CPU when `false`).
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.has_hardware_gpu() {
            self.enabled = enabled;
        } else {
            self.enabled = false;
        }
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn has_unified_memory(&self) -> bool {
        self.unified_memory
    }

    pub fn frames_dispatched(&self) -> u64 {
        self.frames_dispatched
    }

    /// Human-readable status string for the `[Tab]` Status & Controllers panel.
    pub fn status_label(&self) -> String {
        if self.is_active() {
            format!("ON ({} {})", self.device_name, self.backend_name)
        } else if self.has_hardware_gpu() {
            format!("PAUSED -> CPU ({} available)", self.device_name)
        } else {
            "OFF (CPU Fallback)".to_string()
        }
    }

    /// Executes the RGB Color-Quadrascan phosphor decay + 5-tap bloom + RGBA tonemapping pass.
    /// Returns `true` if executed on the hardware GPU, or `false` if handled by the CPU fallback.
    pub fn process_frame(
        &mut self,
        width: usize,
        height: usize,
        beam_rgba: &[u8],
        phosphor_rgba: &mut [u8],
        out_rgba: &mut [u8],
        decay: f32,
        bloom_gain: f32,
    ) -> bool {
        let byte_len = width * height * 4;
        assert_eq!(beam_rgba.len(), byte_len);
        assert_eq!(phosphor_rgba.len(), byte_len);
        assert_eq!(out_rgba.len(), byte_len);

        let params = QuadrascanParams {
            width: width as u32,
            height: height as u32,
            decay: decay.clamp(0.0, 0.96),
            bloom_gain: bloom_gain.clamp(0.0, 2.0),
        };

        #[cfg(target_os = "macos")]
        {
            if self.enabled {
                if let Some(metal) = self.metal.as_mut() {
                    if metal.dispatch(params, beam_rgba, phosphor_rgba, out_rgba) {
                        self.frames_dispatched += 1;
                        return true;
                    }
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        if self.enabled
            && self.wgpu_active
            && crate::gpu_shared::wgpu_compute::process_quadrascan(
                width,
                height,
                params.decay,
                params.bloom_gain,
                beam_rgba,
                phosphor_rgba,
                out_rgba,
            )
        {
            self.frames_dispatched += 1;
            return true;
        }

        cpu_process_frame(params, beam_rgba, phosphor_rgba, out_rgba);
        false
    }
}

/// Pure-Rust software fallback implementing the exact same Color-Quadrascan decay + bloom + tonemap pass.
pub fn cpu_process_frame(
    params: QuadrascanParams,
    beam_rgba: &[u8],
    phosphor_rgba: &mut [u8],
    out_rgba: &mut [u8],
) {
    let w = params.width as usize;
    let h = params.height as usize;
    let pixels = w * h;
    let decay = params.decay;
    let bloom_gain = params.bloom_gain;

    // Pass 1: RGB phosphor persistence decay + fresh beam injection
    for i in 0..pixels {
        let off = i * 4;
        for c in 0..3 {
            let fresh = beam_rgba[off + c] as f32;
            let decayed = phosphor_rgba[off + c] as f32 * decay;
            let next = fresh.max(decayed + fresh * 0.18).clamp(0.0, 255.0);
            phosphor_rgba[off + c] = (next + 0.5) as u8;
        }
        phosphor_rgba[off + 3] = 255;
    }

    // Pass 2: 5-tap + extended cross Color-Quadrascan bloom + hot-core CRT tonemap
    for y in 0..h {
        let y_u1 = y.saturating_sub(1);
        let y_d1 = (y + 1).min(h.saturating_sub(1));
        let y_u2 = y.saturating_sub(2);
        let y_d2 = (y + 2).min(h.saturating_sub(1));

        for x in 0..w {
            let x_l1 = x.saturating_sub(1);
            let x_r1 = (x + 1).min(w.saturating_sub(1));
            let x_l2 = x.saturating_sub(2);
            let x_r2 = (x + 2).min(w.saturating_sub(1));

            let idx = (y * w + x) * 4;
            let il1 = (y * w + x_l1) * 4;
            let ir1 = (y * w + x_r1) * 4;
            let iu1 = (y_u1 * w + x) * 4;
            let id1 = (y_d1 * w + x) * 4;

            let il2 = (y * w + x_l2) * 4;
            let ir2 = (y * w + x_r2) * 4;
            let iu2 = (y_u2 * w + x) * 4;
            let id2 = (y_d2 * w + x) * 4;

            let mut rgb = [0.0f32; 3];
            for c in 0..3 {
                let center = phosphor_rgba[idx + c] as f32;
                let near = phosphor_rgba[il1 + c] as f32
                    + phosphor_rgba[ir1 + c] as f32
                    + phosphor_rgba[iu1 + c] as f32
                    + phosphor_rgba[id1 + c] as f32;
                let far = phosphor_rgba[il2 + c] as f32
                    + phosphor_rgba[ir2 + c] as f32
                    + phosphor_rgba[iu2 + c] as f32
                    + phosphor_rgba[id2 + c] as f32;
                rgb[c] = center + (near * 0.22 + far * 0.09) * bloom_gain;
            }

            let peak = rgb[0].max(rgb[1]).max(rgb[2]);
            if peak > 205.0 {
                let hot = (peak - 205.0) * 0.36;
                rgb[0] += hot;
                rgb[1] += hot;
                rgb[2] += hot;
            }

            out_rgba[idx] = rgb[0].clamp(0.0, 255.0) as u8;
            out_rgba[idx + 1] = rgb[1].clamp(0.0, 255.0) as u8;
            out_rgba[idx + 2] = rgb[2].clamp(0.0, 255.0) as u8;
            out_rgba[idx + 3] = 255;
        }
    }
}

#[cfg(target_os = "macos")]
mod macos_metal {
    use super::QuadrascanParams;
    use objc::runtime::{Class, Object, Sel, BOOL, NO};
    use objc::{sel, sel_impl};
    use std::ffi::{c_void, CStr, CString};
    use std::os::raw::c_char;
    use std::ptr;

    const MTL_RESOURCE_STORAGE_MODE_SHARED: usize = 0;
    const MTL_COMMAND_BUFFER_STATUS_COMPLETED: usize = 4;

    const MSL_QUADRASCAN_SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct QuadrascanParams {
    uint width;
    uint height;
    float decay;
    float bloom_gain;
};

kernel void quadrascan_phosphor_decay(
    device const uchar4* beam [[buffer(0)]],
    device uchar4* phosphor [[buffer(1)]],
    constant QuadrascanParams& p [[buffer(2)]],
    uint2 gid [[thread_position_in_grid]]
) {
    if (gid.x >= p.width || gid.y >= p.height) {
        return;
    }
    uint idx = gid.y * p.width + gid.x;
    float3 fresh = float3(beam[idx].rgb);
    float3 decayed = float3(phosphor[idx].rgb) * p.decay;
    float3 next_rgb = clamp(max(fresh, decayed + fresh * 0.18f), 0.0f, 255.0f);
    phosphor[idx] = uchar4(uchar3(next_rgb + 0.5f), 255);
}

kernel void quadrascan_bloom_tonemap(
    device const uchar4* phosphor [[buffer(0)]],
    device uchar4* out_rgba [[buffer(1)]],
    constant QuadrascanParams& p [[buffer(2)]],
    uint2 gid [[thread_position_in_grid]]
) {
    if (gid.x >= p.width || gid.y >= p.height) {
        return;
    }
    int x = int(gid.x);
    int y = int(gid.y);
    int w = int(p.width);
    int h = int(p.height);

    float3 c  = float3(phosphor[y * w + x].rgb);
    float3 l1 = float3(phosphor[y * w + max(x - 1, 0)].rgb);
    float3 r1 = float3(phosphor[y * w + min(x + 1, w - 1)].rgb);
    float3 u1 = float3(phosphor[max(y - 1, 0) * w + x].rgb);
    float3 d1 = float3(phosphor[min(y + 1, h - 1) * w + x].rgb);

    float3 l2 = float3(phosphor[y * w + max(x - 2, 0)].rgb);
    float3 r2 = float3(phosphor[y * w + min(x + 2, w - 1)].rgb);
    float3 u2 = float3(phosphor[max(y - 2, 0) * w + x].rgb);
    float3 d2 = float3(phosphor[min(y + 2, h - 1) * w + x].rgb);

    float3 bloom = ((l1 + r1 + u1 + d1) * 0.22f + (l2 + r2 + u2 + d2) * 0.09f) * p.bloom_gain;
    float3 rgb = c + bloom;

    float peak = max(rgb.r, max(rgb.g, rgb.b));
    if (peak > 205.0f) {
        float hot = (peak - 205.0f) * 0.36f;
        rgb += float3(hot);
    }

    uchar3 out_c = uchar3(clamp(rgb, 0.0f, 255.0f));
    out_rgba[y * w + x] = uchar4(out_c, 255);
}
"#;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTLSize {
        width: usize,
        height: usize,
        depth: usize,
    }

    #[link(name = "Metal", kind = "framework")]
    extern "C" {
        fn MTLCreateSystemDefaultDevice() -> *mut Object;
    }

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    #[link(name = "objc", kind = "dylib")]
    extern "C" {
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }

    // Explicit arm64-safe Objective-C message send function pointer signatures
    type FnIdNoArgs = unsafe extern "C" fn(*mut Object, Sel) -> *mut Object;
    type FnPtrNoArgs = unsafe extern "C" fn(*mut Object, Sel) -> *mut c_void;
    type FnCStrNoArgs = unsafe extern "C" fn(*mut Object, Sel) -> *const c_char;
    type FnBoolNoArgs = unsafe extern "C" fn(*mut Object, Sel) -> BOOL;
    type FnBoolSel = unsafe extern "C" fn(*mut Object, Sel, Sel) -> BOOL;
    type FnUsizeNoArgs = unsafe extern "C" fn(*mut Object, Sel) -> usize;
    type FnVoidNoArgs = unsafe extern "C" fn(*mut Object, Sel);
    type FnClassCStrToId = unsafe extern "C" fn(*const Class, Sel, *const c_char) -> *mut Object;
    type FnNewLibrary =
        unsafe extern "C" fn(*mut Object, Sel, *mut Object, *mut Object, *mut *mut Object) -> *mut Object;
    type FnNewFunc = unsafe extern "C" fn(*mut Object, Sel, *mut Object) -> *mut Object;
    type FnNewPipeline =
        unsafe extern "C" fn(*mut Object, Sel, *mut Object, *mut *mut Object) -> *mut Object;
    type FnNewBuffer = unsafe extern "C" fn(*mut Object, Sel, usize, usize) -> *mut Object;
    type FnSetPipeline = unsafe extern "C" fn(*mut Object, Sel, *mut Object);
    type FnSetBuffer = unsafe extern "C" fn(*mut Object, Sel, *mut Object, usize, usize);
    type FnSetBytes = unsafe extern "C" fn(*mut Object, Sel, *const c_void, usize, usize);
    type FnDispatchGroups = unsafe extern "C" fn(*mut Object, Sel, MTLSize, MTLSize);

    #[link(name = "objc", kind = "dylib")]
    extern "C" {
        fn objc_msgSend();
    }

    #[inline]
    unsafe fn msg_ptr() -> *const () {
        objc_msgSend as *const ()
    }

    #[inline]
    unsafe fn release_obj(obj: *mut Object) {
        if !obj.is_null() {
            let send: FnVoidNoArgs = std::mem::transmute(msg_ptr());
            send(obj, sel!(release));
        }
    }

    #[inline]
    unsafe fn make_nsstring(s: &str) -> Option<*mut Object> {
        let cls = Class::get("NSString")?;
        let cstr = CString::new(s).ok()?;
        let send: FnClassCStrToId = std::mem::transmute(msg_ptr());
        let ns = send(cls as *const Class, sel!(stringWithUTF8String:), cstr.as_ptr());
        if ns.is_null() { None } else { Some(ns) }
    }

    #[inline]
    unsafe fn read_nsstring(ns: *mut Object) -> String {
        if ns.is_null() {
            return String::new();
        }
        let send: FnCStrNoArgs = std::mem::transmute(msg_ptr());
        let cptr = send(ns, sel!(UTF8String));
        if cptr.is_null() {
            String::new()
        } else {
            CStr::from_ptr(cptr).to_string_lossy().into_owned()
        }
    }

    pub struct MetalBackend {
        pub device_name: String,
        pub unified_memory: bool,
        device: *mut Object,
        command_queue: *mut Object,
        decay_pipeline: *mut Object,
        bloom_pipeline: *mut Object,
        beam_buf: *mut Object,
        phosphor_buf: *mut Object,
        out_buf: *mut Object,
        buf_capacity: usize,
    }

    unsafe impl Send for MetalBackend {}

    impl MetalBackend {
        pub fn new(initial_bytes: usize) -> Option<Self> {
            unsafe {
                let pool = objc_autoreleasePoolPush();
                let res = Self::init_inner(initial_bytes);
                objc_autoreleasePoolPop(pool);
                res
            }
        }

        unsafe fn init_inner(initial_bytes: usize) -> Option<Self> {
            let device = MTLCreateSystemDefaultDevice();
            if device.is_null() {
                return None;
            }

            let send_id: FnIdNoArgs = std::mem::transmute(msg_ptr());
            let send_bool: FnBoolNoArgs = std::mem::transmute(msg_ptr());
            let send_responds: FnBoolSel = std::mem::transmute(msg_ptr());
            let send_new_lib: FnNewLibrary = std::mem::transmute(msg_ptr());
            let send_new_fn: FnNewFunc = std::mem::transmute(msg_ptr());
            let send_new_pipe: FnNewPipeline = std::mem::transmute(msg_ptr());
            let send_new_buf: FnNewBuffer = std::mem::transmute(msg_ptr());

            let name_ns = send_id(device, sel!(name));
            let mut device_name = read_nsstring(name_ns);
            if device_name.is_empty() {
                device_name = "Apple Metal GPU".to_string();
            }

            let unified_memory = if send_responds(device, sel!(respondsToSelector:), sel!(hasUnifiedMemory)) != NO {
                send_bool(device, sel!(hasUnifiedMemory)) != NO
            } else {
                false
            };

            let command_queue = send_id(device, sel!(newCommandQueue));
            if command_queue.is_null() {
                release_obj(device);
                return None;
            }

            let Some(src_ns) = make_nsstring(MSL_QUADRASCAN_SOURCE) else {
                release_obj(command_queue);
                release_obj(device);
                return None;
            };

            let mut err: *mut Object = ptr::null_mut();
            let library = send_new_lib(
                device,
                sel!(newLibraryWithSource:options:error:),
                src_ns,
                ptr::null_mut(),
                &mut err,
            );
            if library.is_null() {
                release_obj(command_queue);
                release_obj(device);
                return None;
            }

            let fn1_ns = make_nsstring("quadrascan_phosphor_decay");
            let fn2_ns = make_nsstring("quadrascan_bloom_tonemap");
            let (Some(fn1_ns), Some(fn2_ns)) = (fn1_ns, fn2_ns) else {
                release_obj(library);
                release_obj(command_queue);
                release_obj(device);
                return None;
            };

            let func_decay = send_new_fn(library, sel!(newFunctionWithName:), fn1_ns);
            let func_bloom = send_new_fn(library, sel!(newFunctionWithName:), fn2_ns);
            release_obj(library);

            if func_decay.is_null() || func_bloom.is_null() {
                release_obj(func_decay);
                release_obj(func_bloom);
                release_obj(command_queue);
                release_obj(device);
                return None;
            }

            let mut err1: *mut Object = ptr::null_mut();
            let decay_pipeline = send_new_pipe(
                device,
                sel!(newComputePipelineStateWithFunction:error:),
                func_decay,
                &mut err1,
            );
            let mut err2: *mut Object = ptr::null_mut();
            let bloom_pipeline = send_new_pipe(
                device,
                sel!(newComputePipelineStateWithFunction:error:),
                func_bloom,
                &mut err2,
            );
            release_obj(func_decay);
            release_obj(func_bloom);

            if decay_pipeline.is_null() || bloom_pipeline.is_null() {
                release_obj(decay_pipeline);
                release_obj(bloom_pipeline);
                release_obj(command_queue);
                release_obj(device);
                return None;
            }

            let cap = initial_bytes.max(64);
            let beam_buf = send_new_buf(
                device,
                sel!(newBufferWithLength:options:),
                cap,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            let phosphor_buf = send_new_buf(
                device,
                sel!(newBufferWithLength:options:),
                cap,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            let out_buf = send_new_buf(
                device,
                sel!(newBufferWithLength:options:),
                cap,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );

            if beam_buf.is_null() || phosphor_buf.is_null() || out_buf.is_null() {
                release_obj(beam_buf);
                release_obj(phosphor_buf);
                release_obj(out_buf);
                release_obj(decay_pipeline);
                release_obj(bloom_pipeline);
                release_obj(command_queue);
                release_obj(device);
                return None;
            }

            Some(Self {
                device_name,
                unified_memory,
                device,
                command_queue,
                decay_pipeline,
                bloom_pipeline,
                beam_buf,
                phosphor_buf,
                out_buf,
                buf_capacity: cap,
            })
        }

        unsafe fn ensure_capacity(&mut self, needed: usize) -> bool {
            if needed <= self.buf_capacity {
                return true;
            }
            let send_new_buf: FnNewBuffer = std::mem::transmute(msg_ptr());
            let new_beam = send_new_buf(
                self.device,
                sel!(newBufferWithLength:options:),
                needed,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            let new_phosphor = send_new_buf(
                self.device,
                sel!(newBufferWithLength:options:),
                needed,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            let new_out = send_new_buf(
                self.device,
                sel!(newBufferWithLength:options:),
                needed,
                MTL_RESOURCE_STORAGE_MODE_SHARED,
            );
            if new_beam.is_null() || new_phosphor.is_null() || new_out.is_null() {
                release_obj(new_beam);
                release_obj(new_phosphor);
                release_obj(new_out);
                return false;
            }
            release_obj(self.beam_buf);
            release_obj(self.phosphor_buf);
            release_obj(self.out_buf);
            self.beam_buf = new_beam;
            self.phosphor_buf = new_phosphor;
            self.out_buf = new_out;
            self.buf_capacity = needed;
            true
        }

        pub fn dispatch(
            &mut self,
            params: QuadrascanParams,
            beam_rgba: &[u8],
            phosphor_rgba: &mut [u8],
            out_rgba: &mut [u8],
        ) -> bool {
            unsafe {
                let pool = objc_autoreleasePoolPush();
                let ok = self.dispatch_inner(params, beam_rgba, phosphor_rgba, out_rgba);
                objc_autoreleasePoolPop(pool);
                ok
            }
        }

        unsafe fn dispatch_inner(
            &mut self,
            params: QuadrascanParams,
            beam_rgba: &[u8],
            phosphor_rgba: &mut [u8],
            out_rgba: &mut [u8],
        ) -> bool {
            let byte_len = beam_rgba.len();
            if byte_len == 0 || !self.ensure_capacity(byte_len) {
                return false;
            }

            let send_id: FnIdNoArgs = std::mem::transmute(msg_ptr());
            let send_ptr: FnPtrNoArgs = std::mem::transmute(msg_ptr());
            let send_void: FnVoidNoArgs = std::mem::transmute(msg_ptr());
            let send_usize: FnUsizeNoArgs = std::mem::transmute(msg_ptr());
            let send_set_pipe: FnSetPipeline = std::mem::transmute(msg_ptr());
            let send_set_buf: FnSetBuffer = std::mem::transmute(msg_ptr());
            let send_set_bytes: FnSetBytes = std::mem::transmute(msg_ptr());
            let send_dispatch: FnDispatchGroups = std::mem::transmute(msg_ptr());

            let beam_ptr = send_ptr(self.beam_buf, sel!(contents)) as *mut u8;
            let phos_ptr = send_ptr(self.phosphor_buf, sel!(contents)) as *mut u8;
            let out_ptr = send_ptr(self.out_buf, sel!(contents)) as *const u8;
            if beam_ptr.is_null() || phos_ptr.is_null() || out_ptr.is_null() {
                return false;
            }

            ptr::copy_nonoverlapping(beam_rgba.as_ptr(), beam_ptr, byte_len);
            ptr::copy_nonoverlapping(phosphor_rgba.as_ptr(), phos_ptr, byte_len);

            let cmd_buf = send_id(self.command_queue, sel!(commandBuffer));
            if cmd_buf.is_null() {
                return false;
            }
            let encoder = send_id(cmd_buf, sel!(computeCommandEncoder));
            if encoder.is_null() {
                return false;
            }

            let threads = MTLSize {
                width: 16,
                height: 16,
                depth: 1,
            };
            let groups = MTLSize {
                width: (params.width as usize).div_ceil(16),
                height: (params.height as usize).div_ceil(16),
                depth: 1,
            };

            // Pass 1: Phosphor persistence decay + fresh vector beam injection
            send_set_pipe(encoder, sel!(setComputePipelineState:), self.decay_pipeline);
            send_set_buf(encoder, sel!(setBuffer:offset:atIndex:), self.beam_buf, 0, 0);
            send_set_buf(encoder, sel!(setBuffer:offset:atIndex:), self.phosphor_buf, 0, 1);
            send_set_bytes(
                encoder,
                sel!(setBytes:length:atIndex:),
                (&raw const params).cast(),
                std::mem::size_of::<QuadrascanParams>(),
                2,
            );
            send_dispatch(
                encoder,
                sel!(dispatchThreadgroups:threadsPerThreadgroup:),
                groups,
                threads,
            );

            // Pass 2: 5-tap + extended cross Color-Quadrascan bloom + hot-core CRT tonemap
            send_set_pipe(encoder, sel!(setComputePipelineState:), self.bloom_pipeline);
            send_set_buf(encoder, sel!(setBuffer:offset:atIndex:), self.phosphor_buf, 0, 0);
            send_set_buf(encoder, sel!(setBuffer:offset:atIndex:), self.out_buf, 0, 1);
            send_set_bytes(
                encoder,
                sel!(setBytes:length:atIndex:),
                (&raw const params).cast(),
                std::mem::size_of::<QuadrascanParams>(),
                2,
            );
            send_dispatch(
                encoder,
                sel!(dispatchThreadgroups:threadsPerThreadgroup:),
                groups,
                threads,
            );

            send_void(encoder, sel!(endEncoding));
            send_void(cmd_buf, sel!(commit));
            send_void(cmd_buf, sel!(waitUntilCompleted));

            let status = send_usize(cmd_buf, sel!(status));
            if status != MTL_COMMAND_BUFFER_STATUS_COMPLETED {
                return false;
            }

            ptr::copy_nonoverlapping(phos_ptr as *const u8, phosphor_rgba.as_mut_ptr(), byte_len);
            ptr::copy_nonoverlapping(out_ptr, out_rgba.as_mut_ptr(), byte_len);
            true
        }
    }

    impl Drop for MetalBackend {
        fn drop(&mut self) {
            unsafe {
                release_obj(self.out_buf);
                release_obj(self.phosphor_buf);
                release_obj(self.beam_buf);
                release_obj(self.bloom_pipeline);
                release_obj(self.decay_pipeline);
                release_obj(self.command_queue);
                release_obj(self.device);
            }
        }
    }
}
