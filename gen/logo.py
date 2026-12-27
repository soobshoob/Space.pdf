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
