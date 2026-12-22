"""Construye los conceptos del logo (geometria exacta, sin mascaras ni trazos en el elegido)."""
from math import hypot, sqrt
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
def halves(gap, amp, r=116, c=128, y=(84, 106, 150, 172)):
    """Circulo partido por un latido vertical: cada mitad entra en el campo de la otra."""
    seam = [(c, 0), (c, y[0]), (c + amp, y[1]), (c - amp, y[2]), (c, y[3]), (c, 256)]
    res = []
    for d, sweep in ((-gap / 2, 1), (gap / 2, 0)):
        p = offset(seam, d); dy = sqrt(r * r - (gap / 2) ** 2)
        p[0], p[-1] = (p[0][0], c - dy), (p[-1][0], c + dy)
        res.append('M' + 'L'.join(f'{a:.2f} {b:.2f}' for a, b in p) + f'A{r} {r} 0 0 {sweep} {p[0][0]:.2f} {p[0][1]:.2f}Z')
    return res
def svg(name, body, box=256): open(name, 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {box} 256">{body}</svg>\n')
P = lambda d, f='#000': f'<path d="{d}" fill="{f}"/>'
if __name__ == '__main__':
    a, b = halves(20, 52); svg('a-symbol.svg', P(a) + P(b))
    svg('b-symbol.svg', '<path d="M18 146H62L94 226V40H150A54 54 0 0 1 150 148H132" fill="none" stroke="#000" stroke-width="32" stroke-linejoin="miter"/>')
    svg('c-symbol.svg', P('M8 44H58L98 128L58 212H8L48 128Z') + P('M248 44H198L158 128L198 212H248L208 128Z') + '<circle cx="128" cy="128" r="22"/>')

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
