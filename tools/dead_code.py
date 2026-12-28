"""List the functions of libGame.so that nothing can reach, and write them as `drop` into game/patches.toml.

Uses the translator's own split into regions. Live from the start: what the host calls by name (JNI entry points and
symbols named in game/ or runtime/), every address named by the engine, the host or the patches, every code address
stored in data (vtables, GOT, init array), and code outside any function. Then everything a live region branches to,
takes the address of, or runs into. Usage: python tools/dead_code.py <libGame.so>
"""
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / '.tools' / 'py'), str(ROOT / 'translator')]
import lift  # noqa: E402

PATCH_FILE = ROOT / 'game' / 'patches.toml'
BLOCK = re.compile(r'# unreachable functions \(tools/dead_code\.py\)\r?\ndrop = \[.*?\r?\n\]\r?\n'
                   r'|# dvDebug functions nothing can reach \(tools/dead_code\.py\)\r?\ndrop = \[.*?\r?\n\]\r?\n', re.S)


def main():
    mod = lift.Module(sys.argv[1], 'G', 0x200000000)
    patches = BLOCK.sub('', PATCH_FILE.read_bytes().decode())
    sources = [p.read_text(errors='replace') for d in ('engine/src', 'game', 'runtime') for p in (ROOT / d).rglob('*')
               if p.suffix in ('.rs', '.c', '.h')]
    words_in_sources = set(re.findall(r'[A-Za-z_]\w*', '\n'.join(sources)))

    def resolve(t):
        p = mod.plt.get(t)
        return p[1] if p and p[0] == 'int' else t

    found = re.search(r'^replaced = \[(.*?)\]', patches, re.M | re.S)
    replaced = {int(x, 16) for x in re.findall(r'0x[0-9a-f]+', found[1])} if found else set()  # bodies not translated
    off = re.search(r'^stub = \[(.*?)\]', patches, re.M | re.S)  # their bodies are not translated either
    replaced |= {int(x, 16) for x in re.findall(r'0x[0-9a-f]+', off[1])} if off else set()
    live, todo = set(), []

    def mark(t):
        r = mod.region_of(resolve(t))
        if r and r[0] not in live:
            live.add(r[0])
            todo.append(r)

    # relocations that put a code address into data; not the PLT slots (type 1026): only their stub reads them, and
    # branches to a stub are followed to its target below
    for r in mod.elf.get_section_by_name('.rela.dyn').iter_relocations():
        kind = r['r_info_type']
        if kind == 1027:
            mark(r['r_addend'])
        elif kind in (257, 1025):
            s = mod.sym_by_index[r['r_info_sym']]
            if s['st_shndx'] != 'SHN_UNDEF' and s['st_info']['type'] == 'STT_FUNC':
                mark(s['st_value'] + r['r_addend'])
    for sec in mod.elf.iter_sections():
        if sec['sh_type'] in ('SHT_PROGBITS', 'SHT_INIT_ARRAY', 'SHT_FINI_ARRAY') and sec['sh_flags'] & 2 \
                and not sec['sh_flags'] & 4:
            data = sec.data()
            for (v,) in struct.iter_unpack('<Q', data[:len(data) // 8 * 8]):
                if mod.lo <= v < mod.hi and v % 4 == 0:
                    mark(v)
    for a, name in mod.func_syms.items():
        if name.startswith(('Java_', 'JNI_')) or name in words_in_sources:
            mark(a)
    for text in sources + [patches]:
        for x in re.findall(r'(?:0x|G_)([0-9a-fA-F]{6,7})\b', text):
            a = int(x, 16)
            if mod.lo <= a < mod.hi:
                mark(a)
    for a, _ in mod.gap_regions:
        mark(a)

    while todo:
        a, e = todo.pop()
        if a in replaced:
            continue
        pages, last = {}, None
        for addr in range(a, e, 4):
            mn, ops = mod.insns[addr]
            last = mn
            if mn in lift.BRANCHES or mn.startswith('b.'):
                mark(int(ops.rsplit('#', 1)[1], 0))
            elif mn == 'adr':
                mark(int(ops.rsplit('#', 1)[1], 0))
            elif mn == 'adrp':
                reg, value = ops.split(', #')
                pages[reg] = int(value, 0)
            elif mn == 'add':
                parts = ops.split(', ')
                if len(parts) == 3 and parts[1] in pages and parts[2].startswith('#'):
                    t = pages[parts[1]] + int(parts[2][1:], 0)
                    if mod.in_exec(t) and t % 4 == 0:
                        mark(t)
        if last not in lift.TERMINATORS and e in mod.insns:
            mark(e)

    dead = [(a, e) for a, e in mod.regions if a not in live and a not in mod.plt]
    size = sum(e - a for a, e in dead) // 4
    print('%d regions, %d unreachable, %d of %d instructions' % (len(mod.regions), len(dead), size, len(mod.insns)))
    starts = [a for a, _ in dead]
    rows = ['    ' + ' '.join('0x%x,' % a for a in starts[i:i + 12]) for i in range(0, len(starts), 12)]
    nl = '\r\n' if '\r\n' in patches else '\n'
    block = nl.join(['# unreachable functions (tools/dead_code.py)', 'drop = ['] + rows + [']', ''])
    PATCH_FILE.write_bytes(patches.replace('[G]' + nl, '[G]' + nl + block, 1).encode())


main()
