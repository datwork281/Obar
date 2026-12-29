"""Makes the typefaces in crates/compose/res out of the variable files of github.com/google/fonts, with fonttools: python makefonts.py <in> <out> <repo>"""
import sys
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset
src, out, repo = sys.argv[1:4]
own = {w: TTFont(f'{repo}/crates/compose/res/ObarSans-{w}.ttf') for w in ('Regular', 'SemiBold')}
signs = sorted(own['Regular'].getBestCmap())
words = ''.join(l.replace(' = ', '') for l in open(f'{repo}/crates/core/src/lang/vi.txt', encoding='utf8') if not l.startswith('#'))
def width(f):
    m, h = f.getBestCmap(), f['hmtx']; up = f['head'].unitsPerEm
    return sum(h[m[ord(c)]][0] for c in words if ord(c) in m) / up
def cap(f):
    g = f['glyf'][f.getBestCmap()[ord('H')]]; return g.yMax / f['head'].unitsPerEm
for name in ('Inter', 'Nunito', 'Lexend', 'Montserrat'):
    for style, weight in (('Regular', 400), ('SemiBold', 600)):
        f = TTFont(f'{src}/{name}.ttf')
        axes = {'wght': weight}
        if any(a.axisTag == 'opsz' for a in f['fvar'].axes): axes['opsz'] = 14
        f = instantiateVariableFont(f, axes)
        # Figures of equal width, whoever asks for them or not.
        look = [l for r in f['GSUB'].table.FeatureList.FeatureRecord if r.FeatureTag == 'tnum' for l in r.Feature.LookupListIndex]
        swap = {}
        for i in look:
            for t in f['GSUB'].table.LookupList.Lookup[i].SubTable:
                t = getattr(t, 'ExtSubTable', t); swap.update(getattr(t, 'mapping', {}))
        for t in f['cmap'].tables:
            for c in range(0x30, 0x3a):
                if c in t.cmap: t.cmap[c] = swap.get(t.cmap[c], t.cmap[c])
        o = subset.Options(); o.layout_features = ['ccmp', 'locl', 'kern', 'mark', 'mkmk']; o.name_IDs = ['*']; o.notdef_outline = True; o.hinting = False; o.glyph_names = False
        s = subset.Subsetter(o); s.populate(unicodes=signs); s.subset(f)
        ref = own[style]
        k = min(1.0, width(ref) / width(f))
        up = f['head'].unitsPerEm
        if k < 0.995:
            scale_upem(f, round(up * k)); f['head'].unitsPerEm = up
        m, met, gl = f.getBestCmap(), f['hmtx'], f['glyf']
        figs = [m[c] for c in range(0x30, 0x3a)]
        if len({met[g][0] for g in figs}) > 1:
            wide = sorted(met[g][0] for g in figs)[-2]
            for g in figs:
                adv, lsb = met[g]; by = (wide - adv) // 2
                if gl[g].isComposite():
                    for c in gl[g].components: c.x += by
                else: gl[g].coordinates.translate((by, 0))
                gl[g].recalcBounds(gl); met[g] = (wide, lsb + by)
        # As high as the usual one, with the capitals in the same place between top and bottom.
        rh = ref['hhea']; ru = ref['head'].unitsPerEm; tall = (rh.ascent - rh.descent) / ru; shift = (rh.ascent + rh.descent) / ru - cap(ref) + cap(f)
        asc, desc = round((tall + shift) / 2 * up), round((tall - shift) / 2 * up)
        h, w = f['hhea'], f['OS/2']
        h.ascent, h.descent, h.lineGap = asc, -desc, 0
        w.sTypoAscender, w.sTypoDescender, w.sTypoLineGap, w.usWinAscent, w.usWinDescent = asc, -desc, 0, asc, desc
        w.usWeightClass = weight; w.fsSelection = (w.fsSelection & ~0x21) | 0x40
        fam = f'Obar {name}'; n = f['name']
        keep = {r.nameID: r.toUnicode() for r in n.names if r.nameID in (0, 9, 11, 13, 14)}
        n.names = []
        ids = {**keep, 1: fam if weight == 400 else f'{fam} {style}', 2: 'Regular', 3: f'{fam} {style}', 4: f'{fam} {style}', 5: 'Version 1.0', 6: f'Obar{name}-{style}'}
        if weight != 400: ids.update({16: fam, 17: style})
        for i, t in ids.items(): n.setName(t, i, 3, 1, 0x409)
        if 'STAT' in f: del f['STAT']
        f.save(f'{out}/{name}-{style}.ttf')
        g = TTFont(f'{out}/{name}-{style}.ttf'); m = g.getBestCmap()
        print(name, style, 'scale %.3f' % k, 'width %.3f' % (width(g) / width(ref)), 'digits', {g['hmtx'][m[c]][0] for c in range(0x30, 0x3a)}, 'missing', [hex(c) for c in signs if c not in m], asc, desc, 'cap %.3f' % cap(g))
