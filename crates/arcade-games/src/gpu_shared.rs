//! Shared hardware GPU detection and cross-platform compute offload across all 16 arcade cabinets:
//! - **macOS**: Native Apple Metal compute shaders (`MTLCreateSystemDefaultDevice` + inline MSL)
//!   with zero-copy unified-memory buffers.
//! - **Windows & Linux**: Native `wgpu` WGSL `@compute` pipelines over **DirectX 12**, **Vulkan**,
//!   or **OpenGL ES**, compiled once per process and shared across all 16 cabinets.
//! - **Fallback**: Automatic deterministic CPU software fallback when running headless or when
//!   only a software rasterizer (`DeviceType::Cpu` / `llvmpipe` / WARP) is available.

#![allow(dead_code)]


#[cfg(target_os = "macos")]
use std::ffi::{c_char, c_void, CStr, CString};
#[cfg(target_os = "macos")]
use std::ptr;
use std::sync::{Mutex, OnceLock};

#[cfg(target_os = "macos")]
#[link(name = "Metal", kind = "framework")]
#[link(name = "Foundation", kind = "framework")]
#[link(name = "objc", kind = "dylib")]
extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut c_void;
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Copy, Clone)]
struct MTLSize {
    width: usize,
    height: usize,
    depth: usize,
}

#[cfg(target_os = "macos")]
const MSL_SHADERS: &str = r#"
#include <metal_stdlib>
using namespace metal;

kernel void arcade_present_pass(
    device uchar4* fb [[buffer(0)]],
    constant uint4& params [[buffer(1)]],
    uint gid [[thread_position_in_grid]]
) {
    uint width = params.x;
    uint height = params.y;
    uint scanlines = params.z;
    uint total = width * height;
    if (gid >= total) return;

    uchar4 px = fb[gid];
    if (scanlines != 0u && ((gid / max(width, 1u)) & 1u) == 1u) {
        px.r = uchar((uint(px.r) * 196u) >> 8);
        px.g = uchar((uint(px.g) * 196u) >> 8);
        px.b = uchar((uint(px.b) * 196u) >> 8);
    }
    px.a = 255;
    fb[gid] = px;
}

kernel void vector_phosphor_decay_pass(
    device uchar* phosphor [[buffer(0)]],
    constant uint2& params [[buffer(1)]],
    uint gid [[thread_position_in_grid]]
) {
    uint total = params.x;
    if (gid >= total) return;
    uint decay = params.y;
    if (decay == 0u) {
        phosphor[gid] = 0;
    } else {
        uint v = (uint(phosphor[gid]) * decay) >> 8;
        phosphor[gid] = uchar(v);
    }
}

kernel void vector_phosphor_tonemap_pass(
    device const uchar* phosphor [[buffer(0)]],
    device uchar4* fb [[buffer(1)]],
    constant uint2& dims [[buffer(2)]],
    uint gid [[thread_position_in_grid]]
) {
    uint total = dims.x * dims.y;
    if (gid >= total) return;
    uint v = uint(phosphor[gid]);
    if (v == 0u) {
        fb[gid] = uchar4(0, 0, 0, 255);
    } else {
        uint r = min(255u, (v * 225u) >> 8);
        uint g = min(255u, (v * 246u) >> 8);
        fb[gid] = uchar4(uchar(r), uchar(g), uchar(v), 255);
    }
}
"#;

#[cfg(target_os = "macos")]
fn sel(name: &str) -> *mut c_void {
    let c = CString::new(name).unwrap();
    unsafe { sel_registerName(c.as_ptr()) }
}

#[cfg(target_os = "macos")]
struct SharedMetalEngine {
    device_name: String,
    unified_memory: bool,
    device: *mut c_void,
    queue: *mut c_void,
    present_pso: *mut c_void,
    decay_pso: *mut c_void,
    tonemap_pso: *mut c_void,
    fb_buffer: *mut c_void,
    fb_capacity: usize,
    phosphor_buffer: *mut c_void,
    phosphor_capacity: usize,
}

#[cfg(target_os = "macos")]
unsafe impl Send for SharedMetalEngine {}

#[cfg(target_os = "macos")]
static SHARED_METAL: OnceLock<Option<Mutex<SharedMetalEngine>>> = OnceLock::new();

#[cfg(target_os = "macos")]
fn get_shared_metal() -> Option<&'static Mutex<SharedMetalEngine>> {
    SHARED_METAL
        .get_or_init(|| unsafe {
            let pool = objc_autoreleasePoolPush();
            let dev = MTLCreateSystemDefaultDevice();
            if dev.is_null() {
                objc_autoreleasePoolPop(pool);
                return None;
            }

            let msg_obj: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let msg_cstr: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_char =
                std::mem::transmute(objc_msgSend as *const ());
            let msg_bool: unsafe extern "C" fn(*mut c_void, *mut c_void) -> bool =
                std::mem::transmute(objc_msgSend as *const ());
            let msg_release: unsafe extern "C" fn(*mut c_void, *mut c_void) =
                std::mem::transmute(objc_msgSend as *const ());

            let ns_name = msg_obj(dev, sel("name"));
            let name = if !ns_name.is_null() {
                let c_ptr = msg_cstr(ns_name, sel("UTF8String"));
                if !c_ptr.is_null() {
                    CStr::from_ptr(c_ptr).to_string_lossy().into_owned()
                } else {
                    "Apple GPU".to_string()
                }
            } else {
                "Apple GPU".to_string()
            };
            let unified = msg_bool(dev, sel("hasUnifiedMemory"));

            let queue = msg_obj(dev, sel("newCommandQueue"));
            if queue.is_null() {
                msg_release(dev, sel("release"));
                objc_autoreleasePoolPop(pool);
                return None;
            }

            let ns_str_cls = objc_getClass(b"NSString\0".as_ptr() as *const c_char);
            let msg_str: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *const c_char,
            ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
            let c_src = CString::new(MSL_SHADERS).ok()?;
            let ns_src = msg_str(ns_str_cls, sel("stringWithUTF8String:"), c_src.as_ptr());

            let msg_lib: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut *mut c_void,
            ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
            let mut err: *mut c_void = ptr::null_mut();
            let lib = msg_lib(
                dev,
                sel("newLibraryWithSource:options:error:"),
                ns_src,
                ptr::null_mut(),
                &mut err,
            );
            if lib.is_null() {
                msg_release(queue, sel("release"));
                msg_release(dev, sel("release"));
                objc_autoreleasePoolPop(pool);
                return None;
            }

            let compile_fn = |fn_name: &str| -> *mut c_void {
                let c_fn = CString::new(fn_name).unwrap();
                let ns_fn = msg_str(ns_str_cls, sel("stringWithUTF8String:"), c_fn.as_ptr());
                let msg_fn: unsafe extern "C" fn(
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
                let func = msg_fn(lib, sel("newFunctionWithName:"), ns_fn);
                if func.is_null() {
                    return ptr::null_mut();
                }
                let msg_pso: unsafe extern "C" fn(
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                    *mut *mut c_void,
                ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
                let mut p_err: *mut c_void = ptr::null_mut();
                let pso = msg_pso(
                    dev,
                    sel("newComputePipelineStateWithFunction:error:"),
                    func,
                    &mut p_err,
                );
                msg_release(func, sel("release"));
                pso
            };

            let present_pso = compile_fn("arcade_present_pass");
            let decay_pso = compile_fn("vector_phosphor_decay_pass");
            let tonemap_pso = compile_fn("vector_phosphor_tonemap_pass");
            msg_release(lib, sel("release"));

            if present_pso.is_null() || decay_pso.is_null() || tonemap_pso.is_null() {
                for p in [present_pso, decay_pso, tonemap_pso, queue, dev] {
                    if !p.is_null() {
                        msg_release(p, sel("release"));
                    }
                }
                objc_autoreleasePoolPop(pool);
                return None;
            }

            objc_autoreleasePoolPop(pool);
            Some(Mutex::new(SharedMetalEngine {
                device_name: name,
                unified_memory: unified,
                device: dev,
                queue,
                present_pso,
                decay_pso,
                tonemap_pso,
                fb_buffer: ptr::null_mut(),
                fb_capacity: 0,
                phosphor_buffer: ptr::null_mut(),
                phosphor_capacity: 0,
            }))
        })
        .as_ref()
}

// ============================================================================
// Cross-platform wgpu WGSL Compute Backend (Windows DX12 / Linux Vulkan / GL)
// ============================================================================
#[cfg(not(target_os = "macos"))]
pub mod wgpu_compute {
    use std::sync::{mpsc, Mutex, OnceLock};

    const WGSL_SHADERS: &str = r#"
struct U32x4 {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
}

struct QuadrascanUniforms {
    width: u32,
    height: u32,
    decay: f32,
    bloom_gain: f32,
}

@group(0) @binding(0) var<storage, read_write> rw_buf0: array<u32>;
@group(0) @binding(1) var<uniform> u_params: U32x4;

@compute @workgroup_size(256, 1, 1)
fn arcade_present_pass(@builtin(global_invocation_id) gid: vec3<u32>) {
    let width = u_params.a;
    let height = u_params.b;
    let scanline_mul = u_params.c;
    let enhance_mul = u_params.d;
    let total = width * height;
    let idx = gid.x;
    if (idx >= total) {
        return;
    }
    let px = rw_buf0[idx];
    var r = px & 0xFFu;
    var g = (px >> 8u) & 0xFFu;
    var b = (px >> 16u) & 0xFFu;

    if (enhance_mul != 256u) {
        r = min(255u, (r * enhance_mul) >> 8u);
        g = min(255u, (g * enhance_mul) >> 8u);
        b = min(255u, (b * enhance_mul) >> 8u);
    }
    if (scanline_mul != 256u && width > 0u) {
        let row = idx / width;
        if ((row & 1u) == 1u) {
            r = (r * scanline_mul) >> 8u;
            g = (g * scanline_mul) >> 8u;
            b = (b * scanline_mul) >> 8u;
        }
    }
    rw_buf0[idx] = r | (g << 8u) | (b << 16u) | 0xFF000000u;
}

@compute @workgroup_size(256, 1, 1)
fn vector_phosphor_decay_pass(@builtin(global_invocation_id) gid: vec3<u32>) {
    let word_count = u_params.a;
    let decay = u_params.b;
    let idx = gid.x;
    if (idx >= word_count) {
        return;
    }
    if (decay == 0u) {
        rw_buf0[idx] = 0u;
        return;
    }
    let w = rw_buf0[idx];
    let b0 = (((w & 0xFFu) * decay) >> 8u) & 0xFFu;
    let b1 = ((((w >> 8u) & 0xFFu) * decay) >> 8u) & 0xFFu;
    let b2 = ((((w >> 16u) & 0xFFu) * decay) >> 8u) & 0xFFu;
    let b3 = ((((w >> 24u) & 0xFFu) * decay) >> 8u) & 0xFFu;
    rw_buf0[idx] = b0 | (b1 << 8u) | (b2 << 16u) | (b3 << 24u);
}

@group(0) @binding(0) var<storage, read> ro_phosphor: array<u32>;
@group(0) @binding(1) var<storage, read_write> rw_fb: array<u32>;
@group(0) @binding(2) var<uniform> tm_params: U32x4;

fn p4_rgba(v: u32) -> u32 {
    if (v == 0u) {
        return 0xFF000000u;
    }
    let r = min(255u, (v * 225u) >> 8u);
    let g = min(255u, (v * 246u) >> 8u);
    return r | (g << 8u) | (v << 16u) | 0xFF000000u;
}

@compute @workgroup_size(256, 1, 1)
fn vector_phosphor_tonemap_pass(@builtin(global_invocation_id) gid: vec3<u32>) {
    let total_pixels = tm_params.a * tm_params.b;
    let word_idx = gid.x;
    let base_px = word_idx * 4u;
    if (base_px >= total_pixels) {
        return;
    }
    let packed = ro_phosphor[word_idx];
    rw_fb[base_px] = p4_rgba(packed & 0xFFu);
    if (base_px + 1u < total_pixels) {
        rw_fb[base_px + 1u] = p4_rgba((packed >> 8u) & 0xFFu);
    }
    if (base_px + 2u < total_pixels) {
        rw_fb[base_px + 2u] = p4_rgba((packed >> 16u) & 0xFFu);
    }
    if (base_px + 3u < total_pixels) {
        rw_fb[base_px + 3u] = p4_rgba((packed >> 24u) & 0xFFu);
    }
}

@group(0) @binding(0) var<storage, read> q_beam: array<u32>;
@group(0) @binding(1) var<storage, read_write> q_phosphor: array<u32>;
@group(0) @binding(2) var<uniform> q_params: QuadrascanUniforms;

fn unpack_rgb(px: u32) -> vec3<f32> {
    return vec3<f32>(
        f32(px & 0xFFu),
        f32((px >> 8u) & 0xFFu),
        f32((px >> 16u) & 0xFFu),
    );
}

fn pack_rgba_f32(rgb: vec3<f32>) -> u32 {
    let c = clamp(rgb, vec3<f32>(0.0), vec3<f32>(255.0));
    let r = u32(c.x);
    let g = u32(c.y);
    let b = u32(c.z);
    return r | (g << 8u) | (b << 16u) | 0xFF000000u;
}

@compute @workgroup_size(16, 16, 1)
fn quadrascan_phosphor_decay(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= q_params.width || gid.y >= q_params.height) {
        return;
    }
    let idx = gid.y * q_params.width + gid.x;
    let fresh = unpack_rgb(q_beam[idx]);
    let decayed = unpack_rgb(q_phosphor[idx]) * q_params.decay;
    let next_rgb = clamp(max(fresh, decayed + fresh * 0.18), vec3<f32>(0.0), vec3<f32>(255.0));
    q_phosphor[idx] = pack_rgba_f32(next_rgb + vec3<f32>(0.5));
}

@group(0) @binding(0) var<storage, read> qb_phosphor: array<u32>;
@group(0) @binding(1) var<storage, read_write> qb_out: array<u32>;
@group(0) @binding(2) var<uniform> qb_params: QuadrascanUniforms;

@compute @workgroup_size(16, 16, 1)
fn quadrascan_bloom_tonemap(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= qb_params.width || gid.y >= qb_params.height) {
        return;
    }
    let w = i32(qb_params.width);
    let h = i32(qb_params.height);
    let x = i32(gid.x);
    let y = i32(gid.y);

    let c = unpack_rgb(qb_phosphor[u32(y * w + x)]);
    let l1 = unpack_rgb(qb_phosphor[u32(y * w + max(x - 1, 0))]);
    let r1 = unpack_rgb(qb_phosphor[u32(y * w + min(x + 1, w - 1))]);
    let u1 = unpack_rgb(qb_phosphor[u32(max(y - 1, 0) * w + x)]);
    let d1 = unpack_rgb(qb_phosphor[u32(min(y + 1, h - 1) * w + x)]);

    let l2 = unpack_rgb(qb_phosphor[u32(y * w + max(x - 2, 0))]);
    let r2 = unpack_rgb(qb_phosphor[u32(y * w + min(x + 2, w - 1))]);
    let u2 = unpack_rgb(qb_phosphor[u32(max(y - 2, 0) * w + x)]);
    let d2 = unpack_rgb(qb_phosphor[u32(min(y + 2, h - 1) * w + x)]);

    let bloom = ((l1 + r1 + u1 + d1) * 0.22 + (l2 + r2 + u2 + d2) * 0.09) * qb_params.bloom_gain;
    var rgb = c + bloom;
    let peak = max(rgb.x, max(rgb.y, rgb.z));
    if (peak > 205.0) {
        let hot = (peak - 205.0) * 0.36;
        rgb = rgb + vec3<f32>(hot);
    }
    qb_out[u32(y * w + x)] = pack_rgba_f32(rgb);
}

@group(0) @binding(0) var<storage, read> a_beam: array<u32>;
@group(0) @binding(1) var<storage, read_write> a_phosphor: array<u32>;
@group(0) @binding(2) var<uniform> a_params: U32x4;

@compute @workgroup_size(16, 16, 1)
fn amplifone_decay_accum(@builtin(global_invocation_id) gid: vec3<u32>) {
    let width = a_params.a;
    let height = a_params.b;
    let decay_mul = a_params.c;
    if (gid.x >= width || gid.y >= height) {
        return;
    }
    let idx = gid.y * width + gid.x;
    let prev = a_phosphor[idx];
    let cur = a_beam[idx];
    let pr = min(255u, (((prev & 0xFFu) * decay_mul) >> 8u) + (cur & 0xFFu));
    let pg = min(255u, ((((prev >> 8u) & 0xFFu) * decay_mul) >> 8u) + ((cur >> 8u) & 0xFFu));
    let pb = min(255u, ((((prev >> 16u) & 0xFFu) * decay_mul) >> 8u) + ((cur >> 16u) & 0xFFu));
    a_phosphor[idx] = pr | (pg << 8u) | (pb << 16u) | 0xFF000000u;
}

@group(0) @binding(0) var<storage, read> ab_phosphor: array<u32>;
@group(0) @binding(1) var<storage, read_write> ab_out: array<u32>;
@group(0) @binding(2) var<uniform> ab_params: U32x4;

@compute @workgroup_size(16, 16, 1)
fn amplifone_bloom_tonemap(@builtin(global_invocation_id) gid: vec3<u32>) {
    let width = ab_params.a;
    let height = ab_params.b;
    let bloom_mul = ab_params.d;
    if (gid.x >= width || gid.y >= height) {
        return;
    }
    let w = i32(width);
    let h = i32(height);
    let x = i32(gid.x);
    let y = i32(gid.y);

    let xm1 = max(x - 1, 0);
    let xp1 = min(x + 1, w - 1);
    let ym1 = max(y - 1, 0);
    let yp1 = min(y + 1, h - 1);
    let xm2 = max(x - 2, 0);
    let xp2 = min(x + 2, w - 1);
    let ym2 = max(y - 2, 0);
    let yp2 = min(y + 2, h - 1);

    let c = unpack_rgb(ab_phosphor[u32(y * w + x)]);
    let ring1 = unpack_rgb(ab_phosphor[u32(y * w + xm1)])
        + unpack_rgb(ab_phosphor[u32(y * w + xp1)])
        + unpack_rgb(ab_phosphor[u32(ym1 * w + x)])
        + unpack_rgb(ab_phosphor[u32(yp1 * w + x)]);
    let diag1 = unpack_rgb(ab_phosphor[u32(ym1 * w + xm1)])
        + unpack_rgb(ab_phosphor[u32(ym1 * w + xp1)])
        + unpack_rgb(ab_phosphor[u32(yp1 * w + xm1)])
        + unpack_rgb(ab_phosphor[u32(yp1 * w + xp1)]);
    let ring2 = unpack_rgb(ab_phosphor[u32(y * w + xm2)])
        + unpack_rgb(ab_phosphor[u32(y * w + xp2)])
        + unpack_rgb(ab_phosphor[u32(ym2 * w + x)])
        + unpack_rgb(ab_phosphor[u32(yp2 * w + x)]);

    let bloom_k = f32(bloom_mul) / 256.0;
    let halo = (ring1 * 0.145 + diag1 * 0.085 + ring2 * 0.055) * bloom_k;
    var rgb = c * 1.06 + halo;
    let peak = max(rgb.x, max(rgb.y, rgb.z));
    if (peak > 215.0) {
        let hot = (peak - 215.0) * 0.55;
        rgb = rgb + vec3<f32>(hot);
    }
    ab_out[u32(y * w + x)] = pack_rgba_f32(rgb);
}
"#;

    pub struct SharedWgpuEngine {
        pub device_name: String,
        pub backend_name: &'static str,
        pub unified_memory: bool,
        device: wgpu::Device,
        queue: wgpu::Queue,
        present_pso: wgpu::ComputePipeline,
        decay_pso: wgpu::ComputePipeline,
        tonemap_pso: wgpu::ComputePipeline,
        quad_decay_pso: wgpu::ComputePipeline,
        quad_bloom_pso: wgpu::ComputePipeline,
        amp_decay_pso: wgpu::ComputePipeline,
        amp_bloom_pso: wgpu::ComputePipeline,
        buf_a: Option<(wgpu::Buffer, usize)>,
        buf_b: Option<(wgpu::Buffer, usize)>,
        buf_c: Option<(wgpu::Buffer, usize)>,
        readback_a: Option<(wgpu::Buffer, usize)>,
        readback_b: Option<(wgpu::Buffer, usize)>,
        uniform_buf: wgpu::Buffer,
    }

    static SHARED_WGPU: OnceLock<Option<Mutex<SharedWgpuEngine>>> = OnceLock::new();

    fn backend_label(b: wgpu::Backend) -> &'static str {
        match b {
            wgpu::Backend::Dx12 => "DirectX 12",
            wgpu::Backend::Vulkan => "Vulkan",
            wgpu::Backend::Metal => "Metal",
            wgpu::Backend::Gl => "OpenGL",
            wgpu::Backend::BrowserWebGpu => "WebGPU",
            wgpu::Backend::Empty => "CPU",
        }
    }

    fn get_engine() -> Option<&'static Mutex<SharedWgpuEngine>> {
        SHARED_WGPU
            .get_or_init(|| {
                let instance = wgpu::Instance::default();
                let adapter = pollster::block_on(instance.request_adapter(
                    &wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::HighPerformance,
                        force_fallback_adapter: false,
                        compatible_surface: None,
                    },
                ))?;
                let info = adapter.get_info();
                if info.device_type == wgpu::DeviceType::Cpu {
                    return None;
                }
                let unified_memory = info.device_type == wgpu::DeviceType::IntegratedGpu;
                let backend_name = backend_label(info.backend);
                let device_name = if info.name.trim().is_empty() {
                    "Hardware GPU".to_string()
                } else {
                    info.name.trim().to_string()
                };

                let (device, queue) = pollster::block_on(
                    adapter.request_device(&wgpu::DeviceDescriptor::default(), None),
                )
                .ok()?;

                let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("arcade-shared-wgsl"),
                    source: wgpu::ShaderSource::Wgsl(WGSL_SHADERS.into()),
                });

                let make_pso = |entry: &str| {
                    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                        label: Some(entry),
                        layout: None,
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: None,
                    })
                };

                let present_pso = make_pso("arcade_present_pass");
                let decay_pso = make_pso("vector_phosphor_decay_pass");
                let tonemap_pso = make_pso("vector_phosphor_tonemap_pass");
                let quad_decay_pso = make_pso("quadrascan_phosphor_decay");
                let quad_bloom_pso = make_pso("quadrascan_bloom_tonemap");
                let amp_decay_pso = make_pso("amplifone_decay_accum");
                let amp_bloom_pso = make_pso("amplifone_bloom_tonemap");

                let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("arcade-uniform-buf"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });

                Some(Mutex::new(SharedWgpuEngine {
                    device_name,
                    backend_name,
                    unified_memory,
                    device,
                    queue,
                    present_pso,
                    decay_pso,
                    tonemap_pso,
                    quad_decay_pso,
                    quad_bloom_pso,
                    amp_decay_pso,
                    amp_bloom_pso,
                    buf_a: None,
                    buf_b: None,
                    buf_c: None,
                    readback_a: None,
                    readback_b: None,
                    uniform_buf,
                }))
            })
            .as_ref()
    }

    fn align4(n: usize) -> usize {
        (n.max(16) + 3) & !3
    }

    fn ensure_storage_buf<'a>(
        device: &wgpu::Device,
        slot: &'a mut Option<(wgpu::Buffer, usize)>,
        needed: usize,
        label: &'static str,
    ) -> &'a wgpu::Buffer {
        let cap = align4(needed);
        if slot.as_ref().map(|(_, c)| *c < cap).unwrap_or(true) {
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: cap as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            *slot = Some((buf, cap));
        }
        &slot.as_ref().unwrap().0
    }

    fn ensure_readback_buf<'a>(
        device: &wgpu::Device,
        slot: &'a mut Option<(wgpu::Buffer, usize)>,
        needed: usize,
        label: &'static str,
    ) -> &'a wgpu::Buffer {
        let cap = align4(needed);
        if slot.as_ref().map(|(_, c)| *c < cap).unwrap_or(true) {
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: cap as u64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            *slot = Some((buf, cap));
        }
        &slot.as_ref().unwrap().0
    }

    fn readback_bytes(
        device: &wgpu::Device,
        staging: &wgpu::Buffer,
        dst: &mut [u8],
    ) -> bool {
        let aligned = align4(dst.len()) as u64;
        let slice = staging.slice(0..aligned);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        device.poll(wgpu::Maintain::Wait);
        if !matches!(rx.recv(), Ok(Ok(()))) {
            return false;
        }
        {
            let view = slice.get_mapped_range();
            dst.copy_from_slice(&view[..dst.len()]);
        }
        staging.unmap();
        true
    }

    pub fn probe_info() -> Option<(String, &'static str, bool)> {
        let mtx = get_engine()?;
        let st = mtx.lock().ok()?;
        Some((st.device_name.clone(), st.backend_name, st.unified_memory))
    }

    pub fn present_rgba(
        fb: &mut [u8],
        width: usize,
        height: usize,
        scanline_mul: u32,
        enhance_mul: u32,
    ) -> bool {
        let byte_len = width.saturating_mul(height).saturating_mul(4);
        if byte_len == 0 || fb.len() < byte_len {
            return false;
        }
        let Some(mtx) = get_engine() else {
            return false;
        };
        let Ok(mut st) = mtx.lock() else {
            return false;
        };
        let st = &mut *st;
        ensure_storage_buf(&st.device, &mut st.buf_a, byte_len, "arcade-fb-storage");
        ensure_readback_buf(&st.device, &mut st.readback_a, byte_len, "arcade-fb-readback");
        let storage = &st.buf_a.as_ref().unwrap().0;
        let staging = &st.readback_a.as_ref().unwrap().0;

        let params: [u32; 4] = [width as u32, height as u32, scanline_mul, enhance_mul];
        st.queue.write_buffer(storage, 0, &fb[..byte_len]);
        st.queue
            .write_buffer(&st.uniform_buf, 0, bytemuck::cast_slice(&params));

        let bg = st.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present-bg"),
            layout: &st.present_pso.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: storage.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: st.uniform_buf.as_entire_binding(),
                },
            ],
        });

        let mut enc = st
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&st.present_pso);
            pass.set_bind_group(0, &bg, &[]);
            let groups = (width * height).div_ceil(256) as u32;
            pass.dispatch_workgroups(groups, 1, 1);
        }
        enc.copy_buffer_to_buffer(storage, 0, staging, 0, byte_len as u64);
        st.queue.submit(Some(enc.finish()));
        readback_bytes(&st.device, staging, &mut fb[..byte_len])
    }

    pub fn decay_phosphor(phosphor: &mut [u8], decay_factor_256: u32) -> bool {
        if phosphor.is_empty() {
            return false;
        }
        let Some(mtx) = get_engine() else {
            return false;
        };
        let Ok(mut st) = mtx.lock() else {
            return false;
        };
        let st = &mut *st;
        let padded_len = align4(phosphor.len());
        let word_count = padded_len / 4;
        ensure_storage_buf(&st.device, &mut st.buf_a, padded_len, "phosphor-storage");
        ensure_readback_buf(&st.device, &mut st.readback_a, padded_len, "phosphor-readback");
        let storage = &st.buf_a.as_ref().unwrap().0;
        let staging = &st.readback_a.as_ref().unwrap().0;

        if phosphor.len() == padded_len {
            st.queue.write_buffer(storage, 0, phosphor);
        } else {
            let mut tmp = vec![0u8; padded_len];
            tmp[..phosphor.len()].copy_from_slice(phosphor);
            st.queue.write_buffer(storage, 0, &tmp);
        }
        let params: [u32; 4] = [word_count as u32, decay_factor_256, 0, 0];
        st.queue
            .write_buffer(&st.uniform_buf, 0, bytemuck::cast_slice(&params));

        let bg = st.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("decay-bg"),
            layout: &st.decay_pso.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: storage.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: st.uniform_buf.as_entire_binding(),
                },
            ],
        });

        let mut enc = st
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&st.decay_pso);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups(word_count.div_ceil(256) as u32, 1, 1);
        }
        enc.copy_buffer_to_buffer(storage, 0, staging, 0, padded_len as u64);
        st.queue.submit(Some(enc.finish()));
        readback_bytes(&st.device, staging, phosphor)
    }

    pub fn tonemap_phosphor_p4(
        phosphor: &[u8],
        fb: &mut [u8],
        width: usize,
        height: usize,
    ) -> bool {
        let total = width.saturating_mul(height);
        let fb_bytes = total.saturating_mul(4);
        if total == 0 || phosphor.len() < total || fb.len() < fb_bytes {
            return false;
        }
        let Some(mtx) = get_engine() else {
            return false;
        };
        let Ok(mut st) = mtx.lock() else {
            return false;
        };
        let st = &mut *st;
        let phos_padded = align4(total);
        let word_count = phos_padded / 4;
        ensure_storage_buf(&st.device, &mut st.buf_a, phos_padded, "p4-phos");
        ensure_storage_buf(&st.device, &mut st.buf_b, fb_bytes, "p4-fb");
        ensure_readback_buf(&st.device, &mut st.readback_a, fb_bytes, "p4-readback");
        let phos_buf = &st.buf_a.as_ref().unwrap().0;
        let fb_buf = &st.buf_b.as_ref().unwrap().0;
        let staging = &st.readback_a.as_ref().unwrap().0;

        if total == phos_padded {
            st.queue.write_buffer(phos_buf, 0, &phosphor[..total]);
        } else {
            let mut tmp = vec![0u8; phos_padded];
            tmp[..total].copy_from_slice(&phosphor[..total]);
            st.queue.write_buffer(phos_buf, 0, &tmp);
        }
        let params: [u32; 4] = [width as u32, height as u32, 0, 0];
        st.queue
            .write_buffer(&st.uniform_buf, 0, bytemuck::cast_slice(&params));

        let bg = st.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tonemap-bg"),
            layout: &st.tonemap_pso.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: phos_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: fb_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: st.uniform_buf.as_entire_binding(),
                },
            ],
        });

        let mut enc = st
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&st.tonemap_pso);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups(word_count.div_ceil(256) as u32, 1, 1);
        }
        enc.copy_buffer_to_buffer(fb_buf, 0, staging, 0, fb_bytes as u64);
        st.queue.submit(Some(enc.finish()));
        readback_bytes(&st.device, staging, &mut fb[..fb_bytes])
    }

    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct QuadUniform {
        width: u32,
        height: u32,
        decay: f32,
        bloom_gain: f32,
    }

    pub fn process_quadrascan(
        width: usize,
        height: usize,
        decay: f32,
        bloom_gain: f32,
        beam_rgba: &[u8],
        phosphor_rgba: &mut [u8],
        out_rgba: &mut [u8],
    ) -> bool {
        let byte_len = width.saturating_mul(height).saturating_mul(4);
        if byte_len == 0
            || beam_rgba.len() < byte_len
            || phosphor_rgba.len() < byte_len
            || out_rgba.len() < byte_len
        {
            return false;
        }
        let Some(mtx) = get_engine() else {
            return false;
        };
        let Ok(mut st) = mtx.lock() else {
            return false;
        };
        let st = &mut *st;
        ensure_storage_buf(&st.device, &mut st.buf_a, byte_len, "quad-beam");
        ensure_storage_buf(&st.device, &mut st.buf_b, byte_len, "quad-phos");
        ensure_storage_buf(&st.device, &mut st.buf_c, byte_len, "quad-out");
        ensure_readback_buf(&st.device, &mut st.readback_a, byte_len, "quad-rb-phos");
        ensure_readback_buf(&st.device, &mut st.readback_b, byte_len, "quad-rb-out");
        let beam_buf = &st.buf_a.as_ref().unwrap().0;
        let phos_buf = &st.buf_b.as_ref().unwrap().0;
        let out_buf = &st.buf_c.as_ref().unwrap().0;
        let rb_phos = &st.readback_a.as_ref().unwrap().0;
        let rb_out = &st.readback_b.as_ref().unwrap().0;

        let u = QuadUniform {
            width: width as u32,
            height: height as u32,
            decay,
            bloom_gain,
        };
        st.queue.write_buffer(beam_buf, 0, &beam_rgba[..byte_len]);
        st.queue
            .write_buffer(phos_buf, 0, &phosphor_rgba[..byte_len]);
        st.queue
            .write_buffer(&st.uniform_buf, 0, bytemuck::bytes_of(&u));

        let bg1 = st.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("quad-bg1"),
            layout: &st.quad_decay_pso.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: beam_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: phos_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: st.uniform_buf.as_entire_binding(),
                },
            ],
        });
        let bg2 = st.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("quad-bg2"),
            layout: &st.quad_bloom_pso.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: phos_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: out_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: st.uniform_buf.as_entire_binding(),
                },
            ],
        });

        let gx = width.div_ceil(16) as u32;
        let gy = height.div_ceil(16) as u32;
        let mut enc = st
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&st.quad_decay_pso);
            pass.set_bind_group(0, &bg1, &[]);
            pass.dispatch_workgroups(gx, gy, 1);
            pass.set_pipeline(&st.quad_bloom_pso);
            pass.set_bind_group(0, &bg2, &[]);
            pass.dispatch_workgroups(gx, gy, 1);
        }
        enc.copy_buffer_to_buffer(phos_buf, 0, rb_phos, 0, byte_len as u64);
        enc.copy_buffer_to_buffer(out_buf, 0, rb_out, 0, byte_len as u64);
        st.queue.submit(Some(enc.finish()));

        readback_bytes(&st.device, rb_phos, &mut phosphor_rgba[..byte_len])
            && readback_bytes(&st.device, rb_out, &mut out_rgba[..byte_len])
    }

    pub fn process_amplifone(
        width: usize,
        height: usize,
        decay_mul: u32,
        bloom_mul: u32,
        beam_rgb: &[u8],
        phosphor_rgb: &mut [u8],
        out_rgba: &mut [u8],
    ) -> bool {
        let byte_len = width.saturating_mul(height).saturating_mul(4);
        if byte_len == 0
            || beam_rgb.len() < byte_len
            || phosphor_rgb.len() < byte_len
            || out_rgba.len() < byte_len
        {
            return false;
        }
        let Some(mtx) = get_engine() else {
            return false;
        };
        let Ok(mut st) = mtx.lock() else {
            return false;
        };
        let st = &mut *st;
        ensure_storage_buf(&st.device, &mut st.buf_a, byte_len, "amp-beam");
        ensure_storage_buf(&st.device, &mut st.buf_b, byte_len, "amp-phos");
        ensure_storage_buf(&st.device, &mut st.buf_c, byte_len, "amp-out");
        ensure_readback_buf(&st.device, &mut st.readback_a, byte_len, "amp-rb-phos");
        ensure_readback_buf(&st.device, &mut st.readback_b, byte_len, "amp-rb-out");
        let beam_buf = &st.buf_a.as_ref().unwrap().0;
        let phos_buf = &st.buf_b.as_ref().unwrap().0;
        let out_buf = &st.buf_c.as_ref().unwrap().0;
        let rb_phos = &st.readback_a.as_ref().unwrap().0;
        let rb_out = &st.readback_b.as_ref().unwrap().0;

        let params: [u32; 4] = [width as u32, height as u32, decay_mul, bloom_mul];
        st.queue.write_buffer(beam_buf, 0, &beam_rgb[..byte_len]);
        st.queue
            .write_buffer(phos_buf, 0, &phosphor_rgb[..byte_len]);
        st.queue
            .write_buffer(&st.uniform_buf, 0, bytemuck::cast_slice(&params));

        let bg1 = st.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("amp-bg1"),
            layout: &st.amp_decay_pso.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: beam_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: phos_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: st.uniform_buf.as_entire_binding(),
                },
            ],
        });
        let bg2 = st.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("amp-bg2"),
            layout: &st.amp_bloom_pso.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: phos_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: out_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: st.uniform_buf.as_entire_binding(),
                },
            ],
        });

        let gx = width.div_ceil(16) as u32;
        let gy = height.div_ceil(16) as u32;
        let mut enc = st
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&st.amp_decay_pso);
            pass.set_bind_group(0, &bg1, &[]);
            pass.dispatch_workgroups(gx, gy, 1);
            pass.set_pipeline(&st.amp_bloom_pso);
            pass.set_bind_group(0, &bg2, &[]);
            pass.dispatch_workgroups(gx, gy, 1);
        }
        enc.copy_buffer_to_buffer(phos_buf, 0, rb_phos, 0, byte_len as u64);
        enc.copy_buffer_to_buffer(out_buf, 0, rb_out, 0, byte_len as u64);
        st.queue.submit(Some(enc.finish()));

        readback_bytes(&st.device, rb_phos, &mut phosphor_rgb[..byte_len])
            && readback_bytes(&st.device, rb_out, &mut out_rgba[..byte_len])
    }
}

/// Returns a human-readable summary of the detected GPU offload pipeline for the frontend UI.
pub fn gpu_offload_summary() -> String {
    let acc = GpuAccelerator::new();
    acc.status_label()
}

pub struct GpuAccelerator {
    active: bool,
    device_name: String,
    backend_name: &'static str,
    unified_memory: bool,
    frames_offloaded: u64,
}

unsafe impl Send for GpuAccelerator {}

impl Default for GpuAccelerator {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuAccelerator {
    pub fn new() -> Self {
        #[cfg(target_os = "macos")]
        {
            if let Some(mtx) = get_shared_metal() {
                if let Ok(st) = mtx.lock() {
                    return Self {
                        active: true,
                        device_name: st.device_name.clone(),
                        backend_name: "Metal",
                        unified_memory: st.unified_memory,
                        frames_offloaded: 0,
                    };
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            if let Some((device_name, backend_name, unified_memory)) = wgpu_compute::probe_info() {
                return Self {
                    active: true,
                    device_name,
                    backend_name,
                    unified_memory,
                    frames_offloaded: 0,
                };
            }
        }
        Self {
            active: false,
            device_name: "Software CPU".to_string(),
            backend_name: "CPU Fallback",
            unified_memory: false,
            frames_offloaded: 0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn backend_name(&self) -> &'static str {
        self.backend_name
    }

    pub fn unified_memory(&self) -> bool {
        self.unified_memory
    }

    pub fn frames_offloaded(&self) -> u64 {
        self.frames_offloaded
    }

    pub fn status_label(&self) -> String {
        if self.active {
            format!("ON ({} {} + wgpu)", self.device_name, self.backend_name)
        } else {
            "OFF (CPU Fallback)".to_string()
        }
    }

    #[cfg(target_os = "macos")]
    unsafe fn ensure_fb_buffer(st: &mut SharedMetalEngine, len: usize) -> bool {
        if st.fb_capacity >= len && !st.fb_buffer.is_null() {
            return true;
        }
        let msg_release: unsafe extern "C" fn(*mut c_void, *mut c_void) =
            std::mem::transmute(objc_msgSend as *const ());
        if !st.fb_buffer.is_null() {
            msg_release(st.fb_buffer, sel("release"));
        }
        let msg_new_buf: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            usize,
            usize,
        ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
        st.fb_buffer = msg_new_buf(st.device, sel("newBufferWithLength:options:"), len.max(16), 0);
        st.fb_capacity = if st.fb_buffer.is_null() { 0 } else { len.max(16) };
        !st.fb_buffer.is_null()
    }

    #[cfg(target_os = "macos")]
    unsafe fn ensure_phosphor_buffer(st: &mut SharedMetalEngine, len: usize) -> bool {
        if st.phosphor_capacity >= len && !st.phosphor_buffer.is_null() {
            return true;
        }
        let msg_release: unsafe extern "C" fn(*mut c_void, *mut c_void) =
            std::mem::transmute(objc_msgSend as *const ());
        if !st.phosphor_buffer.is_null() {
            msg_release(st.phosphor_buffer, sel("release"));
        }
        let msg_new_buf: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            usize,
            usize,
        ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
        st.phosphor_buffer =
            msg_new_buf(st.device, sel("newBufferWithLength:options:"), len.max(16), 0);
        st.phosphor_capacity = if st.phosphor_buffer.is_null() {
            0
        } else {
            len.max(16)
        };
        !st.phosphor_buffer.is_null()
    }

    pub fn process_rgba_frame(
        &mut self,
        framebuffer: &mut [u8],
        width: usize,
        height: usize,
        scanlines: bool,
    ) {
        let expected = width.saturating_mul(height).saturating_mul(4);
        if framebuffer.len() < expected || expected == 0 {
            return;
        }

        #[cfg(target_os = "macos")]
        if self.active {
            if let Some(mtx) = get_shared_metal() {
                if let Ok(mut st) = mtx.lock() {
                    unsafe {
                        let pool = objc_autoreleasePoolPush();
                        if Self::ensure_fb_buffer(&mut st, expected) {
                            let msg_obj: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                                std::mem::transmute(objc_msgSend as *const ());
                            let msg_void: unsafe extern "C" fn(*mut c_void, *mut c_void) =
                                std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_pso: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *mut c_void,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_buf: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *mut c_void,
                                usize,
                                usize,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_bytes: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *const c_void,
                                usize,
                                usize,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_disp: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                MTLSize,
                                MTLSize,
                            ) = std::mem::transmute(objc_msgSend as *const ());

                            let dst = msg_obj(st.fb_buffer, sel("contents")) as *mut u8;
                            ptr::copy_nonoverlapping(framebuffer.as_ptr(), dst, expected);

                            let cmd = msg_obj(st.queue, sel("commandBuffer"));
                            let enc = msg_obj(cmd, sel("computeCommandEncoder"));
                            msg_set_pso(enc, sel("setComputePipelineState:"), st.present_pso);
                            msg_set_buf(enc, sel("setBuffer:offset:atIndex:"), st.fb_buffer, 0, 0);
                            let params: [u32; 4] =
                                [width as u32, height as u32, u32::from(scanlines), 0];
                            msg_set_bytes(
                                enc,
                                sel("setBytes:length:atIndex:"),
                                params.as_ptr() as *const c_void,
                                16,
                                1,
                            );
                            let total = width * height;
                            let tg = 256usize;
                            let groups = total.div_ceil(tg);
                            msg_disp(
                                enc,
                                sel("dispatchThreadgroups:threadsPerThreadgroup:"),
                                MTLSize {
                                    width: groups,
                                    height: 1,
                                    depth: 1,
                                },
                                MTLSize {
                                    width: tg,
                                    height: 1,
                                    depth: 1,
                                },
                            );
                            msg_void(enc, sel("endEncoding"));
                            msg_void(cmd, sel("commit"));
                            msg_void(cmd, sel("waitUntilCompleted"));

                            ptr::copy_nonoverlapping(
                                dst as *const u8,
                                framebuffer.as_mut_ptr(),
                                expected,
                            );
                            self.frames_offloaded = self.frames_offloaded.saturating_add(1);
                            objc_autoreleasePoolPop(pool);
                            return;
                        }
                        objc_autoreleasePoolPop(pool);
                    }
                }
            }
        }

        #[cfg(not(target_os = "macos"))]
        if self.active {
            let scanline_mul = if scanlines { 196 } else { 256 };
            if wgpu_compute::present_rgba(framebuffer, width, height, scanline_mul, 256) {
                self.frames_offloaded = self.frames_offloaded.saturating_add(1);
                return;
            }
        }

        for y in 0..height {
            let darken = scanlines && (y & 1 == 1);
            for x in 0..width {
                let i = (y * width + x) * 4;
                if darken {
                    framebuffer[i] = ((framebuffer[i] as u16 * 196) >> 8) as u8;
                    framebuffer[i + 1] = ((framebuffer[i + 1] as u16 * 196) >> 8) as u8;
                    framebuffer[i + 2] = ((framebuffer[i + 2] as u16 * 196) >> 8) as u8;
                }
                framebuffer[i + 3] = 255;
            }
        }
    }

    pub fn decay_phosphor(&mut self, phosphor: &mut [u8], decay_factor_256: u32) {
        if phosphor.is_empty() {
            return;
        }
        #[cfg(target_os = "macos")]
        if self.active {
            if let Some(mtx) = get_shared_metal() {
                if let Ok(mut st) = mtx.lock() {
                    unsafe {
                        let pool = objc_autoreleasePoolPush();
                        let len = phosphor.len();
                        if Self::ensure_phosphor_buffer(&mut st, len) {
                            let msg_obj: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                                std::mem::transmute(objc_msgSend as *const ());
                            let msg_void: unsafe extern "C" fn(*mut c_void, *mut c_void) =
                                std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_pso: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *mut c_void,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_buf: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *mut c_void,
                                usize,
                                usize,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_bytes: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *const c_void,
                                usize,
                                usize,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_disp: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                MTLSize,
                                MTLSize,
                            ) = std::mem::transmute(objc_msgSend as *const ());

                            let p_ptr = msg_obj(st.phosphor_buffer, sel("contents")) as *mut u8;
                            ptr::copy_nonoverlapping(phosphor.as_ptr(), p_ptr, len);

                            let cmd = msg_obj(st.queue, sel("commandBuffer"));
                            let enc = msg_obj(cmd, sel("computeCommandEncoder"));
                            msg_set_pso(enc, sel("setComputePipelineState:"), st.decay_pso);
                            msg_set_buf(
                                enc,
                                sel("setBuffer:offset:atIndex:"),
                                st.phosphor_buffer,
                                0,
                                0,
                            );
                            let params: [u32; 2] = [len as u32, decay_factor_256];
                            msg_set_bytes(
                                enc,
                                sel("setBytes:length:atIndex:"),
                                params.as_ptr() as *const c_void,
                                8,
                                1,
                            );
                            let tg = 256usize;
                            let groups = len.div_ceil(tg);
                            msg_disp(
                                enc,
                                sel("dispatchThreadgroups:threadsPerThreadgroup:"),
                                MTLSize {
                                    width: groups,
                                    height: 1,
                                    depth: 1,
                                },
                                MTLSize {
                                    width: tg,
                                    height: 1,
                                    depth: 1,
                                },
                            );
                            msg_void(enc, sel("endEncoding"));
                            msg_void(cmd, sel("commit"));
                            msg_void(cmd, sel("waitUntilCompleted"));

                            ptr::copy_nonoverlapping(
                                p_ptr as *const u8,
                                phosphor.as_mut_ptr(),
                                len,
                            );
                            objc_autoreleasePoolPop(pool);
                            return;
                        }
                        objc_autoreleasePoolPop(pool);
                    }
                }
            }
        }

        #[cfg(not(target_os = "macos"))]
        if self.active && wgpu_compute::decay_phosphor(phosphor, decay_factor_256) {
            return;
        }

        if decay_factor_256 == 0 {
            phosphor.fill(0);
        } else {
            for p in phosphor.iter_mut() {
                *p = ((*p as u32 * decay_factor_256) >> 8) as u8;
            }
        }
    }

    pub fn tonemap_phosphor_p4(
        &mut self,
        phosphor: &[u8],
        framebuffer: &mut [u8],
        width: usize,
        height: usize,
    ) {
        let total = width.saturating_mul(height);
        if phosphor.len() < total || framebuffer.len() < total * 4 || total == 0 {
            return;
        }
        #[cfg(target_os = "macos")]
        if self.active {
            if let Some(mtx) = get_shared_metal() {
                if let Ok(mut st) = mtx.lock() {
                    unsafe {
                        let pool = objc_autoreleasePoolPush();
                        if Self::ensure_phosphor_buffer(&mut st, total)
                            && Self::ensure_fb_buffer(&mut st, total * 4)
                        {
                            let msg_obj: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                                std::mem::transmute(objc_msgSend as *const ());
                            let msg_void: unsafe extern "C" fn(*mut c_void, *mut c_void) =
                                std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_pso: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *mut c_void,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_buf: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *mut c_void,
                                usize,
                                usize,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_set_bytes: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                *const c_void,
                                usize,
                                usize,
                            ) = std::mem::transmute(objc_msgSend as *const ());
                            let msg_disp: unsafe extern "C" fn(
                                *mut c_void,
                                *mut c_void,
                                MTLSize,
                                MTLSize,
                            ) = std::mem::transmute(objc_msgSend as *const ());

                            let p_ptr = msg_obj(st.phosphor_buffer, sel("contents")) as *mut u8;
                            ptr::copy_nonoverlapping(phosphor.as_ptr(), p_ptr, total);

                            let cmd = msg_obj(st.queue, sel("commandBuffer"));
                            let enc = msg_obj(cmd, sel("computeCommandEncoder"));
                            msg_set_pso(enc, sel("setComputePipelineState:"), st.tonemap_pso);
                            msg_set_buf(
                                enc,
                                sel("setBuffer:offset:atIndex:"),
                                st.phosphor_buffer,
                                0,
                                0,
                            );
                            msg_set_buf(enc, sel("setBuffer:offset:atIndex:"), st.fb_buffer, 0, 1);
                            let dims: [u32; 2] = [width as u32, height as u32];
                            msg_set_bytes(
                                enc,
                                sel("setBytes:length:atIndex:"),
                                dims.as_ptr() as *const c_void,
                                8,
                                2,
                            );
                            let tg = 256usize;
                            let groups = total.div_ceil(tg);
                            msg_disp(
                                enc,
                                sel("dispatchThreadgroups:threadsPerThreadgroup:"),
                                MTLSize {
                                    width: groups,
                                    height: 1,
                                    depth: 1,
                                },
                                MTLSize {
                                    width: tg,
                                    height: 1,
                                    depth: 1,
                                },
                            );
                            msg_void(enc, sel("endEncoding"));
                            msg_void(cmd, sel("commit"));
                            msg_void(cmd, sel("waitUntilCompleted"));

                            let fb_ptr = msg_obj(st.fb_buffer, sel("contents")) as *const u8;
                            ptr::copy_nonoverlapping(fb_ptr, framebuffer.as_mut_ptr(), total * 4);
                            self.frames_offloaded = self.frames_offloaded.saturating_add(1);
                            objc_autoreleasePoolPop(pool);
                            return;
                        }
                        objc_autoreleasePoolPop(pool);
                    }
                }
            }
        }

        #[cfg(not(target_os = "macos"))]
        if self.active && wgpu_compute::tonemap_phosphor_p4(phosphor, framebuffer, width, height) {
            self.frames_offloaded = self.frames_offloaded.saturating_add(1);
            return;
        }

        for (idx, &v) in phosphor[..total].iter().enumerate() {
            let off = idx * 4;
            if v == 0 {
                framebuffer[off] = 0;
                framebuffer[off + 1] = 0;
                framebuffer[off + 2] = 0;
                framebuffer[off + 3] = 255;
            } else {
                framebuffer[off] = ((v as u16 * 225) >> 8) as u8;
                framebuffer[off + 1] = ((v as u16 * 246) >> 8) as u8;
                framebuffer[off + 2] = v;
                framebuffer[off + 3] = 255;
            }
        }
    }
}
