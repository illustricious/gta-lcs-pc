"""Build the statically recompiled game: lift -> glue -> compile -> link.

Usage: python build.py [--jobs N] [--no-lift] [--force-lift] [--opt O2]
       [--libs DIR] [--out DIR] [--exe PATH] [--llvm DIR] [--icon-res DIR]
Output: build/lcs.exe (or --exe).  --llvm may point at Visual Studio's LLVM (MSVC target) or at an
llvm-mingw bin folder; the installer uses llvm-mingw to build the game on the player's PC from the
libraries copied off their own phone.
"""
import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent
RUNTIME = ROOT / 'runtime'  # generic Android-on-host runtime
GAME = ROOT / 'game'  # LCS-specific host code (needs the 2.4.379 binary layout)
PLATFORM = RUNTIME / 'platform' / ('win' if os.name == 'nt' else 'posix')
RT_DIRS = [RUNTIME, PLATFORM, GAME]
OUT = ROOT / 'build' / 'recomp'
LIBS = ROOT / 'local' / 'extracted' / 'split_config.arm64_v8a' / 'lib' / 'arm64-v8a'
LLVM = Path(r'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\Llvm\x64\bin')
EXE = ROOT / 'build' / 'lcs.exe'
ICON_RES = ROOT / 'local' / 'extracted' / 'base' / 'res'


POSIX = os.name != 'nt'  # Linux; the Win32 calls of the host code go through platform/posix/compat


def mingw():
    return (LLVM / 'x86_64-w64-mingw32-clang.exe').exists()
SDL = ROOT / '.tools' / 'sdl3' / 'SDL3-3.4.18'
# (prefix, library, fixed load base).  Load/initialisation order is this order.
MODULES = [
    ('O', 'libopenal.so', 0x210000000),
    ('G', 'libGame.so', 0x200000000),
]
CFLAGS = ['-march=haswell', '-ffp-contract=off', '-fno-strict-aliasing', '-fwrapv', '-w', '-fno-stack-protector',
          '-I', str(RUNTIME), '-I', str(SDL / 'include')]


def run(cmd, **kw):
    r = subprocess.run(cmd, **kw)
    if r.returncode:
        sys.exit('command failed: %s' % ' '.join(map(str, cmd[:6])))


# Exported from Rust but only wrapping the recompiled original (CCamera::Process, the CHud draw parts, wheel forces): not rewritten.
WRAPPERS = {0x463948, 0x46585c, 0x328188, 0x4a4408, 0x4a3c40, 0x483a98, 0x47db64, 0x483db0, 0x482950, 0x482b48, 0x483364, 0x4f7414, 0x4f7aa4}


def ported_addresses():
    """libGame addresses that engine/src rewrites in Rust. Empty without the sources (the installer)."""
    ported = set()
    for rs in (ROOT / 'engine' / 'src').rglob('*.rs'):
        src = rs.read_text()
        ported |= {int(a, 16) for a in re.findall(r'(?:extern "C" fn |vector_result!\(|physical!\(|query!\(|change!\(|change_at!\(|out16!\(|scalar!\(|no_return!\(|with_result!\(|velocity_callback!\(|query32!\(|query_ptr!\(|indexed!\(|single!\(|count!\(|total!\(|create!\(|set!\(|add!\(|effect!\(|get!\(|is_model!\(|flag!\(|required!\(|query64!\()\s*G_([0-9a-f]+)[(,]', src)}
        for pair in re.findall(r'\bpooled!\(G_([0-9a-f]+), G_([0-9a-f]+)', src):  # operator new and delete
            ported |= {int(a, 16) for a in pair}
        for body in re.findall(r'\bempty!\((.*?)\);', src, re.S):  # pairs of port and original
            ported |= {int(a, 16) for a in re.findall(r'G_([0-9a-f]+) G_', body)}
        for body in re.findall(r'\brc_write! \{(.*?)\n\}', src, re.S):  # port: size, class
            ported |= {int(a, 16) for a in re.findall(r'G_([0-9a-f]+):', body)}
    ported -= WRAPPERS
    return ported


def lift_stamp(lib, prefix, base):
    """Everything a module's translation depends on: the library, the translator, its patches and entries."""
    h = hashlib.sha1(('%s %x' % (prefix, base)).encode())
    for path in (LIBS / lib, ROOT / 'translator' / 'lift.py', ROOT / 'translator' / 'a64.py', GAME / 'patches.toml',
                 ROOT / 'translator' / ('entries_%s.txt' % prefix)):
        h.update(path.read_bytes() if path.exists() else b'-')
    return h.hexdigest()


def lift(force=False):
    env = dict(os.environ)
    if not POSIX:  # .tools/py holds Windows wheels; on Linux install python3-capstone
        env['PYTHONPATH'] = str(ROOT / '.tools' / 'py')
    (OUT).mkdir(parents=True, exist_ok=True)
    for prefix, lib, base in MODULES:
        stamp, stamp_file = lift_stamp(lib, prefix, base), OUT / prefix / 'lift.stamp'
        if not force and stamp_file.exists() and stamp_file.read_text() == stamp and (OUT / prefix / ('%s_table.c' % prefix)).exists():
            print('%s: translation is up to date' % lib)
            continue
        stamp_file.unlink(missing_ok=True)  # an interrupted translation must not look finished
        run([sys.executable, str(ROOT / 'translator' / 'lift.py'), str(LIBS / lib), str(OUT / prefix), '--prefix', prefix,
             '--base', hex(base), '--patches', str(GAME / 'patches.toml'), '--entries', str(ROOT / 'translator' / ('entries_%s.txt' % prefix))], env=env)
        stamp_file.write_text(stamp)


def port_table():
    """The Rust ports and the originals they replace, for LCS_RS_OFF (game/ports_off.c)."""
    patches = (GAME / 'patches.toml').read_text()
    hooked = set()
    for block in re.findall(r'^\s*hooks\s*=\s*\[(.*?)^\s*\]', patches, re.S | re.M):
        hooked |= {int(a, 16) for a in re.findall(r'0x([0-9a-fA-F]+)', re.sub(r'#.*', '', block))}
    ports = sorted(ported_addresses() & hooked)
    out = ['/* Generated by build.py. */', '#include "recomp.h"']
    out += ['void G_%x(CPU *c);\nvoid G_%x_orig(CPU *c);' % (a, a) for a in ports]
    out.append('const struct RsPort { uint32_t address; void (*port)(CPU *); void (*orig)(CPU *); } rs_ports[] = {')
    out += ['    {0x%x, G_%x, G_%x_orig},' % (a, a, a) for a in ports]
    out.append('    {0, 0, 0}};')
    text = '\n'.join(out) + '\n'
    p = OUT / 'rs_ports.c'
    if not p.exists() or p.read_text() != text:
        p.write_text(text)


def glue():
    """Bind every imported function name to another module's export, a host shim, or a trap."""
    run([sys.executable, str(ROOT / 'translator' / 'gen_gl.py'), str(OUT / 'gl_shims.c')])
    host = set()
    for src in [s for d in RT_DIRS for s in d.glob('*.c')] + [OUT / 'gl_shims.c']:
        host |= set(re.findall(r'^IMP\((\w+)\)', src.read_text(), re.M))
    exports = {}
    imports = {}
    for prefix, _, _ in MODULES:
        for line in (OUT / prefix / ('%s_exports.txt' % prefix)).read_text().split('\n'):
            if line:
                name, addr = line.split()
                exports.setdefault(name, '%s_%s' % (prefix, addr))
        for line in (OUT / prefix / ('%s_imports.txt' % prefix)).read_text().split('\n'):
            if line.startswith('func '):
                imports.setdefault(line.split()[1], prefix)
    out = ['/* Generated by build.py: import binding. */', '#include "recomp.h"',
           'void rt_missing(CPU *c, const char *name);']
    missing = []
    for name in sorted(imports):
        if name in host:
            continue
        if name in exports:
            out.append('void %s(CPU *c);\nvoid imp_%s(CPU *c) { %s(c); }' % (exports[name], name, exports[name]))
        else:
            missing.append(name)
            out.append('void imp_%s(CPU *c) { rt_missing(c, "%s"); }' % (name, name))
    mods = ['typedef struct RtModuleDesc { const char *prefix, *file, *sha256; uint64_t base, text_lo, text_hi; '
            'const RtEntry *entries; unsigned entry_count; const RtImport *imports; } RtModuleDesc;']
    mods = []
    out[1] = '#include "rt.h"'
    for prefix, lib, base in MODULES:
        mods.append('extern const RtEntry %s_entries[]; extern const unsigned %s_entry_count; extern const RtImport %s_imports[]; '
                    'extern const char %s_sha256[]; extern const uint64_t %s_base, %s_text_lo, %s_text_hi;' % ((prefix,) * 7))
    mods.append('const RtFunc rt_missing_fns[] = {%s 0};' % ''.join('imp_%s, ' % n for n in missing))
    mods.append('unsigned rt_module_descs(RtModuleDesc *d) {')
    for i, (prefix, lib, base) in enumerate(MODULES):
        mods.append('    d[%d] = (RtModuleDesc){"%s", "%s", %s_sha256, %s_base, %s_text_lo, %s_text_hi, %s_entries, %s_entry_count, %s_imports};'
                    % (i, prefix, lib, prefix, prefix, prefix, prefix, prefix, prefix, prefix))
    mods.append('    return %d;\n}' % len(MODULES))
    text = '\n'.join(out + mods) + '\n'
    p = OUT / 'glue.c'
    if not p.exists() or p.read_text() != text:
        p.write_text(text)
    (OUT / 'missing_imports.txt').write_text('\n'.join(missing) + '\n')
    print('imports: %d names, %d host shims used, %d bound to modules, %d missing (trap on call)' % (
        len(imports), len(set(imports) & host), len([n for n in imports if n in exports and n not in host]), len(missing)))


def compile_all(jobs, opt):
    objdir = OUT / 'obj'
    objdir.mkdir(parents=True, exist_ok=True)
    clang = str(LLVM / 'clang.exe')
    flags = CFLAGS + ['-' + opt]
    if POSIX:
        clang = shutil.which('clang') or sys.exit('clang not found')
        flags += ['-D_GNU_SOURCE', '-DSDL_USE_BUILTIN_OPENGL_DEFINITIONS', '-D__stdcall=',
                  '-D__declspec(x)=__declspec_##x', '-D__declspec_noreturn=__attribute__((noreturn))',
                  '-D__declspec_dllimport=', '-I', str(PLATFORM / 'compat'), '-include', 'windows.h']
    if mingw():  # Windows 10 APIs (BCryptHash) and SDL's own GLES2 declarations (no Khronos headers)
        flags += ['-D_WIN32_WINNT=0x0A00', '-DSDL_USE_BUILTIN_OPENGL_DEFINITIONS']
    stamp = hashlib.sha1((' '.join(flags) + (RUNTIME / 'recomp.h').read_text()).encode()).hexdigest()[:12]
    sources = []
    for prefix, _, _ in MODULES:
        d = OUT / prefix
        sources += [(s, ['-I', str(d)]) for s in sorted(d.glob('*.c'))]
    sources += [(OUT / 'glue.c', []), (OUT / 'gl_shims.c', []), (OUT / 'rs_ports.c', [])]
    rt_headers = max(h.stat().st_mtime for d in RT_DIRS for h in d.glob('*.h'))
    # only game/ sees game/: the runtime must build without it (runtime/host_api.h)
    sources += [(s, ['-g'] + (['-I', str(GAME)] if d == GAME else [])) for d in RT_DIRS for s in sorted(d.glob('*.c'))]
    todo, objs = [], []
    for src, extra in sources:
        obj = objdir / ('%s.%s.obj' % (src.stem, stamp))
        objs.append(obj)
        dep = src.stat().st_mtime
        if src.parent in RT_DIRS:
            dep = max(dep, rt_headers)
        if not obj.exists() or obj.stat().st_mtime < dep:
            todo.append((src, obj, extra))
    live = {o.name for o in objs}
    for old in objdir.glob('*.obj'):
        if old.name not in live:
            old.unlink()
    t0 = time.time()
    failed = []

    def one(job):
        src, obj, extra = job
        r = subprocess.run([clang, '-c', *flags, *extra, '-o', str(obj), str(src)], capture_output=True, text=True)
        if r.returncode:
            failed.append((src, r.stderr[-3000:]))
            if obj.exists():
                obj.unlink()
        return src.name

    with ThreadPoolExecutor(jobs) as ex:
        for i, name in enumerate(ex.map(one, todo), 1):
            if i % 20 == 0 or i == len(todo):
                print('  compiled %d/%d (%.0fs)' % (i, len(todo), time.time() - t0), flush=True)
    if failed:
        for src, err in failed[:5]:
            print('FAILED', src, '\n', err)
        sys.exit(1)
    return objs, bool(todo)


def engine_lib():
    """Build the Rust engine crate (engine) for the toolchain in use. Without cargo (the installer),
    a prebuilt library from engine/prebuilt/<target>/ is used."""
    target = 'x86_64-pc-windows-gnu' if mingw() else 'x86_64-pc-windows-msvc'
    name = 'liblcs_engine.a' if mingw() else 'lcs_engine.lib'
    if POSIX:  # Rust target of the host: Linux or an Intel Mac
        target, name = ('x86_64-apple-darwin' if sys.platform == 'darwin' else 'x86_64-unknown-linux-gnu'), 'liblcs_engine.a'
    target = os.environ.get('LCS_RUST_TARGET', target)  # e.g. x86_64-pc-windows-gnullvm, when -gnu is not installed
    crate = ROOT / 'engine'
    cargo = shutil.which('cargo')
    if cargo and (crate / 'Cargo.toml').exists():
        run([cargo, 'build', '--release', '--quiet', '--target', target, '--manifest-path', str(crate / 'Cargo.toml'),
             '--target-dir', str(OUT / 'engine')])
        return OUT / 'engine' / target / 'release' / name
    lib = crate / 'prebuilt' / target / name
    if not lib.exists():
        sys.exit('cargo not found and no prebuilt engine library at %s' % lib)
    return lib


def link(objs, relink):
    exe = EXE
    exe.parent.mkdir(parents=True, exist_ok=True)
    engine = engine_lib()
    rc_dir = ROOT / 'game' / 'res'
    newest_res = max((f.stat().st_mtime for f in rc_dir.iterdir()), default=0) if rc_dir.exists() else 0
    newest_res = max(newest_res, engine.stat().st_mtime)
    if not relink and exe.exists() and exe.stat().st_mtime > newest_res:
        return exe
    res = []
    icon = OUT / 'res' / 'lcs.ico'
    r = subprocess.run([sys.executable, str(ROOT / 'tools' / 'make_icon.py'), str(ICON_RES), str(icon)])
    rc = OUT / 'res' / 'lcs.rc'
    if r.returncode == 0 and icon.exists():
        # icon, and the name Windows shows in Explorer, Task Manager and the taskbar
        rc.write_text('1 ICON "lcs.ico"\n1 VERSIONINFO\nFILEVERSION 0,3,0,0\nPRODUCTVERSION 0,3,0,0\nBEGIN\n BLOCK "StringFileInfo"\n BEGIN\n  BLOCK "040904B0"\n  BEGIN\n'
                      '   VALUE "FileDescription", "GTA Liberty City Stories PC"\n   VALUE "ProductName", "GTA Liberty City Stories PC"\n'
                      '   VALUE "FileVersion", "0.4.0"\n   VALUE "ProductVersion", "0.4.0"\n   VALUE "OriginalFilename", "lcs.exe"\n'
                      '  END\n END\n BLOCK "VarFileInfo"\n BEGIN\n  VALUE "Translation", 0x0409, 0x04B0\n END\nEND\n')
    if rc.exists() and mingw():
        resobj = OUT / 'lcs.res.o'
        run([str(LLVM / 'llvm-windres.exe'), '-O', 'coff', '-o', str(resobj), str(rc)], cwd=str(rc.parent))
        res = [str(resobj)]
    elif rc.exists():
        resobj = OUT / 'lcs.res'
        if not resobj.exists() or resobj.stat().st_mtime < max(f.stat().st_mtime for f in rc.parent.iterdir()):
            run([str(LLVM / 'llvm-rc.exe'), '/fo', str(resobj), str(rc)])
        res = [str(resobj)]
    if sys.platform == 'darwin':  # the Metal renderer (metal/) is a dylib of its own, loaded from next to the program
        cargo = shutil.which('cargo') or sys.exit('cargo is needed for the Metal renderer')
        run([cargo, 'build', '--release', '--quiet', '--target', 'x86_64-apple-darwin', '--manifest-path',
             str(ROOT / 'metal' / 'Cargo.toml'), '--target-dir', str(OUT / 'metal')])
        shutil.copy2(OUT / 'metal' / 'x86_64-apple-darwin' / 'release' / 'liblcs_metal.dylib', exe.parent)
    rsp = OUT / 'link.rsp'
    rsp.write_text('\n'.join('"%s"' % str(o).replace('\\', '/') for o in list(objs) + [engine]))
    if POSIX:  # SDL3 from the system (pkg-config), no icon, the stack is raised at run time (platform/posix/crash.c)
        pkg = subprocess.run(['pkg-config', '--libs', 'sdl3'], capture_output=True, text=True)
        sdl = pkg.stdout.split() if pkg.returncode == 0 else ['-lSDL3']
        extra = []
        if sys.platform == 'darwin':  # the main thread's 256 MiB stack (Linux raises it with setrlimit instead, platform/posix/crash.c)
            extra = ['-Wl,-stack_size,0x10000000']
        run([shutil.which('clang'), '-o', str(exe), '@' + str(rsp), *sdl, '-lm', '-lpthread', '-ldl', *extra])
        return exe
    if mingw():
        run([str(LLVM / 'clang.exe'), '-fuse-ld=lld', '-o', str(exe), '@' + str(rsp),
             '-L', str(SDL / 'lib' / 'x64'), '-lSDL3', '-lbcrypt', '-lsynchronization', '-lws2_32', '-lwinmm', '-luser32', '-lshell32',
             '-Wl,--stack,268435456', '-mwindows', '-static'] + res)
    else:
      run([str(LLVM / 'clang.exe'), '-fuse-ld=lld', '-g', '-o', str(exe), '@' + str(rsp),
         '-L', str(SDL / 'lib' / 'x64'), '-lSDL3', '-lbcrypt', '-lsynchronization', '-lws2_32', '-lwinmm', '-luser32', '-lshell32',
         '-Wl,/STACK:268435456', '-Wl,/MAP:' + str(ROOT / 'build' / 'lcs.map'), '-Wl,/DEBUG', '-Wl,/SUBSYSTEM:WINDOWS', '-Wl,/ENTRY:mainCRTStartup'] + res)
    dll = exe.parent / 'SDL3.dll'
    if not dll.exists():
        dll.write_bytes((SDL / 'lib' / 'x64' / 'SDL3.dll').read_bytes())
    return exe


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--jobs', type=int, default=os.cpu_count())
    ap.add_argument('--no-lift', action='store_true')
    ap.add_argument('--force-lift', action='store_true', help='translate even when nothing it depends on changed')
    ap.add_argument('--opt', default='O2')
    ap.add_argument('--libs'); ap.add_argument('--out'); ap.add_argument('--exe'); ap.add_argument('--llvm')
    ap.add_argument('--icon-res')
    args = ap.parse_args()
    global LIBS, OUT, EXE, LLVM, ICON_RES
    if args.libs: LIBS = Path(args.libs).resolve()
    if args.out: OUT = Path(args.out).resolve()
    if args.exe: EXE = Path(args.exe).resolve()
    elif POSIX: EXE = ROOT / 'build' / 'lcs'
    if args.llvm: LLVM = Path(args.llvm).resolve()
    if args.icon_res: ICON_RES = Path(args.icon_res).resolve()
    t0 = time.time()
    if not args.no_lift:
        lift(args.force_lift)
    glue()
    port_table()
    objs, changed = compile_all(args.jobs, args.opt)
    exe = link(objs, changed)
    print('built %s in %.0fs' % (exe, time.time() - t0))


if __name__ == '__main__':
    main()
