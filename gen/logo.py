# Значки и логотипы Space.pdf. Рисунок программы готовый, общий для семьи Space, и лежит в brand/family/: здесь он не рисуется,
# а только раскладывается по местам. Своими остаются надпись логотипа, значок PDF-файлов и оранжевый значок сборки Dev.
# Запуск из корня: python3 gen/logo.py
import io, re, shutil, cairosvg
from PIL import Image
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
INK, PAPER, WARM = '#17181a', '#eceded', '#ff9d4d'   # чернила, светлый текст, оранжевый Dev
F = 'brand/family/space-pdf'
SVG = open(F + '.svg').read(); DEFS = re.search(r'<defs>.*?</defs>', SVG)[0]; MARK = re.search(r'<path fill="url\(#s\)" d="([^"]+)"', SVG)[1]   # рисунок в поле 512
shutil.copy(F + '.svg', 'icons/icon.svg'); shutil.copy(F + '.png', 'icons/icon.png'); shutil.copy(F + '.ico', 'icons/icon.ico')
shutil.copy(F + '.svg', 'ui/space-pdf.svg')

def word(size, x, base):
    f = instantiateVariableFont(TTFont('ui/onest-latin.woff2'), {'wght': 540}); g, cm, k = f.getGlyphSet(), f.getBestCmap(), size / f['head'].unitsPerEm; out = []
    for ch in 'Space.pdf':
        p = SVGPathPen(g, ntos=lambda v: f'{v:.2f}'.rstrip('0').rstrip('.')); g[cm[ord(ch)]].draw(TransformPen(p, (k, 0, 0, -k, x, base))); out.append(p.getCommands()); x += g[cm[ord(ch)]].width * k - size * .012
    return ''.join(out), x
W, end = word(84, 124, 77)
def save(name, vb, body): open(f'brand/{name}.svg', 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}">{body}</svg>\n')
for n, t in (('light', INK), ('dark', PAPER)):
    # Знак 96 на 96 вплотную: в исходнике вокруг него поле 16 из 512.
    save(f'space-pdf-logo-{n}', f'0 0 {round(end + 5)} 100', f'{DEFS}<path fill="url(#s)" d="{MARK}" transform="translate(-3.2 -1.2) scale(.2)"/><path fill="{t}" d="{W}"/>')
    shutil.copy(F + '.svg', f'brand/space-pdf-mark-{n}.svg')

# «Space.pdf Dev»: тот же рисунок, но оранжевый, чтобы на панели задач его нельзя было спутать с рабочей программой. Края каждого размера берутся из готового белого значка.
def tint(im):
    a = im.convert('RGBA').getchannel('A'); o = Image.new('RGBA', im.size, WARM); o.putalpha(a); return o
def frames(f):
    i = Image.open(f); out = {}
    for n in sorted(i.info['sizes']): i = Image.open(f); i.size = n; out[n[0]] = i.convert('RGBA')
    return out
def ico(f, fs): m = max(fs); fs[m].save(f, sizes=[(n, n) for n in fs], append_images=[fs[n] for n in fs if n != m])
tint(Image.open(F + '-white.png')).save('icons/dev.png'); ico('icons/dev.ico', {n: tint(i) for n, i in frames(F + '-white.ico').items()})

# Значок PDF-файлов: лист с загнутым углом, строки и знак программы в цветах семьи. Каждый мелкий размер стоит по пикселям.
def mark(x, y, s, arm, t, r):
    """Четыре угла рамки со стороной s: длина руки arm, толщина t, внешний радиус r."""
    q = r - t; one = lambda sx, sy, ox, oy: (lambda X, Y, f: f'M{X(0)} {Y(arm)}V{Y(r)}A{r} {r} 0 0 {f} {X(r)} {Y(0)}H{X(arm)}V{Y(t)}H{X(r)}A{q} {q} 0 0 {1-f} {X(t)} {Y(r)}V{Y(arm)}Z')(
        lambda v: round(ox + sx * v, 3), lambda v: round(oy + sy * v, 3), 1 if sx * sy > 0 else 0)
    return one(1, 1, x, y) + one(-1, 1, x + s, y) + one(-1, -1, x + s, y + s) + one(1, -1, x, y + s)

def leaf(n, x, y, w, h, r, f, rows, b, k):
    """Лист x y w h, скругление r, загиб f; rows: строки (x, y, ширина, толщина); b: знак (x, y, сторона); k: его рамка (рука, толщина, радиус) или None, тогда берётся сам рисунок семьи."""
    e = 1 if n < 64 else n / 96; q = e / 2; X, Y, R, H = x + q, y + q, x + w - q, y + h - q
    page = f'M{X + r} {Y}H{R - f}L{R} {Y + f}V{H - r}A{r} {r} 0 0 1 {R - r} {H}H{X + r}A{r} {r} 0 0 1 {X} {H - r}V{Y + r}A{r} {r} 0 0 1 {X + r} {Y}Z'
    fold = f'M{R - f} {Y}V{Y + f - r / 2}A{r / 2} {r / 2} 0 0 0 {R - f + r / 2} {Y + f}H{R}Z'
    bx, by, bs = b; z = bs / 480; g = DEFS.replace('<defs>', '').replace('</defs>', '')
    sign = f'<path fill="url(#s)" d="{MARK}" transform="translate({bx - 16 * z} {by - 16 * z}) scale({z})"/>' if k is None else f'<path fill="url(#s)" d="{mark(bx, by, bs, *k)}"/>'
    if k: g = re.sub(r'x1="[^"]+" y1="[^"]+" x2="[^"]+" y2="[^"]+"', f'x1="{bx}" y1="{by}" x2="{bx + bs}" y2="{by + bs}"', g)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}"><defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#eef1f5"/></linearGradient>{g}</defs>'
        f'<path d="{page}" fill="url(#p)" stroke="#a9b0ba" stroke-width="{e}" stroke-linejoin="round"/><path d="{fold}" fill="#d3d9e1" stroke="#a9b0ba" stroke-width="{e}" stroke-linejoin="round"/>'
        + ''.join(f'<rect x="{l}" y="{m}" width="{u}" height="{v}" rx="{v / 2 if n > 32 else 0}" fill="#b9c0ca"/>' for l, m, u, v in rows)
        + sign + '</svg>')
def grow(m):
    g = lambda *v: tuple(i * m for i in v)
    return leaf(int(64 * m), *g(8, 2, 48, 60, 4, 14), [g(16, 14, 18, 3), g(16, 22, 32, 3), g(16, 30, 32, 3), g(16, 38, 12, 3), g(16, 46, 12, 3)], g(32, 37, 20), None)
leaves = {
    16: leaf(16, 1, 0, 13, 16, 1, 4, [(3, 3, 5, 1), (3, 5, 8, 1)], (5, 7, 8), (3, 1.5, 2)),
    20: leaf(20, 2, 0, 16, 20, 1.5, 5, [(5, 4, 5, 1), (5, 6, 10, 1)], (7, 9, 9), (3, 2, 3)),
    24: leaf(24, 3, 0, 18, 24, 1.5, 6, [(6, 5, 6, 1), (6, 8, 12, 1), (6, 11, 3, 1)], (9, 12, 10), (4, 2, 3)),
    32: leaf(32, 4, 1, 24, 30, 2, 7, [(8, 7, 8, 2), (8, 11, 16, 2), (8, 15, 5, 2)], (14, 16, 12), (5, 2, 4)),
    40: leaf(40, 5, 1, 30, 38, 2.5, 9, [(10, 9, 11, 2), (10, 14, 20, 2), (10, 19, 5, 2), (10, 24, 5, 2)], (18, 21, 15), (6, 2, 4.5)),
    48: leaf(48, 6, 1, 36, 46, 3, 11, [(12, 11, 13, 2), (12, 17, 24, 2), (12, 23, 7, 2), (12, 29, 7, 2)], (21, 26, 18), (7, 3, 5.5)),
    64: grow(1), 128: grow(2), 256: grow(4)}
open('icons/pdf-file.svg', 'w').write(leaves[256])
fs = {n: Image.open(io.BytesIO(cairosvg.svg2png(v.encode(), output_width=n, output_height=n))).convert('RGBA') for n, v in leaves.items()}
ico('icons/pdf-file.ico', fs)

