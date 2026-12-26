# Written for solidcorex. Apache-2.0.
"""Draws the sketches of the issue texts from the numbers of the cases: `python3 draw.py`."""
from math import radians, tan
from pathlib import Path

HERE = Path(__file__).parent
INK, SOFT, FILL, BAD, NEW = "#1f2937", "#6b7280", "#e5e7eb", "#c2410c", "#bfdbfe"


class Sheet:
    """A drawing in millimetres, y upwards, `s` pixels a millimetre."""

    def __init__(self, x0, x1, y0, y1, s):
        self.x0, self.y1, self.s = x0, y1, s
        self.w, self.h = (x1 - x0) * s, (y1 - y0) * s
        self.out = []

    def p(self, q):
        return (q[0] - self.x0) * self.s, (self.y1 - q[1]) * self.s

    def poly(self, pts, close=False, stroke=INK, width=1.8, fill="none", dash=""):
        d = " ".join(f"{x:.2f},{y:.2f}" for x, y in map(self.p, pts))
        tag = "polygon" if close else "polyline"
        self.out.append(
            f'<{tag} points="{d}" stroke="{stroke}" stroke-width="{width}" fill="{fill}"'
            f' stroke-dasharray="{dash}" stroke-linejoin="round" stroke-linecap="round"/>'
        )

    def text(self, q, t, anchor="start", colour=INK, size=14):
        x, y = self.p(q)
        self.out.append(
            f'<text x="{x:.2f}" y="{y:.2f}" text-anchor="{anchor}" fill="{colour}"'
            f' font-size="{size}">{t}</text>'
        )

    def save(self, name, alt):
        size = f'width="{self.w:.0f}" height="{self.h:.0f}" viewBox="0 0 {self.w:.0f} {self.h:.0f}"'
        (HERE / name).write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" {size} role="img"'
            f' font-family="Helvetica, Arial, sans-serif">\n<title>{alt}</title>\n'
            f'<rect width="100%" height="100%" fill="#ffffff"/>\n' + "\n".join(self.out) + "\n</svg>\n"
        )


def cone_cut():
    d = Sheet(-8, 22, -1.8, 10, 26)
    # the wall x = -+(5 - z / 2) meets z = 4 + x / 2 at z = 2 and at z = 5.2
    a, b = (-4, 2), (2.4, 5.2)
    under = [(-5, 0), (5, 0), b, a]
    over = [a, b, (1, 8), (-1, 8)]
    for shift, keep, drop, label in (
        (0, under, over, "kept under the cut"),
        (14, over, under, "kept over the cut"),
    ):
        put = lambda pts: [(x + shift, z) for x, z in pts]
        d.poly(put(drop), close=True, stroke=SOFT, width=1, dash="4 4")
        d.poly(put(keep), close=True, fill=FILL)
        d.poly(put([(-6, 1), (4.6, 6.3)]), stroke=BAD, width=1.4, dash="7 5")
        d.text((shift, -1.3), label, anchor="middle")
        d.text((shift + 4.7, 6.3), "z = 4 + x/2", colour=BAD)
    d.text((0, 8.6), "R1", anchor="middle", colour=SOFT)
    d.text((2.6, 0.35), "R5, 8 high", anchor="middle", colour=SOFT)
    d.save("cone-cut-no-mesh.svg", "Cone stump R5 to R1, 8 high, from the side, cut along z = 4 + x/2; the part under the cut and the part over it.")


def small_loop():
    e = 0.05
    c = [(10, 0), (-e, 10), (10 + e, 10), (0, 0)]

    def at(t):
        u = 1 - t
        w = (u ** 3, 3 * u * u * t, 3 * u * t * t, t ** 3)
        return tuple(sum(k * q[i] for k, q in zip(w, c)) for i in (0, 1))

    d = Sheet(-1.5, 25, -1.6, 10, 30)
    outline = [at(i / 200) for i in range(201)]
    d.poly([(0, 0), (10, 0)] + outline, fill=FILL)
    d.text((5, -1.1), "10 wide, 7.5 high", anchor="middle", colour=SOFT)
    d.poly([(4.75, 7.25), (5.25, 7.25), (5.25, 7.75), (4.75, 7.75)], close=True, stroke=BAD, width=1.4)
    d.poly([(5.25, 7.75), (13, 9)], stroke=BAD, width=1)
    d.poly([(5.25, 7.25), (13, 1)], stroke=BAD, width=1)
    # the loop: 100 times as tall and 1200 times as wide as it is
    near = [at(0.45 + 0.1 * i / 400) for i in range(401)]
    view = [(17 + (x - 5) * 1200, 2 + (y - 7.44) * 100) for x, y in near]
    view = [q for q in view if 13.2 < q[0] < 20.8 and 1.2 < q[1] < 8.8]
    d.poly([(13, 1), (21, 1), (21, 9), (13, 9)], close=True, stroke=BAD, width=1.4)
    d.poly(view)
    d.text((17, 0.2), "0.056 tall, 0.0025 wide", anchor="middle")
    d.text((17, -0.5), "(drawn 12 times too wide)", anchor="middle", colour=SOFT)
    d.save("small-loop.svg", "A line closed by one cubic curve. At its top the curve makes a loop 0.056 mm tall and 0.0025 mm wide.")


def steep_top():
    d = Sheet(-1.5, 43, -2.2, 11.5, 20)
    for shift, deg, label in (
        (0, 30, "30°: builds"),
        (15, 45, "45°: refused"),
        (30, 60, "60°: refused"),
    ):
        t = tan(radians(deg))
        right = max(10 - 10 * t, 0)
        foot = min(10 / t, 10)
        body = [(0, 0), (foot, 0), (0, 10)] if right < 1e-9 else [(0, 0), (10, 0), (10, right), (0, 10)]
        d.poly([(shift, 0), (shift + 10, 0), (shift + 10, 10), (shift, 10)], close=True, stroke=SOFT, width=1, dash="4 4")
        d.poly([(shift + x, z) for x, z in body], close=True, fill=FILL if deg == 30 else NEW)
        d.text((shift + 5, -1.3), label, anchor="middle", colour=INK if deg == 30 else BAD)
    d.save("steep-top.svg", "A block of 10 from the side. Its top is turned about the left edge by 30, 45 and 60 degrees; from 45 degrees on a wedge is left and the call is refused.")


cone_cut()
small_loop()
steep_top()
