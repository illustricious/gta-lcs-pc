//! GLSL ES 1.00 -> Metal Shading Language, for the shaders this game and the host emit.
//!
//! MSL is C++, so function bodies carry over almost unchanged. The work is: run the preprocessor (object macros and
//! conditionals), pull the global `attribute` / `varying` / `uniform` declarations out, and wrap everything else in a
//! struct whose members stand in for the GLSL globals.

use std::collections::HashMap;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty { Float, Vec2, Vec3, Vec4, Int, IVec2, IVec3, IVec4, Bool, Mat2, Mat3, Mat4, Sampler2D, SamplerCube }

impl Ty {
    fn parse(s: &str) -> Option<Ty> {
        Some(match s {
            "float" => Ty::Float, "vec2" => Ty::Vec2, "vec3" => Ty::Vec3, "vec4" => Ty::Vec4, "int" => Ty::Int,
            "ivec2" => Ty::IVec2, "ivec3" => Ty::IVec3, "ivec4" => Ty::IVec4, "bool" => Ty::Bool, "mat2" => Ty::Mat2,
            "mat3" => Ty::Mat3, "mat4" => Ty::Mat4, "sampler2D" => Ty::Sampler2D, "samplerCube" => Ty::SamplerCube,
            _ => return None,
        })
    }
    fn msl(self) -> &'static str {
        match self {
            Ty::Float => "float", Ty::Vec2 => "float2", Ty::Vec3 => "float3", Ty::Vec4 => "float4", Ty::Int => "int",
            Ty::IVec2 => "int2", Ty::IVec3 => "int3", Ty::IVec4 => "int4", Ty::Bool => "int", Ty::Mat2 => "float2x2",
            Ty::Mat3 => "float3x3", Ty::Mat4 => "float4x4", Ty::Sampler2D => "Tex2D", Ty::SamplerCube => "TexCube",
        }
    }
    pub fn gl_enum(self) -> u32 {
        match self {
            Ty::Float => 0x1406, Ty::Vec2 => 0x8B50, Ty::Vec3 => 0x8B51, Ty::Vec4 => 0x8B52, Ty::Int => 0x1404,
            Ty::IVec2 => 0x8B53, Ty::IVec3 => 0x8B54, Ty::IVec4 => 0x8B55, Ty::Bool => 0x8B56, Ty::Mat2 => 0x8B5A,
            Ty::Mat3 => 0x8B5B, Ty::Mat4 => 0x8B5C, Ty::Sampler2D => 0x8B5E, Ty::SamplerCube => 0x8B60,
        }
    }
    pub fn is_sampler(self) -> bool { matches!(self, Ty::Sampler2D | Ty::SamplerCube) }
    /// (columns, components per column) as GL passes them to glUniform*.
    pub fn shape(self) -> (usize, usize) {
        match self {
            Ty::Mat2 => (2, 2), Ty::Mat3 => (3, 3), Ty::Mat4 => (4, 4), Ty::Vec2 | Ty::IVec2 => (1, 2),
            Ty::Vec3 | Ty::IVec3 => (1, 3), Ty::Vec4 | Ty::IVec4 => (1, 4), _ => (1, 1),
        }
    }
    /// Bytes from one column (or array element) to the next in Metal memory.
    pub fn column_stride(self) -> usize {
        match self.shape().1 { 1 => 4, 2 => 8, _ => 16 }
    }
}

#[derive(Clone, Debug)]
pub struct Uniform { pub name: String, pub ty: Ty, pub count: usize, pub array: bool, pub offset: usize, pub unit: usize }

#[derive(Clone, Debug)]
pub struct Attribute { pub name: String, pub ty: Ty, pub location: usize }

pub struct Program {
    pub vertex: String,
    pub fragment: String,
    pub uniforms: Vec<Uniform>,
    pub attributes: Vec<Attribute>,
    /// size of the uniform block both stages read
    pub block: usize,
    pub samplers: usize,
}

/// Buffer index of the uniform block in both stages; vertex attributes use 0..16.
pub const UNIFORM_BUFFER: usize = 30;

// ---- tokens and preprocessor --------------------------------------------------------------------------------------

/// Splits a line into identifiers, numbers, punctuation and whitespace runs (all kept, so output stays readable).
fn tokens(line: &str) -> Vec<&str> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        let c = b[i];
        if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
        } else if c.is_ascii_digit() || (c == b'.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.') { i += 1; }
        } else if c.is_ascii_whitespace() {
            while i < b.len() && b[i].is_ascii_whitespace() { i += 1; }
        } else {
            i += 1;
            while i < b.len() && !line.is_char_boundary(i) { i += 1; }
        }
        out.push(&line[start..i]);
    }
    out
}

fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut it = src.chars().peekable();
    while let Some(c) = it.next() {
        if c == '/' && it.peek() == Some(&'/') {
            for d in it.by_ref() { if d == '\n' { out.push('\n'); break; } }
        } else if c == '/' && it.peek() == Some(&'*') {
            it.next();
            let mut prev = ' ';
            for d in it.by_ref() {
                if d == '\n' { out.push('\n'); }
                if prev == '*' && d == '/' { break; }
                prev = d;
            }
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

fn expand(tok: &str, macros: &HashMap<String, String>, depth: usize, out: &mut String) {
    match macros.get(tok) {
        Some(body) if depth < 16 => for t in tokens(body) { expand(t, macros, depth + 1, out) },
        _ => out.push_str(tok),
    }
}

/// Conditions seen in these shaders: `defined(X)` terms joined by `||` or `&&`, `!`, and literal numbers.
fn condition(expr: &str, macros: &HashMap<String, String>) -> Result<bool, String> {
    let t: Vec<&str> = tokens(expr).into_iter().filter(|t| !t.trim().is_empty()).collect();
    let mut any = false;
    let mut all = true;
    let mut i = 0;
    let mut negate = false;
    while i < t.len() {
        let value = match t[i] {
            "!" => { negate = !negate; i += 1; continue; }
            "|" => { any |= all; all = true; i += 2; continue; }
            "&" => { i += 2; continue; }
            "defined" => {
                let paren = t.get(i + 1) == Some(&"(");
                let name = t.get(i + if paren { 2 } else { 1 }).ok_or("bad defined()")?;
                i += if paren { 4 } else { 2 };
                macros.contains_key(*name)
            }
            n => {
                i += 1;
                let v = macros.get(n).map(String::as_str).unwrap_or(n);
                v.trim().parse::<i64>().map_err(|_| format!("unsupported #if: {expr}"))? != 0
            }
        };
        all &= value != negate;
        negate = false;
    }
    Ok(any || all)
}

fn preprocess(src: &str) -> Result<String, String> {
    let mut macros: HashMap<String, String> = HashMap::new();
    // (this branch is live, some branch of this #if was taken)
    let mut stack: Vec<(bool, bool)> = Vec::new();
    let mut out = String::new();
    for line in strip_comments(src).lines() {
        let live = stack.iter().all(|s| s.0);
        if let Some(rest) = line.trim_start().strip_prefix('#') {
            let rest = rest.trim();
            let (word, arg) = rest.split_once(|c: char| c.is_whitespace()).unwrap_or((rest, ""));
            let arg = arg.trim();
            match word {
                "ifdef" | "ifndef" => {
                    let v = macros.contains_key(arg) == (word == "ifdef");
                    stack.push((v, v));
                }
                "if" => { let v = live && condition(arg, &macros)?; stack.push((v, v)); }
                "elif" => {
                    let v = condition(arg, &macros)?;
                    let top = stack.last_mut().ok_or("#elif without #if")?;
                    *top = (!top.1 && v, top.1 || v);
                }
                "else" => { let top = stack.last_mut().ok_or("#else without #if")?; *top = (!top.1, true); }
                "endif" => { stack.pop().ok_or("#endif without #if")?; }
                "define" if live => {
                    let end = arg.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(arg.len());
                    if arg[end..].starts_with('(') { return Err(format!("function-like macro: {arg}")); }
                    macros.insert(arg[..end].to_string(), arg[end..].trim().to_string());
                }
                "undef" if live => { macros.remove(arg); }
                _ => {}
            }
        } else if live {
            for t in tokens(line) { expand(t, &macros, 0, &mut out); }
            out.push('\n');
        }
    }
    Ok(out)
}

// ---- global scope -------------------------------------------------------------------------------------------------

#[derive(Default)]
struct Stage {
    attributes: Vec<(Ty, String)>,
    varyings: Vec<(Ty, String)>,
    uniforms: Vec<(Ty, String, usize, bool)>,
    constants: String,
    members: String,
}

fn array_size(expr: &str) -> Result<usize, String> {
    let mut total = 1;
    for factor in expr.split('*') {
        total *= factor.trim().parse::<usize>().map_err(|_| format!("array size: {expr}"))?;
    }
    Ok(total)
}

/// Splits preprocessed source into global declarations and function definitions.
fn parse(src: &str) -> Result<Stage, String> {
    let mut st = Stage::default();
    // precision qualifiers mean nothing here
    let mut clean = String::new();
    for t in tokens(src) {
        if !matches!(t, "highp" | "mediump" | "lowp") { clean.push_str(t); }
    }
    let mut depth = 0i32;
    let mut start = 0;
    let mut is_block = false;
    for (i, c) in clean.char_indices() {
        match c {
            '{' => {
                if depth == 0 { is_block = !clean[start..i].contains('='); }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 && is_block {
                    st.members.push_str(clean[start..=i].trim());
                    st.members.push('\n');
                    start = i + 1;
                }
            }
            ';' if depth == 0 => {
                declaration(clean[start..i].trim(), &mut st)?;
                start = i + 1;
            }
            _ => {}
        }
    }
    Ok(st)
}

fn declaration(d: &str, st: &mut Stage) -> Result<(), String> {
    let mut words = d.split_whitespace();
    let first = words.next().unwrap_or("");
    match first {
        "" | "precision" => {}
        "attribute" | "varying" | "uniform" => {
            let rest = d[first.len()..].trim();
            let (ty, names) = rest.split_once(char::is_whitespace).ok_or_else(|| format!("declaration: {d}"))?;
            let ty = Ty::parse(ty).ok_or_else(|| format!("type: {d}"))?;
            for name in names.split(',') {
                let name = name.trim();
                let (name, count, array) = match name.split_once('[') {
                    Some((n, size)) => (n.trim(), array_size(size.trim_end_matches(']'))?, true),
                    None => (name, 1, false),
                };
                match first {
                    "uniform" => st.uniforms.push((ty, name.to_string(), count, array)),
                    _ if array => return Err(format!("array {first}: {d}")),
                    "attribute" => st.attributes.push((ty, name.to_string())),
                    _ => st.varyings.push((ty, name.to_string())),
                }
            }
        }
        "const" => { writeln!(st.constants, "constant {};", &d[5..].trim()).unwrap(); }
        _ if d.contains('(') && !d.contains('=') => { writeln!(st.members, "{d};").unwrap(); } // prototype
        _ => { writeln!(st.members, "{d};").unwrap(); }
    }
    Ok(())
}

// ---- output -------------------------------------------------------------------------------------------------------

const PRELUDE: &str = "#include <metal_stdlib>
using namespace metal;
#define vec2 float2
#define vec3 float3
#define vec4 float4
#define ivec2 int2
#define ivec3 int3
#define ivec4 int4
#define bvec2 bool2
#define bvec3 bool3
#define bvec4 bool4
#define mat2 float2x2
#define mat3 float3x3
#define mat4 float4x4
#define discard discard_fragment()
#define inversesqrt rsqrt
#define dFdx dfdx
#define dFdy dfdy
struct Tex2D { texture2d<float> t; sampler s; };
struct TexCube { texturecube<float> t; sampler s; };
";

// texture2D and friends live inside the struct so that bias and LOD forms resolve like the GLSL ones
const BUILTINS_COMMON: &str = "
float mod(float a, float b) { return a - b * floor(a / b); }
float2 mod(float2 a, float2 b) { return a - b * floor(a / b); }
float3 mod(float3 a, float3 b) { return a - b * floor(a / b); }
float4 mod(float4 a, float4 b) { return a - b * floor(a / b); }
float2 mod(float2 a, float b) { return a - b * floor(a / b); }
float3 mod(float3 a, float b) { return a - b * floor(a / b); }
float4 mod(float4 a, float b) { return a - b * floor(a / b); }
";

fn samplers_in(uniforms: &[Uniform], out: &mut (String, String)) {
    for u in uniforms.iter().filter(|u| u.ty.is_sampler()) {
        let kind = if u.ty == Ty::Sampler2D { "texture2d<float>" } else { "texturecube<float>" };
        write!(out.0, ",\n    {kind} {n}_t [[texture({i})]], sampler {n}_s [[sampler({i})]]", n = u.name, i = u.unit).unwrap();
        writeln!(out.1, "    s.{n}.t = {n}_t; s.{n}.s = {n}_s;", n = u.name).unwrap();
    }
}

fn emit(stage: &Stage, vertex: bool, uniforms: &[Uniform], attributes: &[Attribute], varyings: &[(Ty, String)]) -> String {
    // only the uniforms this stage declares become members; the block layout is shared
    let mine: Vec<Uniform> = uniforms.iter().filter(|u| stage.uniforms.iter().any(|s| s.1 == u.name)).cloned().collect();
    let mut s = String::from(PRELUDE);
    s.push_str(&stage.constants);
    s.push_str("struct VsOut {\n    float4 gl_Position [[position]];\n");
    for (ty, name) in varyings {
        writeln!(s, "    {} {name} [[user({name})]];", ty.msl()).unwrap();
    }
    s.push_str("};\n");
    if vertex && !attributes.is_empty() {
        s.push_str("struct VsIn {\n");
        for a in attributes {
            writeln!(s, "    {} {} [[attribute({})]];", a.ty.msl(), a.name, a.location).unwrap();
        }
        s.push_str("};\n");
    }
    s.push_str("struct Shader {\n");
    if vertex {
        s.push_str("    float4 gl_Position; float gl_PointSize;\n");
        for a in attributes { writeln!(s, "    {} {};", a.ty.msl(), a.name).unwrap(); }
    } else {
        s.push_str("    float4 gl_FragColor; float4 gl_FragCoord; bool gl_FrontFacing;\n");
    }
    for (ty, name) in &stage.varyings { writeln!(s, "    {} {name};", ty.msl()).unwrap(); }
    for u in &mine {
        if u.array { writeln!(s, "    constant {}* {};", u.ty.msl(), u.name).unwrap(); }
        else { writeln!(s, "    {} {};", u.ty.msl(), u.name).unwrap(); }
    }
    s.push_str(BUILTINS_COMMON);
    let bias = if vertex { "level(0)" } else { "bias(b)" };
    write!(s, "float4 texture2D(Tex2D x, float2 p) {{ return x.t.sample(x.s, p{v}); }}
float4 textureCube(TexCube x, float3 p) {{ return x.t.sample(x.s, p{v}); }}
float4 texture2D(Tex2D x, float2 p, float b) {{ return x.t.sample(x.s, p, {bias}); }}
float4 textureCube(TexCube x, float3 p, float b) {{ return x.t.sample(x.s, p, {bias}); }}
float4 texture2DLod(Tex2D x, float2 p, float l) {{ return x.t.sample(x.s, p, level(l)); }}
float4 texture2DProj(Tex2D x, float3 p) {{ return texture2D(x, p.xy / p.z); }}
float4 texture2DProj(Tex2D x, float4 p) {{ return texture2D(x, p.xy / p.w); }}
", v = if vertex { ", level(0)" } else { "" }).unwrap();
    s.push_str(&stage.members.replace("void main", "void main_"));
    s.push_str("};\n");

    let mut tex = (String::new(), String::new());
    samplers_in(&mine, &mut tex);
    let mut load = String::new();
    for u in mine.iter().filter(|u| !u.ty.is_sampler()) {
        if u.array {
            writeln!(load, "    s.{} = (constant {}*)(u + {});", u.name, u.ty.msl(), u.offset).unwrap();
        } else {
            writeln!(load, "    s.{} = *(constant {}*)(u + {});", u.name, u.ty.msl(), u.offset).unwrap();
        }
    }
    let block = format!("constant uchar* u [[buffer({UNIFORM_BUFFER})]]");
    if vertex {
        let stage_in = if attributes.is_empty() { "" } else { "VsIn in [[stage_in]], " };
        writeln!(s, "vertex VsOut vs_main({stage_in}{block}{}) {{\n    Shader s;", tex.0).unwrap();
        for a in attributes { writeln!(s, "    s.{n} = in.{n};", n = a.name).unwrap(); }
        s.push_str(&load);
        s.push_str(&tex.1);
        s.push_str("    s.gl_Position = float4(0.0);\n    s.main_();\n    VsOut o = {};\n");
        for (_, name) in &stage.varyings { writeln!(s, "    o.{name} = s.{name};").unwrap(); }
        // GL's window origin is bottom-left and its clip depth is -w..w: flip Y so that texture row 0 is GL row 0,
        // and remap Z to Metal's 0..w
        s.push_str("    float4 p = s.gl_Position;\n    o.gl_Position = float4(p.x, -p.y, (p.z + p.w) * 0.5, p.w);\n    return o;\n}\n");
    } else {
        writeln!(s, "fragment float4 fs_main(VsOut in [[stage_in]], bool front [[front_facing]], {block}{}) {{\n    Shader s;", tex.0).unwrap();
        for (_, name) in &stage.varyings { writeln!(s, "    s.{name} = in.{name};").unwrap(); }
        s.push_str(&load);
        s.push_str(&tex.1);
        s.push_str("    s.gl_FragCoord = in.gl_Position;\n    s.gl_FrontFacing = front;\n    s.gl_FragColor = float4(0.0);\n    s.main_();\n    return s.gl_FragColor;\n}\n");
    }
    s
}

/// Links a vertex and a fragment shader. `bound` holds the glBindAttribLocation requests.
pub fn link(vs: &str, fs: &str, bound: &HashMap<String, usize>) -> Result<Program, String> {
    let v = parse(&preprocess(vs)?)?;
    let f = parse(&preprocess(fs)?)?;

    let mut uniforms: Vec<Uniform> = Vec::new();
    let mut block = 0;
    let mut samplers = 0;
    for (ty, name, count, array) in v.uniforms.iter().chain(&f.uniforms) {
        if uniforms.iter().any(|u| &u.name == name) { continue; }
        let mut u = Uniform { name: name.clone(), ty: *ty, count: *count, array: *array, offset: 0, unit: 0 };
        if ty.is_sampler() {
            u.unit = samplers;
            samplers += 1;
        } else {
            u.offset = block;
            block += (ty.shape().0 * ty.column_stride() * count + 15) & !15;
        }
        uniforms.push(u);
    }

    let mut used = [false; 16];
    for (_, name) in &v.attributes {
        if let Some(&l) = bound.get(name) { if l < 16 { used[l] = true; } }
    }
    let mut attributes = Vec::new();
    for (ty, name) in &v.attributes {
        let location = match bound.get(name) {
            Some(&l) if l < 16 => l,
            _ => {
                let l = used.iter().position(|u| !u).ok_or("too many attributes")?;
                used[l] = true;
                l
            }
        };
        attributes.push(Attribute { name: name.clone(), ty: *ty, location });
    }

    let mut varyings = v.varyings.clone();
    for x in &f.varyings {
        if !varyings.iter().any(|y| y.1 == x.1) { varyings.push(x.clone()); }
    }
    Ok(Program {
        vertex: emit(&v, true, &uniforms, &attributes, &varyings),
        fragment: emit(&f, false, &uniforms, &attributes, &varyings),
        uniforms,
        attributes,
        block: block.max(16),
        samplers,
    })
}
