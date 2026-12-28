"""Genera el logo en la carpeta actual (geometria exacta, sin mascaras ni trazos)."""
from math import hypot
def offset(pts, d):
    """Desplaza una polilinea d px a su derecha, con uniones en inglete."""
    n = []
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        l = hypot(x1 - x0, y1 - y0); n.append(((y1 - y0) / l, -(x1 - x0) / l))
    out = [(pts[0][0] + n[0][0] * d, pts[0][1] + n[0][1] * d)]
    for i in range(1, len(pts) - 1):
        (ax, ay), (bx, by) = n[i - 1], n[i]; k = d / (1 + ax * bx + ay * by)
        out.append((pts[i][0] + (ax + bx) * k, pts[i][1] + (ay + by) * k))
    out.append((pts[-1][0] + n[-1][0] * d, pts[-1][1] + n[-1][1] * d))
    return out
def svg(name, body, box=256): open(name, 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {box} 256">{body}</svg>\n')
P = lambda d, f='#000': f'<path d="{d}" fill="{f}"/>'
def pulse_p(gap=20, stem=(50, 208), top=20, foot=236, r=78, spike=(48, 50), x=107):
    """P partida: palo (azul) cuyo latido entra en media pelota (naranja). Un solo hueco hace de contraforma."""
    cy = top + r; seam = [(x, 0), (x, cy - spike[1]), (x + spike[0], cy), (x, cy + spike[1]), (x, 256)]
    L, R = offset(seam, -gap / 2), offset(seam, gap / 2); f = lambda pts: 'L'.join(f'{a:g} {b:g}' for a, b in ((round(a, 2), round(b, 2)) for a, b in pts))
    lx, rx = L[0][0], R[0][0]; bx = stem[1] - r
    left = f'M{stem[0]} {top}L{f([(lx, top)] + L[1:-1] + [(lx, foot)])}L{stem[0]} {foot}Z'
    right = f'M{rx:g} {top}H{bx}A{r} {r} 0 0 1 {bx} {top + 2 * r}H{rx:g}L{f(R[1:-1][::-1])}Z'
    return left, right
BLUE, ORANGE, NIGHT = '#3b82f6', '#f59e0b', '#0b0e14'
def mark(small=False, mono=None):
    # small: palo y hueco mas gruesos, en la rejilla de 16 px (1 px = 16 unidades)
    l, r_ = pulse_p(gap=24, stem=(32, 224), top=16, foot=240, r=80, spike=(46, 48), x=92) if small else pulse_p()
    return P(l, mono or BLUE) + P(r_, mono or ORANGE)
if __name__ == '__main__':
    TITLE = '<title>RL Match Pulse</title>'
    tile = lambda k, small=False: f'{TITLE}<rect width="256" height="256" rx="58" fill="{NIGHT}"/><g transform="translate({128 - 129 * k:g} {128 - 128 * k:g}) scale({k})">{mark(small)}</g>'
    svg('symbol.svg', TITLE + mark()); svg('symbol-small.svg', TITLE + mark(True)); svg('symbol-mono.svg', TITLE + mark(mono='#000'))
    svg('app-icon.svg', tile(.8)); svg('app-icon-small.svg', tile(.8, True))
