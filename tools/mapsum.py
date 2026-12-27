"""Where the program's bytes come from: sums of the linker's map by archive/object, for text, rodata, data, bss."""
import re, sys, collections
sys.stdout.reconfigure(encoding='utf-8')
p = sys.argv[1]  # app.map; a second argument names an archive to open up, a third how many lines
want = sys.argv[2] if len(sys.argv) > 2 else None
kinds = ('.text', '.rodata', '.data', '.bss')
tot = collections.defaultdict(lambda: collections.Counter())
sect = None
started = False
line_re = re.compile(r'^ (\.[\w.$\-<>:,*\[\]() ]+?|COMMON)?\s+0x([0-9a-f]+)\s+0x([0-9a-f]+) (.+)$')
pend = None
out = None
for raw in open(p, encoding='utf-8', errors='replace'):
    l = raw.rstrip('\n')
    if l.startswith('Linker script and memory map'): started = True; continue
    if not started: continue
    m = re.match(r'^(\.[\w.]+)(\s|$)', l)
    if m: out = m.group(1); pend = None; continue
    if out not in kinds: continue
    if l.startswith(' .') or l.startswith(' COMMON'):
        t = l.split()
        if len(t) == 1: pend = t[0]; continue
        if len(t) >= 4 and t[1].startswith('0x'):
            size, src = int(t[2], 16), ' '.join(t[3:])
        else: pend = t[0]; continue
    elif pend and l.startswith('                '):
        t = l.split()
        if len(t) >= 3 and t[0].startswith('0x') and t[1].startswith('0x'): size, src = int(t[1], 16), ' '.join(t[2:])
        else: pend = None; continue
        pend = None
    else: continue
    if size == 0: continue
    a = re.search(r'([^/\\]+)\.a[:(](?:([^)]*))\)?', src)
    if a: name, obj = a.group(1), a.group(2)
    else: name, obj = 'objects', re.split(r'[\\/]', src)[-1]
    if want:
        if name != want: continue
        name = obj
    tot[name][out] += size
rows = sorted(tot.items(), key=lambda x: -sum(x[1].values()))
print(f"{'KB':>44} " + ' '.join(f'{k:>8}' for k in kinds) + '      all')
for n, c in rows[:int(sys.argv[3]) if len(sys.argv) > 3 else 45]:
    print(f'{n[:44]:>44} ' + ' '.join(f'{c[k]/1024:8.0f}' for k in kinds) + f' {sum(c.values())/1024:8.0f}')
s = collections.Counter()
for c in tot.values(): s.update(c)
print(f"{'sum':>44} " + ' '.join(f'{s[k]/1024:8.0f}' for k in kinds) + f' {sum(s.values())/1024:8.0f}')
