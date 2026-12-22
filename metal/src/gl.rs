//! The GL state machine and its Metal execution.
//!
//! Orientation: every framebuffer, including GL's "0", is a texture whose row 0 is GL's bottom row (vertex shaders
//! flip Y). Viewport, scissor, glReadPixels and render-to-texture coordinates then carry over unchanged, and the image
//! is flipped once when it is copied to the window.

use crate::glsl::{self, Program, Ty, UNIFORM_BUFFER};
use crate::pixels;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::*;
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::ptr::NonNull;

pub type Obj<T> = Retained<ProtocolObject<T>>;
type Texture = Obj<dyn MTLTexture>;
type Buffer = Obj<dyn MTLBuffer>;

pub const ATTRIBS: usize = 16;
const ARENA_CHUNK: usize = 1 << 20;

const DEPTH_TEST: u32 = 0x0B71;
const STENCIL_TEST: u32 = 0x0B90;
const BLEND: u32 = 0x0BE2;
const CULL_FACE: u32 = 0x0B44;
const SCISSOR_TEST: u32 = 0x0C11;
const POLYGON_OFFSET_FILL: u32 = 0x8037;

pub fn warn_once(msg: String) {
    thread_local!(static SEEN: std::cell::RefCell<HashSet<String>> = Default::default());
    SEEN.with(|s| { if s.borrow_mut().insert(msg.clone()) { eprintln!("metal: {msg}"); } });
}

#[derive(Clone, Copy)]
pub enum Kind { Buffer, Texture, VertexArray, ShaderOrProgram, Framebuffer, Renderbuffer }

impl Kind { pub const COUNT: usize = 6; }

#[derive(Clone, Copy, PartialEq)]
pub struct SamplerState { pub min: u32, pub mag: u32, pub wrap_s: u32, pub wrap_t: u32, pub aniso: u32 }

pub struct TexObj {
    pub tex: Option<Texture>,
    pub width: usize,
    pub height: usize,
    pub depth: bool,
    /// highest mip level that holds data
    pub levels: usize,
    /// set once a command buffer refers to the texture: later writes must be ordered behind it
    pub used: bool,
    pub sampler: SamplerState,
}

impl Default for TexObj {
    fn default() -> Self {
        TexObj { tex: None, width: 0, height: 0, depth: false, levels: 0, used: false,
            sampler: SamplerState { min: 0x2702, mag: 0x2601, wrap_s: 0x2901, wrap_t: 0x2901, aniso: 1 } }
    }
}

#[derive(Default)]
pub struct BufObj {
    pub data: Vec<u8>,
    /// GPU copy of `data`; dropped on every change (in-flight command buffers keep the old one alive)
    gpu: Option<Buffer>,
}

impl BufObj {
    pub fn changed(&mut self) { self.gpu = None; }
}

#[derive(Clone, Copy, Default)]
pub struct Attrib { pub enabled: bool, pub size: u32, pub kind: u32, pub normalized: bool, pub stride: u32, pub pointer: usize, pub buffer: u32 }

#[derive(Clone, Copy, Default)]
pub struct Vao { pub attribs: [Attrib; ATTRIBS], pub elements: u32 }

#[derive(Default)]
pub struct Shader { pub kind: u32, pub source: String }

pub struct Linked {
    pub program: Program,
    vs: Obj<dyn MTLFunction>,
    fs: Obj<dyn MTLFunction>,
    /// values as the shader reads them
    pub block: Vec<u8>,
    /// texture unit of each sampler
    pub units: Vec<usize>,
}

#[derive(Default)]
pub struct ProgramObj { pub shaders: Vec<u32>, pub bound: HashMap<String, usize>, pub linked: Option<Linked>, pub log: String }

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Attach { #[default] None, Texture(u32), Renderbuffer(u32) }

#[derive(Default)]
pub struct Fbo { pub color: Attach, pub depth: Attach, pub stencil: Attach }

#[derive(Clone)]
struct Target { color: Option<Texture>, depth: Option<Texture>, width: usize, height: usize }

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PipelineKey {
    program: u32,
    attribs: [(u16, u16); ATTRIBS], // (MTLVertexFormat, stride); (0, 0) = unused by the program
    constant: u16,                  // attributes fed from glVertexAttrib*
    blend: Option<[u32; 6]>,
    mask: u8,
    color: usize,
    depth: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct DepthKey { test: u32, write: bool, stencil: Option<[u32; 6]> }

pub struct Gl {
    pub device: Obj<dyn MTLDevice>,
    queue: Obj<dyn MTLCommandQueue>,
    layer: Retained<CAMetalLayer>,
    present: bool,
    cmd: Option<Obj<dyn MTLCommandBuffer>>,
    encoder: Option<Obj<dyn MTLRenderCommandEncoder>>,
    in_flight: VecDeque<Obj<dyn MTLCommandBuffer>>,
    arena: Option<(Buffer, usize)>,

    pub textures: HashMap<u32, TexObj>,
    pub buffers: HashMap<u32, BufObj>,
    pub vaos: HashMap<u32, Vao>,
    pub shaders: HashMap<u32, Shader>,
    pub programs: HashMap<u32, ProgramObj>,
    pub fbos: HashMap<u32, Fbo>,
    pub renderbuffers: HashMap<u32, Option<(Texture, usize, usize)>>,
    /// last name handed out per object kind: GL numbers each kind on its own, and the host relies on small program names
    next_id: [u32; Kind::COUNT],

    screen: Target,
    pub framebuffer: u32,
    pub renderbuffer: u32,
    pub array_buffer: u32,
    pub vao: u32,
    pub program: u32,
    pub active_unit: usize,
    pub units: [u32; 32],
    pub generic: [[f32; 4]; ATTRIBS],

    pub caps: HashSet<u32>,
    pub viewport: [i32; 4],
    pub scissor: [i32; 4],
    pub clear_color: [f32; 4],
    pub clear_depth: f32,
    pub clear_stencil: u32,
    pub color_mask: u8,
    pub depth_mask: bool,
    pub depth_func: u32,
    pub depth_range: [f32; 2],
    pub blend: [u32; 6], // src rgb, dst rgb, src a, dst a, eq rgb, eq a
    pub blend_color: [f32; 4],
    pub cull_face: u32,
    pub front_face: u32,
    pub offset: [f32; 2], // factor, units
    pub stencil_func: u32,
    pub stencil_ref: u32,
    pub stencil_read: u32,
    pub stencil_write: u32,
    pub stencil_ops: [u32; 3],
    pub unpack_align: usize,
    pub pack_align: usize,

    pipelines: HashMap<PipelineKey, Option<Obj<dyn MTLRenderPipelineState>>>,
    depth_states: HashMap<DepthKey, Obj<dyn MTLDepthStencilState>>,
    samplers: HashMap<(u32, u32, u32, u32, u32, usize), Obj<dyn MTLSamplerState>>,
    helpers: Obj<dyn MTLLibrary>,
    helper_pipelines: HashMap<(bool, usize, usize, u8), Obj<dyn MTLRenderPipelineState>>,
    blank: Texture,
}

/// Fullscreen triangle used to clear part of a target and to copy the finished frame into the window.
const HELPERS: &str = "#include <metal_stdlib>
using namespace metal;
struct Out { float4 position [[position]]; float2 uv; };
struct Clear { float4 color; float depth; };
vertex Out clear_vs(uint i [[vertex_id]], constant Clear& c [[buffer(0)]]) {
    float2 p = float2(i == 1 ? 3.0 : -1.0, i == 2 ? 3.0 : -1.0);
    Out o; o.position = float4(p, c.depth, 1.0); o.uv = p * 0.5 + 0.5; return o;
}
fragment float4 clear_fs(Out in [[stage_in]], constant Clear& c [[buffer(0)]]) { return c.color; }
fragment float4 copy_fs(Out in [[stage_in]], texture2d<float> t [[texture(0)]]) {
    constexpr sampler s(filter::nearest);
    return float4(t.sample(s, in.uv).rgb, 1.0);
}
";

fn blend_factor(f: u32) -> MTLBlendFactor {
    match f {
        0 => MTLBlendFactor::Zero,
        1 => MTLBlendFactor::One,
        0x0300 => MTLBlendFactor::SourceColor,
        0x0301 => MTLBlendFactor::OneMinusSourceColor,
        0x0302 => MTLBlendFactor::SourceAlpha,
        0x0303 => MTLBlendFactor::OneMinusSourceAlpha,
        0x0304 => MTLBlendFactor::DestinationAlpha,
        0x0305 => MTLBlendFactor::OneMinusDestinationAlpha,
        0x0306 => MTLBlendFactor::DestinationColor,
        0x0307 => MTLBlendFactor::OneMinusDestinationColor,
        0x0308 => MTLBlendFactor::SourceAlphaSaturated,
        0x8001 => MTLBlendFactor::BlendColor,
        0x8002 => MTLBlendFactor::OneMinusBlendColor,
        0x8003 => MTLBlendFactor::BlendAlpha,
        0x8004 => MTLBlendFactor::OneMinusBlendAlpha,
        _ => MTLBlendFactor::One,
    }
}

fn blend_op(op: u32) -> MTLBlendOperation {
    match op {
        0x800A => MTLBlendOperation::Subtract,
        0x800B => MTLBlendOperation::ReverseSubtract,
        0x8007 => MTLBlendOperation::Min,
        0x8008 => MTLBlendOperation::Max,
        _ => MTLBlendOperation::Add,
    }
}

fn compare(func: u32) -> MTLCompareFunction {
    match func {
        0x0200 => MTLCompareFunction::Never,
        0x0201 => MTLCompareFunction::Less,
        0x0202 => MTLCompareFunction::Equal,
        0x0203 => MTLCompareFunction::LessEqual,
        0x0204 => MTLCompareFunction::Greater,
        0x0205 => MTLCompareFunction::NotEqual,
        0x0206 => MTLCompareFunction::GreaterEqual,
        _ => MTLCompareFunction::Always,
    }
}

fn stencil_op(op: u32) -> MTLStencilOperation {
    match op {
        0 => MTLStencilOperation::Zero,
        0x1E01 => MTLStencilOperation::Replace,
        0x1E02 => MTLStencilOperation::IncrementClamp,
        0x1E03 => MTLStencilOperation::DecrementClamp,
        0x150A => MTLStencilOperation::Invert,
        0x8507 => MTLStencilOperation::IncrementWrap,
        0x8508 => MTLStencilOperation::DecrementWrap,
        _ => MTLStencilOperation::Keep,
    }
}

pub fn type_bytes(kind: u32) -> usize {
    match kind { 0x1400 | 0x1401 => 1, 0x1402 | 0x1403 => 2, _ => 4 }
}

fn vertex_format(kind: u32, size: u32, normalized: bool) -> Option<MTLVertexFormat> {
    use MTLVertexFormat as F;
    let i = size.checked_sub(1)? as usize;
    let table: [F; 4] = match (kind, normalized) {
        (0x1406, _) => [F::Float, F::Float2, F::Float3, F::Float4],
        (0x1401, false) => [F::UChar, F::UChar2, F::UChar3, F::UChar4],
        (0x1401, true) => [F::UCharNormalized, F::UChar2Normalized, F::UChar3Normalized, F::UChar4Normalized],
        (0x1400, false) => [F::Char, F::Char2, F::Char3, F::Char4],
        (0x1400, true) => [F::CharNormalized, F::Char2Normalized, F::Char3Normalized, F::Char4Normalized],
        (0x1403, false) => [F::UShort, F::UShort2, F::UShort3, F::UShort4],
        (0x1403, true) => [F::UShortNormalized, F::UShort2Normalized, F::UShort3Normalized, F::UShort4Normalized],
        (0x1402, false) => [F::Short, F::Short2, F::Short3, F::Short4],
        (0x1402, true) => [F::ShortNormalized, F::Short2Normalized, F::Short3Normalized, F::Short4Normalized],
        _ => return None,
    };
    table.get(i).copied()
}

fn bytes_ptr<T>(v: &[T]) -> NonNull<c_void> {
    NonNull::new(v.as_ptr() as *mut c_void).unwrap_or(NonNull::dangling())
}

fn texture(device: &ProtocolObject<dyn MTLDevice>, format: MTLPixelFormat, w: usize, h: usize, mips: bool) -> Option<Texture> {
    if w == 0 || h == 0 || w > 16384 || h > 16384 { return None; }
    let d = unsafe { MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(format, w, h, mips) };
    d.setUsage(MTLTextureUsage::ShaderRead | MTLTextureUsage::RenderTarget);
    if format != MTLPixelFormat::RGBA8Unorm { d.setStorageMode(MTLStorageMode::Private); }
    device.newTextureWithDescriptor(&d)
}

fn region(x: usize, y: usize, w: usize, h: usize) -> MTLRegion {
    MTLRegion { origin: MTLOrigin { x, y, z: 0 }, size: MTLSize { width: w, height: h, depth: 1 } }
}

impl Gl {
    pub fn new(layer: Retained<CAMetalLayer>, present: bool) -> Option<Gl> {
        let device = MTLCreateSystemDefaultDevice()?;
        let queue = device.newCommandQueue()?;
        layer.setDevice(Some(&device));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        let helpers = device.newLibraryWithSource_options_error(&NSString::from_str(HELPERS), None).ok()?;
        let blank = texture(&device, MTLPixelFormat::RGBA8Unorm, 1, 1, false)?;
        unsafe { blank.replaceRegion_mipmapLevel_withBytes_bytesPerRow(region(0, 0, 1, 1), 0, bytes_ptr(&[0u8, 0, 0, 255]), 4) };
        let mut vaos = HashMap::new();
        vaos.insert(0, Vao::default());
        Some(Gl {
            device, queue, layer, present, cmd: None, encoder: None, in_flight: VecDeque::new(), arena: None,
            textures: HashMap::new(), buffers: HashMap::new(), vaos, shaders: HashMap::new(), programs: HashMap::new(),
            fbos: HashMap::new(), renderbuffers: HashMap::new(), next_id: [0; Kind::COUNT],
            screen: Target { color: None, depth: None, width: 0, height: 0 },
            framebuffer: 0, renderbuffer: 0, array_buffer: 0, vao: 0, program: 0, active_unit: 0, units: [0; 32],
            generic: [[0.0, 0.0, 0.0, 1.0]; ATTRIBS],
            caps: HashSet::new(), viewport: [0; 4], scissor: [0; 4], clear_color: [0.0; 4], clear_depth: 1.0, clear_stencil: 0,
            color_mask: 15, depth_mask: true, depth_func: 0x0201, depth_range: [0.0, 1.0],
            blend: [1, 0, 1, 0, 0x8006, 0x8006], blend_color: [0.0; 4], cull_face: 0x0405, front_face: 0x0901,
            offset: [0.0; 2], stencil_func: 0x0207, stencil_ref: 0, stencil_read: !0, stencil_write: !0,
            stencil_ops: [0x1E00; 3], unpack_align: 4, pack_align: 4,
            pipelines: HashMap::new(), depth_states: HashMap::new(), samplers: HashMap::new(), helpers,
            helper_pipelines: HashMap::new(), blank,
        })
    }

    pub fn id(&mut self, kind: Kind) -> u32 { self.next_id[kind as usize] += 1; self.next_id[kind as usize] }

    // ---- command buffer and passes --------------------------------------------------------------------------------

    fn command_buffer(&mut self) -> Obj<dyn MTLCommandBuffer> {
        if self.cmd.is_none() { self.cmd = self.queue.commandBuffer(); }
        self.cmd.clone().expect("metal: no command buffer")
    }

    pub fn end_pass(&mut self) {
        if let Some(e) = self.encoder.take() { e.endEncoding(); }
    }

    fn commit(&mut self) -> Option<Obj<dyn MTLCommandBuffer>> {
        self.end_pass();
        self.arena = None;
        let cmd = self.cmd.take()?;
        cmd.commit();
        Some(cmd)
    }

    pub fn finish(&mut self) {
        if let Some(c) = self.commit() { c.waitUntilCompleted(); }
        for c in self.in_flight.drain(..) { c.waitUntilCompleted(); }
    }

    pub fn flush(&mut self) {
        if let Some(c) = self.commit() { self.in_flight.push_back(c); }
    }

    fn screen_target(&mut self) -> Target {
        let size = self.layer.drawableSize();
        let (w, h) = ((size.width as usize).max(1), (size.height as usize).max(1));
        if self.screen.width != w || self.screen.height != h {
            self.end_pass();
            self.screen = Target {
                color: texture(&self.device, MTLPixelFormat::RGBA8Unorm, w, h, false),
                depth: texture(&self.device, MTLPixelFormat::Depth32Float_Stencil8, w, h, false),
                width: w, height: h,
            };
        }
        self.screen.clone()
    }

    fn attachment(&self, a: Attach) -> Option<(Texture, usize, usize)> {
        match a {
            Attach::None => None,
            Attach::Texture(id) => self.textures.get(&id).and_then(|t| Some((t.tex.clone()?, t.width, t.height))),
            Attach::Renderbuffer(id) => self.renderbuffers.get(&id)?.clone(),
        }
    }

    fn target(&mut self) -> Option<Target> {
        if self.framebuffer == 0 { return Some(self.screen_target()); }
        let f = self.fbos.get(&self.framebuffer)?;
        let color = self.attachment(f.color);
        let depth = self.attachment(f.depth).or_else(|| self.attachment(f.stencil));
        let (width, height) = color.as_ref().or(depth.as_ref()).map(|t| (t.1, t.2))?;
        Some(Target { color: color.map(|t| t.0), depth: depth.map(|t| t.0), width, height })
    }

    fn mark_attachments(&mut self) {
        if let Some(f) = self.fbos.get(&self.framebuffer) {
            for a in [f.color, f.depth] {
                if let Attach::Texture(id) = a {
                    if let Some(t) = self.textures.get_mut(&id) { t.used = true; }
                }
            }
        }
    }

    /// Starts a render pass on the bound framebuffer; `clear` holds GL clear bits applied as load actions.
    fn begin_pass(&mut self, clear: u32) -> Option<(Obj<dyn MTLRenderCommandEncoder>, Target)> {
        let target = self.target()?;
        if clear == 0 {
            if let Some(e) = &self.encoder { return Some((e.clone(), target)); }
        }
        self.end_pass();
        let pass = MTLRenderPassDescriptor::renderPassDescriptor();
        if let Some(t) = &target.color {
            let a = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
            a.setTexture(Some(t));
            a.setStoreAction(MTLStoreAction::Store);
            a.setLoadAction(if clear & 0x4000 != 0 { MTLLoadAction::Clear } else { MTLLoadAction::Load });
            let c = self.clear_color.map(f64::from);
            a.setClearColor(MTLClearColor { red: c[0], green: c[1], blue: c[2], alpha: c[3] });
        }
        if let Some(t) = &target.depth {
            let d = pass.depthAttachment();
            d.setTexture(Some(t));
            d.setStoreAction(MTLStoreAction::Store);
            d.setLoadAction(if clear & 0x100 != 0 { MTLLoadAction::Clear } else { MTLLoadAction::Load });
            d.setClearDepth(self.clear_depth as f64);
            if t.pixelFormat() == MTLPixelFormat::Depth32Float_Stencil8 {
                let s = pass.stencilAttachment();
                s.setTexture(Some(t));
                s.setStoreAction(MTLStoreAction::Store);
                s.setLoadAction(if clear & 0x400 != 0 { MTLLoadAction::Clear } else { MTLLoadAction::Load });
                s.setClearStencil(self.clear_stencil);
            }
        }
        let e = self.command_buffer().renderCommandEncoderWithDescriptor(&pass)?;
        self.encoder = Some(e.clone());
        self.mark_attachments();
        Some((e, target))
    }

    fn scissor_rect(&self, t: &Target) -> Option<MTLScissorRect> {
        let (mut x0, mut y0, mut x1, mut y1) = (0i64, 0i64, t.width as i64, t.height as i64);
        if self.caps.contains(&SCISSOR_TEST) {
            let [x, y, w, h] = self.scissor.map(i64::from);
            x0 = x0.max(x); y0 = y0.max(y); x1 = x1.min(x + w); y1 = y1.min(y + h);
        }
        (x1 > x0 && y1 > y0).then(|| MTLScissorRect { x: x0 as usize, y: y0 as usize, width: (x1 - x0) as usize, height: (y1 - y0) as usize })
    }

    fn helper_pipeline(&mut self, copy: bool, color: MTLPixelFormat, depth: MTLPixelFormat, mask: u8) -> Option<Obj<dyn MTLRenderPipelineState>> {
        let key = (copy, color.0, depth.0, mask);
        if let Some(p) = self.helper_pipelines.get(&key) { return Some(p.clone()); }
        let d = MTLRenderPipelineDescriptor::new();
        d.setVertexFunction(self.helpers.newFunctionWithName(&NSString::from_str("clear_vs")).as_deref());
        let fs = if copy { "copy_fs" } else { "clear_fs" };
        d.setFragmentFunction(self.helpers.newFunctionWithName(&NSString::from_str(fs)).as_deref());
        if color != MTLPixelFormat::Invalid {
            let a = unsafe { d.colorAttachments().objectAtIndexedSubscript(0) };
            a.setPixelFormat(color);
            a.setWriteMask(write_mask(mask));
        }
        if depth != MTLPixelFormat::Invalid {
            d.setDepthAttachmentPixelFormat(depth);
            if depth == MTLPixelFormat::Depth32Float_Stencil8 { d.setStencilAttachmentPixelFormat(depth); }
        }
        let p = self.device.newRenderPipelineStateWithDescriptor_error(&d).ok()?;
        self.helper_pipelines.insert(key, p.clone());
        Some(p)
    }

    pub fn clear(&mut self, mut bits: u32) {
        if !self.depth_mask { bits &= !0x100; }
        if self.color_mask == 0 { bits &= !0x4000; }
        if bits & 0x4500 == 0 { return; }
        let Some(target) = self.target() else { return };
        let Some(rect) = self.scissor_rect(&target) else { return };
        let full = rect.width == target.width && rect.height == target.height;
        if full && (self.color_mask == 15 || bits & 0x4000 == 0) {
            self.begin_pass(bits);
            return;
        }
        // part of the target, or part of the channels: draw it
        let Some((e, target)) = self.begin_pass(0) else { return };
        let color = target.color.as_ref().map_or(MTLPixelFormat::Invalid, |t| t.pixelFormat());
        let depth = target.depth.as_ref().map_or(MTLPixelFormat::Invalid, |t| t.pixelFormat());
        let mask = if bits & 0x4000 != 0 { self.color_mask } else { 0 };
        let Some(p) = self.helper_pipeline(false, color, depth, mask) else { return };
        let key = DepthKey {
            test: 0x0207,
            write: bits & 0x100 != 0,
            stencil: (bits & 0x400 != 0).then_some([0x0207, 0xff, 0xff, 0x1E01, 0x1E01, 0x1E01]),
        };
        let ds = self.depth_state(key);
        let c = self.clear_color;
        let data: [f32; 8] = [c[0], c[1], c[2], c[3], self.clear_depth, 0.0, 0.0, 0.0];
        e.setRenderPipelineState(&p);
        e.setDepthStencilState(Some(&ds));
        e.setStencilReferenceValue(self.clear_stencil);
        e.setViewport(MTLViewport { originX: 0.0, originY: 0.0, width: target.width as f64, height: target.height as f64, znear: 0.0, zfar: 1.0 });
        e.setScissorRect(rect);
        e.setCullMode(MTLCullMode::None);
        e.setDepthBias_slopeScale_clamp(0.0, 0.0, 0.0);
        unsafe {
            e.setVertexBytes_length_atIndex(bytes_ptr(&data), 32, 0);
            e.setFragmentBytes_length_atIndex(bytes_ptr(&data), 32, 0);
            e.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
        }
    }

    // ---- programs ------------------------------------------------------------------------------------------------

    pub fn link(&mut self, id: u32) {
        let Some(p) = self.programs.get(&id) else { return };
        let source = |kind: u32| p.shaders.iter().filter_map(|s| self.shaders.get(s)).find(|s| s.kind == kind).map(|s| s.source.clone());
        let result = match (source(0x8B31), source(0x8B30)) {
            (Some(v), Some(f)) => glsl::link(&v, &f, &p.bound).and_then(|program| {
                let function = |src: &str, name: &str| {
                    let lib = self.device.newLibraryWithSource_options_error(&NSString::from_str(src), None)
                        .map_err(|e| e.localizedDescription().to_string())?;
                    lib.newFunctionWithName(&NSString::from_str(name)).ok_or_else(|| format!("no {name}"))
                };
                let vs = function(&program.vertex, "vs_main")?;
                let fs = function(&program.fragment, "fs_main")?;
                let block = vec![0; program.block];
                let units = vec![0; program.samplers];
                Ok(Linked { program, vs, fs, block, units })
            }),
            _ => Err("missing shader".into()),
        };
        self.pipelines.retain(|k, _| k.program != id);
        let p = self.programs.get_mut(&id).unwrap();
        match result {
            Ok(l) => { p.linked = Some(l); p.log.clear(); }
            Err(e) => { warn_once(format!("program {id}: {e}")); p.linked = None; p.log = e; }
        }
    }

    // ---- transient data -------------------------------------------------------------------------------------------

    /// Copies data the GPU needs for this frame only.
    fn upload(&mut self, data: &[u8]) -> (Buffer, usize) {
        let need = data.len().max(4);
        let fits = self.arena.as_ref().is_some_and(|(b, at)| at + need <= b.length());
        if !fits {
            let size = need.max(ARENA_CHUNK);
            let b = self.device.newBufferWithLength_options(size, MTLResourceOptions::StorageModeShared).expect("metal: out of memory");
            self.arena = Some((b, 0));
        }
        let (b, at) = self.arena.as_mut().unwrap();
        let offset = *at;
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), b.contents().as_ptr().cast::<u8>().add(offset), data.len()) };
        *at = (offset + need + 255) & !255;
        (b.clone(), offset)
    }

    fn gpu_buffer(&mut self, id: u32) -> Option<Buffer> {
        let b = self.buffers.get_mut(&id)?;
        if b.gpu.is_none() && !b.data.is_empty() {
            b.gpu = unsafe { self.device.newBufferWithBytes_length_options(bytes_ptr(&b.data), b.data.len(), MTLResourceOptions::StorageModeShared) };
        }
        b.gpu.clone()
    }

    // ---- fixed function state -------------------------------------------------------------------------------------

    fn depth_state(&mut self, key: DepthKey) -> Obj<dyn MTLDepthStencilState> {
        let device = &self.device;
        self.depth_states.entry(key).or_insert_with(|| {
            let d = MTLDepthStencilDescriptor::new();
            d.setDepthCompareFunction(compare(key.test));
            d.setDepthWriteEnabled(key.write);
            if let Some([func, read, write, fail, zfail, pass]) = key.stencil {
                let s = MTLStencilDescriptor::new();
                s.setStencilCompareFunction(compare(func));
                s.setReadMask(read);
                s.setWriteMask(write);
                s.setStencilFailureOperation(stencil_op(fail));
                s.setDepthFailureOperation(stencil_op(zfail));
                s.setDepthStencilPassOperation(stencil_op(pass));
                d.setFrontFaceStencil(Some(&s));
                d.setBackFaceStencil(Some(&s));
            }
            device.newDepthStencilStateWithDescriptor(&d).expect("metal: depth state")
        }).clone()
    }

    fn sampler(&mut self, s: SamplerState, levels: usize) -> Obj<dyn MTLSamplerState> {
        let key = (s.min, s.mag, s.wrap_s, s.wrap_t, s.aniso, levels);
        let device = &self.device;
        self.samplers.entry(key).or_insert_with(|| {
            let d = MTLSamplerDescriptor::new();
            let filter = |f: bool| if f { MTLSamplerMinMagFilter::Linear } else { MTLSamplerMinMagFilter::Nearest };
            d.setMinFilter(filter(matches!(s.min, 0x2601 | 0x2701 | 0x2703)));
            d.setMagFilter(filter(s.mag == 0x2601));
            if levels > 0 && s.min >= 0x2700 {
                d.setMipFilter(if s.min >= 0x2702 { MTLSamplerMipFilter::Linear } else { MTLSamplerMipFilter::Nearest });
                d.setLodMaxClamp(levels as f32);
                d.setMaxAnisotropy((s.aniso as usize).clamp(1, 16));
            }
            let wrap = |w: u32| match w {
                0x812F => MTLSamplerAddressMode::ClampToEdge,
                0x8370 => MTLSamplerAddressMode::MirrorRepeat,
                _ => MTLSamplerAddressMode::Repeat,
            };
            d.setSAddressMode(wrap(s.wrap_s));
            d.setTAddressMode(wrap(s.wrap_t));
            device.newSamplerStateWithDescriptor(&d).expect("metal: sampler")
        }).clone()
    }

    // ---- drawing --------------------------------------------------------------------------------------------------

    fn pipeline(&mut self, key: PipelineKey) -> Option<Obj<dyn MTLRenderPipelineState>> {
        if let Some(p) = self.pipelines.get(&key) { return p.clone(); }
        let linked = self.programs.get(&key.program)?.linked.as_ref()?;
        let d = MTLRenderPipelineDescriptor::new();
        d.setVertexFunction(Some(&linked.vs));
        d.setFragmentFunction(Some(&linked.fs));
        if !linked.program.attributes.is_empty() {
            let v = MTLVertexDescriptor::vertexDescriptor();
            for a in &linked.program.attributes {
                let i = a.location;
                let attribute = unsafe { v.attributes().objectAtIndexedSubscript(i) };
                let layout = unsafe { v.layouts().objectAtIndexedSubscript(i) };
                unsafe {
                    attribute.setBufferIndex(i);
                    attribute.setOffset(0);
                }
                if key.constant & (1 << i) != 0 {
                    attribute.setFormat(MTLVertexFormat::Float4);
                    unsafe { layout.setStride(16); layout.setStepRate(0); }
                    layout.setStepFunction(MTLVertexStepFunction::Constant);
                } else {
                    let (format, stride) = key.attribs[i];
                    attribute.setFormat(MTLVertexFormat(format as usize));
                    unsafe { layout.setStride(stride as usize) };
                }
            }
            d.setVertexDescriptor(Some(&v));
        }
        if key.color != 0 {
            let a = unsafe { d.colorAttachments().objectAtIndexedSubscript(0) };
            a.setPixelFormat(MTLPixelFormat(key.color));
            a.setWriteMask(write_mask(key.mask));
            if let Some([src_rgb, dst_rgb, src_a, dst_a, eq_rgb, eq_a]) = key.blend {
                a.setBlendingEnabled(true);
                a.setSourceRGBBlendFactor(blend_factor(src_rgb));
                a.setDestinationRGBBlendFactor(blend_factor(dst_rgb));
                a.setSourceAlphaBlendFactor(blend_factor(src_a));
                a.setDestinationAlphaBlendFactor(blend_factor(dst_a));
                a.setRgbBlendOperation(blend_op(eq_rgb));
                a.setAlphaBlendOperation(blend_op(eq_a));
            }
        }
        if key.depth != 0 {
            let f = MTLPixelFormat(key.depth);
            d.setDepthAttachmentPixelFormat(f);
            if f == MTLPixelFormat::Depth32Float_Stencil8 { d.setStencilAttachmentPixelFormat(f); }
        }
        let p = match self.device.newRenderPipelineStateWithDescriptor_error(&d) {
            Ok(p) => Some(p),
            Err(e) => { warn_once(format!("pipeline for program {}: {}", key.program, e.localizedDescription())); None }
        };
        self.pipelines.insert(key, p.clone());
        p
    }

    /// The indices of a draw call as (value, CPU readable) pairs.
    fn read_indices(&self, elements: u32, kind: u32, offset: usize, count: usize) -> Option<Vec<u32>> {
        let size = type_bytes(kind);
        let bytes: &[u8] = if elements != 0 {
            self.buffers.get(&elements)?.data.get(offset..offset + count * size)?
        } else {
            if offset == 0 { return None; }
            unsafe { std::slice::from_raw_parts(offset as *const u8, count * size) }
        };
        Some(bytes.chunks_exact(size).map(|c| match size {
            1 => c[0] as u32,
            2 => u16::from_le_bytes([c[0], c[1]]) as u32,
            _ => u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
        }).collect())
    }

    /// glDrawArrays (`indices` = None, `first`) and glDrawElements (`indices` = (type, offset or pointer)).
    pub fn draw(&mut self, mode: u32, first: usize, count: usize, indices: Option<(u32, usize)>) {
        if count == 0 { return; }
        let program = self.program;
        let Some(linked) = self.programs.get(&program).and_then(|p| p.linked.as_ref()) else { return };
        let wanted: Vec<usize> = linked.program.attributes.iter().map(|a| a.location).collect();
        let samplers: Vec<(usize, usize)> = linked.program.uniforms.iter().filter(|u| u.ty.is_sampler())
            .map(|u| (u.unit, linked.units[u.unit])).collect();
        let block = linked.block.clone();
        let vao = *self.vaos.get(&self.vao).unwrap_or(&Vao::default());
        let Some((e, target)) = self.begin_pass(0) else { return };
        let Some(rect) = self.scissor_rect(&target) else { return };
        let [vx, vy, vw, vh] = self.viewport;
        if vw <= 0 || vh <= 0 { return; }

        // primitive type; fans and line loops do not exist in Metal and become index lists
        let primitive = match mode {
            0 => MTLPrimitiveType::Point,
            1 | 2 => if mode == 1 { MTLPrimitiveType::Line } else { MTLPrimitiveType::LineStrip },
            3 => MTLPrimitiveType::LineStrip,
            5 => MTLPrimitiveType::TriangleStrip,
            _ => MTLPrimitiveType::Triangle,
        };
        let rebuild = mode == 2 || mode == 6 || indices.is_some_and(|(k, offset)| {
            k == 0x1401 || vao.elements == 0 || offset % type_bytes(k) != 0 || offset % 4 != 0
        });

        // client-memory vertex arrays need to know how many vertices the draw touches
        let client = wanted.iter().any(|&i| vao.attribs[i].enabled && vao.attribs[i].buffer == 0);
        let mut list: Option<Vec<u32>> = None;
        if rebuild || (client && indices.is_some()) {
            list = match indices {
                Some((kind, offset)) => self.read_indices(vao.elements, kind, offset, count),
                None => Some((first as u32..(first + count) as u32).collect()),
            };
            if list.is_none() { return; }
        }
        let vertices = list.as_ref().map_or(first + count, |l| l.iter().max().map_or(0, |&m| m as usize + 1));

        // vertex streams
        let mut key = PipelineKey {
            program, attribs: [(0, 0); ATTRIBS], constant: 0,
            blend: self.caps.contains(&BLEND).then_some(self.blend),
            mask: self.color_mask,
            color: target.color.as_ref().map_or(0, |t| t.pixelFormat().0),
            depth: target.depth.as_ref().map_or(0, |t| t.pixelFormat().0),
        };
        let mut streams: Vec<(usize, Buffer, usize)> = Vec::with_capacity(wanted.len());
        for &i in &wanted {
            let a = vao.attribs[i];
            if !a.enabled {
                key.constant |= 1 << i;
                let mut bytes = [0u8; 16];
                for (j, f) in self.generic[i].iter().enumerate() { bytes[j * 4..j * 4 + 4].copy_from_slice(&f.to_le_bytes()); }
                let (b, at) = self.upload(&bytes);
                streams.push((i, b, at));
                continue;
            }
            let Some(format) = vertex_format(a.kind, a.size, a.normalized) else {
                warn_once(format!("vertex format type {:#x} size {}", a.kind, a.size));
                return;
            };
            let element = type_bytes(a.kind) * a.size as usize;
            let stride = if a.stride == 0 { element } else { a.stride as usize };
            // Metal wants 4-byte aligned offsets and strides; anything else is repacked
            let aligned = stride % 4 == 0 && a.pointer % 4 == 0;
            let out = if aligned { stride } else { (element + 3) & !3 };
            key.attribs[i] = (format.0 as u16, out as u16);
            if a.buffer != 0 && aligned {
                let Some(b) = self.gpu_buffer(a.buffer) else { return };
                if a.pointer >= b.length() { return; }
                streams.push((i, b, a.pointer));
                continue;
            }
            let span = vertices.saturating_sub(1) * stride + element;
            let source: &[u8] = if a.buffer != 0 {
                let Some(data) = self.buffers.get(&a.buffer).map(|b| b.data.as_slice()) else { return };
                if a.pointer >= data.len() { return; }
                &data[a.pointer..data.len().min(a.pointer + span)]
            } else {
                if a.pointer == 0 { return; }
                unsafe { std::slice::from_raw_parts(a.pointer as *const u8, span) }
            };
            let mut packed = vec![0u8; vertices * out];
            for v in 0..vertices {
                let from = v * stride;
                if from + element > source.len() { break; }
                packed[v * out..v * out + element].copy_from_slice(&source[from..from + element]);
            }
            let (b, at) = self.upload(&packed);
            streams.push((i, b, at));
        }
        let Some(pipeline) = self.pipeline(key) else { return };

        let stencil = self.caps.contains(&STENCIL_TEST).then_some([self.stencil_func, self.stencil_read, self.stencil_write,
            self.stencil_ops[0], self.stencil_ops[1], self.stencil_ops[2]]);
        let test = self.caps.contains(&DEPTH_TEST) && target.depth.is_some();
        let ds = self.depth_state(DepthKey {
            test: if test { self.depth_func } else { 0x0207 },
            write: test && self.depth_mask,
            stencil: stencil.filter(|_| target.depth.is_some()),
        });

        e.setRenderPipelineState(&pipeline);
        e.setDepthStencilState(Some(&ds));
        e.setStencilReferenceValue(self.stencil_ref);
        e.setViewport(MTLViewport {
            originX: vx as f64, originY: vy as f64, width: vw as f64, height: vh as f64,
            znear: self.depth_range[0] as f64, zfar: self.depth_range[1] as f64,
        });
        e.setScissorRect(rect);
        // the Y flip mirrors every triangle, so GL's counter-clockwise is clockwise here
        e.setFrontFacingWinding(if self.front_face == 0x0901 { MTLWinding::Clockwise } else { MTLWinding::CounterClockwise });
        e.setCullMode(match (self.caps.contains(&CULL_FACE), self.cull_face) {
            (true, 0x0404) => MTLCullMode::Front,
            (true, _) => MTLCullMode::Back,
            _ => MTLCullMode::None,
        });
        if self.caps.contains(&POLYGON_OFFSET_FILL) {
            e.setDepthBias_slopeScale_clamp(self.offset[1], self.offset[0], 0.0);
        } else {
            e.setDepthBias_slopeScale_clamp(0.0, 0.0, 0.0);
        }
        let c = self.blend_color;
        e.setBlendColorRed_green_blue_alpha(c[0], c[1], c[2], c[3]);
        for (i, b, at) in &streams {
            unsafe { e.setVertexBuffer_offset_atIndex(Some(b), *at, *i) };
        }
        let (ub, uat) = self.upload(&block);
        unsafe {
            e.setVertexBuffer_offset_atIndex(Some(&ub), uat, UNIFORM_BUFFER);
            e.setFragmentBuffer_offset_atIndex(Some(&ub), uat, UNIFORM_BUFFER);
        }
        for (slot, unit) in samplers {
            let id = self.units.get(unit).copied().unwrap_or(0);
            let (tex, state, levels) = match self.textures.get_mut(&id) {
                Some(t) if t.tex.is_some() => {
                    t.used = true;
                    (t.tex.clone().unwrap(), t.sampler, t.levels)
                }
                _ => (self.blank.clone(), TexObj::default().sampler, 0),
            };
            let sampler = self.sampler(state, levels);
            unsafe {
                e.setVertexTexture_atIndex(Some(&tex), slot);
                e.setVertexSamplerState_atIndex(Some(&sampler), slot);
                e.setFragmentTexture_atIndex(Some(&tex), slot);
                e.setFragmentSamplerState_atIndex(Some(&sampler), slot);
            }
        }

        if rebuild || mode == 2 || mode == 6 {
            let mut l = list.unwrap();
            if mode == 6 {
                l = (1..l.len().saturating_sub(1)).flat_map(|i| [l[0], l[i], l[i + 1]]).collect();
            } else if mode == 2 {
                l.push(l[0]);
            }
            if l.is_empty() { return; }
            let bytes: Vec<u8> = l.iter().flat_map(|i| i.to_le_bytes()).collect();
            let (b, at) = self.upload(&bytes);
            unsafe { e.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(primitive, l.len(), MTLIndexType::UInt32, &b, at) };
        } else if let Some((kind, offset)) = indices {
            let Some(b) = self.gpu_buffer(vao.elements) else { return };
            if offset + count * type_bytes(kind) > b.length() { return; }
            let index = if kind == 0x1405 { MTLIndexType::UInt32 } else { MTLIndexType::UInt16 };
            unsafe { e.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(primitive, count, index, &b, offset) };
        } else {
            unsafe { e.drawPrimitives_vertexStart_vertexCount(primitive, first, count) };
        }
    }

    // ---- textures -------------------------------------------------------------------------------------------------

    pub fn bound_texture(&self) -> u32 { self.units[self.active_unit] }

    /// glTexImage2D with data already converted to RGBA8 (None: storage only).
    pub fn tex_image(&mut self, level: usize, w: usize, h: usize, depth: bool, data: Option<&[u8]>) {
        let id = self.bound_texture();
        if id == 0 { return; }
        if level == 0 {
            let format = if depth { MTLPixelFormat::Depth32Float } else { MTLPixelFormat::RGBA8Unorm };
            let tex = texture(&self.device, format, w, h, !depth);
            let t = self.textures.entry(id).or_default();
            *t = TexObj { tex, width: w, height: h, depth, sampler: t.sampler, ..TexObj::default() };
        }
        if let Some(data) = data { self.tex_write(level, 0, 0, w, h, data); }
    }

    pub fn tex_write(&mut self, level: usize, x: usize, y: usize, w: usize, h: usize, data: &[u8]) {
        let id = self.bound_texture();
        let Some(t) = self.textures.get_mut(&id) else { return };
        let Some(tex) = t.tex.clone() else { return };
        if t.depth || level >= tex.mipmapLevelCount() || w == 0 || h == 0 || data.len() < w * h * 4 { return; }
        if x + w > (t.width >> level).max(1) || y + h > (t.height >> level).max(1) { return; }
        t.levels = t.levels.max(level);
        if !t.used {
            unsafe { tex.replaceRegion_mipmapLevel_withBytes_bytesPerRow(region(x, y, w, h), level, bytes_ptr(data), w * 4) };
            return;
        }
        let (staging, at) = self.upload(&data[..w * h * 4]);
        self.end_pass();
        let Some(blit) = self.command_buffer().blitCommandEncoder() else { return };
        unsafe {
            blit.copyFromBuffer_sourceOffset_sourceBytesPerRow_sourceBytesPerImage_sourceSize_toTexture_destinationSlice_destinationLevel_destinationOrigin(
                &staging, at, w * 4, w * h * 4, MTLSize { width: w, height: h, depth: 1 }, &tex, 0, level, MTLOrigin { x, y, z: 0 });
        }
        blit.endEncoding();
    }

    pub fn generate_mipmap(&mut self) {
        let id = self.bound_texture();
        let Some(t) = self.textures.get_mut(&id) else { return };
        let Some(tex) = t.tex.clone() else { return };
        if t.depth || tex.mipmapLevelCount() < 2 { return; }
        t.levels = tex.mipmapLevelCount() - 1;
        t.used = true;
        self.end_pass();
        let Some(blit) = self.command_buffer().blitCommandEncoder() else { return };
        blit.generateMipmapsForTexture(&tex);
        blit.endEncoding();
    }

    /// glCopyTexSubImage2D: framebuffer -> bound texture.
    pub fn copy_to_texture(&mut self, level: usize, dst: (usize, usize), src: (usize, usize), size: (usize, usize)) {
        let Some(target) = self.target() else { return };
        let Some(from) = target.color else { return };
        let id = self.bound_texture();
        let Some(t) = self.textures.get_mut(&id) else { return };
        let Some(to) = t.tex.clone() else { return };
        let (w, h) = size;
        if t.depth || w == 0 || h == 0 || src.0 + w > target.width || src.1 + h > target.height
            || dst.0 + w > t.width || dst.1 + h > t.height { return; }
        t.used = true;
        self.end_pass();
        let Some(blit) = self.command_buffer().blitCommandEncoder() else { return };
        unsafe {
            blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toTexture_destinationSlice_destinationLevel_destinationOrigin(
                &from, 0, 0, MTLOrigin { x: src.0, y: src.1, z: 0 }, MTLSize { width: w, height: h, depth: 1 },
                &to, 0, level, MTLOrigin { x: dst.0, y: dst.1, z: 0 });
        }
        blit.endEncoding();
    }

    /// RGBA8 rows of the current framebuffer, bottom row first as GL returns them.
    pub fn read_pixels(&mut self, x: usize, y: usize, w: usize, h: usize, out: *mut u8) {
        let Some(target) = self.target() else { return };
        let Some(from) = target.color else { return };
        let cw = w.min(target.width.saturating_sub(x));
        let ch = h.min(target.height.saturating_sub(y));
        if cw == 0 || ch == 0 { return; }
        let Some(buffer) = self.device.newBufferWithLength_options(cw * ch * 4, MTLResourceOptions::StorageModeShared) else { return };
        self.end_pass();
        let Some(blit) = self.command_buffer().blitCommandEncoder() else { return };
        unsafe {
            blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toBuffer_destinationOffset_destinationBytesPerRow_destinationBytesPerImage(
                &from, 0, 0, MTLOrigin { x, y, z: 0 }, MTLSize { width: cw, height: ch, depth: 1 }, &buffer, 0, cw * 4, cw * ch * 4);
        }
        blit.endEncoding();
        self.finish();
        let stride = (w * 4).div_ceil(self.pack_align.max(1)) * self.pack_align.max(1);
        for row in 0..ch {
            unsafe {
                std::ptr::copy_nonoverlapping(buffer.contents().as_ptr().cast::<u8>().add(row * cw * 4), out.add(row * stride), cw * 4);
            }
        }
    }

    pub fn renderbuffer_storage(&mut self, format: u32, w: usize, h: usize) {
        let color = matches!(format, 0x8056 | 0x8057 | 0x8D62 | 0x8058 | 0x8051);
        let f = if color { MTLPixelFormat::RGBA8Unorm } else { MTLPixelFormat::Depth32Float_Stencil8 };
        let t = texture(&self.device, f, w, h, false).map(|t| (t, w, h));
        self.end_pass();
        self.renderbuffers.insert(self.renderbuffer, t);
    }

    // ---- presentation ---------------------------------------------------------------------------------------------

    /// Copies framebuffer 0 into the window and submits the frame.
    pub fn swap(&mut self) {
        let screen = self.screen_target();
        self.end_pass();
        if self.present {
            if let (Some(drawable), Some(from)) = (self.layer.nextDrawable(), screen.color) {
                let to = drawable.texture();
                let pass = MTLRenderPassDescriptor::renderPassDescriptor();
                let a = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
                a.setTexture(Some(&to));
                a.setLoadAction(MTLLoadAction::DontCare);
                a.setStoreAction(MTLStoreAction::Store);
                let pipeline = self.helper_pipeline(true, to.pixelFormat(), MTLPixelFormat::Invalid, 15);
                let cmd = self.command_buffer();
                if let (Some(p), Some(e)) = (pipeline, cmd.renderCommandEncoderWithDescriptor(&pass)) {
                    // clear_vs puts uv.y = 1 at the top of the window, which is the last row: the GL top
                    let data = [0f32; 8];
                    e.setRenderPipelineState(&p);
                    unsafe {
                        e.setVertexBytes_length_atIndex(bytes_ptr(&data), 32, 0);
                        e.setFragmentTexture_atIndex(Some(&from), 0);
                        e.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
                    }
                    e.endEncoding();
                }
                cmd.presentDrawable(ProtocolObject::from_ref(&*drawable));
            }
        }
        self.flush();
        while self.in_flight.len() > 2 {
            if let Some(c) = self.in_flight.pop_front() { c.waitUntilCompleted(); }
        }
    }

    pub fn set_vsync(&mut self, on: bool) { self.layer.setDisplaySyncEnabled(on); }

    // ---- uniforms -------------------------------------------------------------------------------------------------

    pub fn location(&self, program: u32, name: &str) -> i32 {
        let Some(l) = self.programs.get(&program).and_then(|p| p.linked.as_ref()) else { return -1 };
        let (base, element) = match name.split_once('[') {
            Some((b, rest)) => (b, rest.trim_end_matches(']').parse::<usize>().unwrap_or(usize::MAX)),
            None => (name, 0),
        };
        l.program.uniforms.iter().position(|u| u.name == base)
            .filter(|&i| element < l.program.uniforms[i].count)
            .map_or(-1, |i| (i << 16 | element) as i32)
    }

    /// Stores `count` array elements of `columns` x `rows` 32-bit values, converting to the shader's type.
    ///
    /// # Safety
    /// `data` must hold count * columns * rows values.
    pub unsafe fn uniform(&mut self, location: i32, count: usize, columns: usize, rows: usize, data: *const u32, is_float: bool) {
        if location < 0 || data.is_null() { return; }
        let program = self.program;
        let Some(l) = self.programs.get_mut(&program).and_then(|p| p.linked.as_mut()) else { return };
        let Some(u) = l.program.uniforms.get(location as usize >> 16) else { return };
        let first = location as usize & 0xffff;
        let (ty, total, offset, unit) = (u.ty, u.count, u.offset, u.unit);
        let count = count.min(total.saturating_sub(first));
        if ty.is_sampler() {
            for i in 0..count {
                if let Some(slot) = l.units.get_mut(unit + first + i) { *slot = *data.add(i) as usize; }
            }
            return;
        }
        let (cols, comps) = ty.shape();
        let stride = ty.column_stride();
        let float_type = matches!(ty, Ty::Float | Ty::Vec2 | Ty::Vec3 | Ty::Vec4 | Ty::Mat2 | Ty::Mat3 | Ty::Mat4);
        for e in 0..count {
            for c in 0..cols.min(columns) {
                for r in 0..comps.min(rows) {
                    let v = *data.add((e * columns + c) * rows + r);
                    let v = match (is_float, float_type) {
                        (true, false) => f32::from_bits(v) as i32 as u32,
                        (false, true) => (v as i32 as f32).to_bits(),
                        _ => v,
                    };
                    let at = offset + ((first + e) * cols + c) * stride + r * 4;
                    if let Some(out) = l.block.get_mut(at..at + 4) { out.copy_from_slice(&v.to_le_bytes()); }
                }
            }
        }
    }

    pub fn pixels_to_rgba(&self, data: *const u8, w: usize, h: usize, format: u32, kind: u32) -> Option<Vec<u8>> {
        if data.is_null() { return None; }
        let out = unsafe { pixels::to_rgba8(data, w, h, format, kind, self.unpack_align) };
        if out.is_none() { warn_once(format!("texture format {format:#x} type {kind:#x}")); }
        out
    }
}

fn write_mask(mask: u8) -> MTLColorWriteMask {
    let mut m = MTLColorWriteMask::None;
    if mask & 1 != 0 { m |= MTLColorWriteMask::Red; }
    if mask & 2 != 0 { m |= MTLColorWriteMask::Green; }
    if mask & 4 != 0 { m |= MTLColorWriteMask::Blue; }
    if mask & 8 != 0 { m |= MTLColorWriteMask::Alpha; }
    m
}
