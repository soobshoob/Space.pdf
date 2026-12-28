# Знак и надпись Space.pdf: вектор, значок программы, ico. Запуск из папки app: python3 gen/logo.py
import io, cairosvg
from PIL import Image
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
INK, PAPER, BLUE, GLOW = '#17181a', '#eceded', '#2c62e8', '#568cff'   # чернила, светлый текст, синий на белом, синий на тёмном

def mark(x, y, s, arm, t, r):
    """Четыре угла рамки со стороной s: длина руки arm, толщина t, внешний радиус r."""
    q = r - t; one = lambda sx, sy, ox, oy: (lambda X, Y, f: f'M{X(0)} {Y(arm)}V{Y(r)}A{r} {r} 0 0 {f} {X(r)} {Y(0)}H{X(arm)}V{Y(t)}H{X(r)}A{q} {q} 0 0 {1-f} {X(t)} {Y(r)}V{Y(arm)}Z')(
        lambda v: round(ox + sx * v, 3), lambda v: round(oy + sy * v, 3), 1 if sx * sy > 0 else 0)
    return one(1, 1, x, y) + one(-1, 1, x + s, y) + one(-1, -1, x + s, y + s) + one(1, -1, x, y + s)

M = mark(0, 0, 96, 32, 12, 19)
def word(size, x, base):
    f = instantiateVariableFont(TTFont('ui/onest-latin.woff2'), {'wght': 540}); g, cm, k = f.getGlyphSet(), f.getBestCmap(), size / f['head'].unitsPerEm; out = []
    for ch in 'Space.pdf':
        p = SVGPathPen(g, ntos=lambda v: f'{v:.2f}'.rstrip('0').rstrip('.')); g[cm[ord(ch)]].draw(TransformPen(p, (k, 0, 0, -k, x, base))); out.append(p.getCommands()); x += g[cm[ord(ch)]].width * k - size * .012
    return ''.join(out), x
W, end = word(84, 124, 77)
def save(name, vb, body): open(f'brand/{name}.svg', 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}">{body}</svg>\n')
for n, c, t in (('light', BLUE, INK), ('dark', GLOW, PAPER)):
    save(f'space-pdf-logo-{n}', f'0 0 {round(end + 5)} 100', f'<path fill="{c}" d="{M}" transform="translate(0 2)"/><path fill="{t}" d="{W}"/>')
    save(f'space-pdf-mark-{n}', '0 0 96 96', f'<path fill="{c}" d="{M}"/>')
big = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><rect x="24" y="24" width="464" height="464" rx="112" fill="{INK}"/><path fill="{GLOW}" d="{mark(124, 124, 264, 88, 34, 54)}"/></svg>'
open('icons/icon.svg', 'w').write(big)
cairosvg.svg2png(big.encode(), write_to='icons/icon.png', output_width=512, output_height=512)
# мелкие размеры рисуются по пикселям: плитка во весь квадрат, скобки толще
small = {16: (2, 12, 4, 2, 3), 20: (3, 14, 5, 2, 3), 24: (3, 18, 6, 3, 4), 32: (4, 24, 8, 3, 5), 40: (6, 28, 9, 4, 6), 48: (8, 32, 11, 4, 7)}
def png(n):
    if n not in small: return Image.open(io.BytesIO(cairosvg.svg2png(big.encode(), output_width=n, output_height=n))).convert('RGBA')
    o, s, a, t, r = small[n]
    return Image.open(io.BytesIO(cairosvg.svg2png(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}"><rect width="{n}" height="{n}" rx="{n*.23}" fill="{INK}"/><path fill="{GLOW}" d="{mark(o, o, s, a, t, r)}"/></svg>'.encode(), output_width=n, output_height=n))).convert('RGBA')
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]; ims = {n: png(n) for n in sizes}
ims[256].save('icons/icon.ico', sizes=[(n, n) for n in sizes], append_images=[ims[n] for n in sizes[:-1]])
print('MARK', M)

# Значок PDF-файлов: лист с загнутым углом, строки и маленький знак программы в углу. Каждый мелкий размер стоит по пикселям.
def leaf(n, x, y, w, h, r, f, rows, b, k):
    """Лист x y w h, скругление r, загиб f; rows: строки (x, y, ширина, толщина); b: знак (x, y, сторона); k: его рамка (отступ, сторона, рука, толщина, радиус)."""
    e = 1 if n < 64 else n / 96; q = e / 2; X, Y, R, H = x + q, y + q, x + w - q, y + h - q
    page = f'M{X + r} {Y}H{R - f}L{R} {Y + f}V{H - r}A{r} {r} 0 0 1 {R - r} {H}H{X + r}A{r} {r} 0 0 1 {X} {H - r}V{Y + r}A{r} {r} 0 0 1 {X + r} {Y}Z'
    fold = f'M{R - f} {Y}V{Y + f - r / 2}A{r / 2} {r / 2} 0 0 0 {R - f + r / 2} {Y + f}H{R}Z'
    bx, by, bs = b; o, s, a, t, c = k
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}"><defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#eef1f5"/></linearGradient></defs>'
        f'<path d="{page}" fill="url(#p)" stroke="#a9b0ba" stroke-width="{e}" stroke-linejoin="round"/><path d="{fold}" fill="#d3d9e1" stroke="#a9b0ba" stroke-width="{e}" stroke-linejoin="round"/>'
        + ''.join(f'<rect x="{l}" y="{m}" width="{u}" height="{v}" rx="{v / 2 if n > 32 else 0}" fill="#b9c0ca"/>' for l, m, u, v in rows)
        + f'<rect x="{bx}" y="{by}" width="{bs}" height="{bs}" rx="{bs * .24}" fill="{INK}"/><path fill="{GLOW}" d="{mark(bx + o, by + o, s, a, t, c)}"/></svg>')
def grow(m):
    g = lambda *v: tuple(i * m for i in v)
    return leaf(int(64 * m), *g(8, 2, 48, 60, 4, 14), [g(16, 14, 18, 3), g(16, 22, 32, 3), g(16, 30, 32, 3), g(16, 38, 12, 3), g(16, 46, 12, 3)], g(32, 37, 21), g(4.8, 11.4, 3.8, 1.6, 2.4))
leaves = {
    16: leaf(16, 1, 0, 13, 16, 1, 4, [(3, 3, 5, 1), (3, 5, 8, 1)], (4, 6, 9), (2, 5, 2, 1, 1)),
    20: leaf(20, 2, 0, 16, 20, 1.5, 5, [(5, 4, 5, 1), (5, 6, 10, 1)], (7, 9, 9), (2, 5, 2, 1, 1)),
    24: leaf(24, 3, 0, 18, 24, 1.5, 6, [(6, 5, 6, 1), (6, 8, 12, 1), (6, 11, 3, 1)], (9, 11, 10), (2, 6, 2, 1, 1.5)),
    32: leaf(32, 4, 1, 24, 30, 2, 7, [(8, 7, 8, 2), (8, 11, 16, 2), (8, 15, 5, 2)], (13, 16, 13), (3, 7, 2.5, 1, 1.5)),
    40: leaf(40, 5, 1, 30, 38, 2.5, 9, [(10, 9, 11, 2), (10, 14, 20, 2), (10, 19, 5, 2), (10, 24, 5, 2)], (17, 21, 15), (3.5, 8, 3, 1.3, 2)),
    48: leaf(48, 6, 1, 36, 46, 3, 11, [(12, 11, 13, 2), (12, 17, 24, 2), (12, 23, 7, 2), (12, 29, 7, 2)], (21, 25, 18), (4, 10, 3.5, 1.5, 2.3)),
    64: grow(1), 128: grow(2), 256: grow(4)}
open('icons/pdf-file.svg', 'w').write(leaves[256])
fs = {n: Image.open(io.BytesIO(cairosvg.svg2png(v.encode(), output_width=n, output_height=n))).convert('RGBA') for n, v in leaves.items()}
fs[256].save('icons/pdf-file.ico', sizes=[(n, n) for n in fs], append_images=[fs[n] for n in fs if n != 256])

# Сборка для проб «Space.pdf Dev»: тот же знак, но тёмный на оранжевом, чтобы на панели задач её нельзя было спутать с рабочей.
WARM = '#ff9d4d'; swap = lambda v: v.replace(INK, '@').replace(GLOW, INK).replace('@', WARM)
def pngd(n):
    v = big if n not in small else (lambda o, s, a, t, r: f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}"><rect width="{n}" height="{n}" rx="{n*.23}" fill="{INK}"/><path fill="{GLOW}" d="{mark(o, o, s, a, t, r)}"/></svg>')(*small[n])
    return Image.open(io.BytesIO(cairosvg.svg2png(swap(v).encode(), output_width=n, output_height=n))).convert('RGBA')
pngd(512).save('icons/dev.png'); ds = {n: pngd(n) for n in sizes}
ds[256].save('icons/dev.ico', sizes=[(n, n) for n in sizes], append_images=[ds[n] for n in sizes[:-1]])
