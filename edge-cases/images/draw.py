"""Draws the sketches of the issue texts from the numbers of the cases: `python3 draw.py`."""
from math import acos, asin, cos, degrees, pi, radians, sin, sqrt
from pathlib import Path

HERE = Path(__file__).parent
INK, SOFT, FILL, BAD, NEW = "#1f2937", "#6b7280", "#e5e7eb", "#c2410c", "#1d4ed8"


class Sheet:
    """A drawing in millimetres, y upwards, scaled to `s` pixels a millimetre."""

    def __init__(self, x0, x1, y0, y1, s):
        self.x0, self.y1, self.s = x0, y1, s
        self.w, self.h = (x1 - x0) * s, (y1 - y0) * s
        self.out = []

    def p(self, x, y):
        return (x - self.x0) * self.s, (self.y1 - y) * self.s

    def style(self, stroke=INK, width=1.6, fill="none", dash=None, opacity=None):
        d = f' stroke-dasharray="{dash}"' if dash else ""
        o = f' fill-opacity="{opacity}"' if opacity is not None else ""
        return f'stroke="{stroke}" stroke-width="{width}" fill="{fill}"{d}{o} stroke-linejoin="round" stroke-linecap="round"'

    def poly(self, pts, close=False, **k):
        d = " ".join(f"{x:.2f},{y:.2f}" for x, y in (self.p(*q) for q in pts))
        self.out.append(f'<{"polygon" if close else "polyline"} points="{d}" {self.style(**k)}/>')

    def circle(self, x, y, r, **k):
        a, b = self.p(x, y)
        self.out.append(f'<circle cx="{a:.2f}" cy="{b:.2f}" r="{r * self.s:.2f}" {self.style(**k)}/>')

    def dot(self, x, y, r=4, colour=BAD):
        a, b = self.p(x, y)
        self.out.append(f'<circle cx="{a:.2f}" cy="{b:.2f}" r="{r}" fill="{colour}"/>')

    def text(self, x, y, t, anchor="start", colour=INK, size=14, dx=0, dy=0, weight="normal"):
        a, b = self.p(x, y)
        self.out.append(f'<text x="{a + dx:.2f}" y="{b + dy:.2f}" text-anchor="{anchor}" fill="{colour}" font-size="{size}" font-weight="{weight}">{t}</text>')

    def save(self, name, alt):
        body = "\n".join(self.out)
        (HERE / name).write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w:.0f}" height="{self.h:.0f}" viewBox="0 0 {self.w:.0f} {self.h:.0f}" role="img" font-family="Helvetica, Arial, sans-serif">\n'
            f"<title>{alt}</title>\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n{body}\n</svg>\n")


def arc(cx, cy, r, a0, a1, n=96):
    return [(cx + r * cos(radians(a0 + (a1 - a0) * i / n)), cy + r * sin(radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


def lens(rho):
    """The common part of two circles of radius rho about (0, 0) and (18, 0)."""
    a = degrees(acos(9 / rho))
    return arc(0, 0, rho, -a, a) + arc(18, 0, rho, 180 - a, 180 + a)


def lens_top():
    d = Sheet(4.2, 22, -5.6, 5.4, 40)
    for shift, w, label in ((0, 0.5, "r = 0.5: a smaller lens stays flat"), (8.4, 1.0, "r = 1: nothing flat is left")):
        def put(q):
            return [(x + shift - 1.4, y) for x, y in q]
        d.poly(put(lens(10)), close=True, fill=FILL)
        if w < 1:
            d.poly(put(lens(10 - w)), close=True, stroke=NEW, fill="#bfdbfe")
        else:
            d.poly(put([(9, -sqrt(19)), (9, sqrt(19))]), stroke=NEW, dash="6 5")
            d.dot(9 + shift - 1.4, 0)
            d.text(9 + shift - 1.4, 0, "the two rounds meet here", dx=52, dy=5, colour=BAD)
        d.text(9 + shift - 1.4, -5.2, label, anchor="middle")
    d.save("lens-top-round.svg", "Lens from above. With r = 0.5 a smaller flat lens is left, with r = 1 the two rounds meet in the middle and nothing flat is left.")


def loft_start():
    d = Sheet(-7, 25, -4.4, 15, 24)
    for shift, turn, label in ((0, 0, "same start: cylinder, 785.398"), (18, 90, "start turned by 90°: waist, 523.599")):
        def put(a, z):
            return shift + 5 * cos(radians(a)), z + 1.5 * sin(radians(a))
        for k in range(0, 360, 10):
            d.poly([put(k, 0), put(k + turn, 10)], stroke=SOFT, width=0.8)
        for z in (0, 10):
            d.poly([put(a, z) for a in range(0, 361, 4)], close=True, width=2)
        d.poly([put(0, 0), put(turn, 10)], stroke=BAD, width=2.4)
        d.dot(*put(0, 0))
        d.dot(*put(turn, 10))
        d.text(shift, -3.6, label, anchor="middle")
    d.text(9, 13.6, "red: the start points and the line that joins them", anchor="middle", colour=BAD)
    d.save("loft-circle-start.svg", "Two circles joined straight give a cylinder. Joined with the start of one turned by 90 degrees they give a body with a waist.")


def sweep_crosses():
    d = Sheet(-4, 27, -13.6, 14, 22)
    path = [(0, 0), (20, 0), (20, 10), (10, 10), (10, -10)]
    # the bar's outline from above: each leg as wide as the bar, mitred at the corners
    left = [(0, 1), (19, 1), (19, 9), (11, 9), (11, -10)]
    right = [(0, -1), (21, -1), (21, 11), (9, 11), (9, -10)]
    d.poly(left + right[::-1], close=True, fill=FILL, stroke="none")
    d.poly([(9, -1), (11, -1), (11, 1), (9, 1)], close=True, fill="#fdba74", stroke=BAD, width=2)
    d.poly(left[:1] + left[1:], width=1.4)
    d.poly(right, width=1.4)
    for end in (((0, 1), (0, -1)), ((11, -10), (9, -10))):
        d.poly(end, width=1.4)
    d.poly(path, stroke=NEW, dash="8 5", width=1.4)
    d.text(0, 0, "start", anchor="end", dx=-8, dy=5)
    d.text(10, -10, "end", anchor="middle", dy=24)
    d.text(11, -1, "counted twice: 16/3", colour=BAD, dx=10, dy=26)
    d.text(12.5, 12.6, "bar of radius 1 along the dashed path, from above", anchor="middle")
    d.save("sweep-crosses.svg", "The path from above. The last leg runs through the first one.")


def loft_planes():
    d = Sheet(-8, 27, -5.6, 9.2, 24)
    for shift, z, label in ((0, 1, "centre 1 high: the end faces cross"), (17, 5, "centre 5 high: a good solid")):
        c = 5 / sqrt(2)
        # normal (1, 0, 1): the section runs along (1, 0, -1)
        a, b = (shift - c, z + c), (shift + c, z - c)
        d.poly([(shift - 5, 0), a, b, (shift + 5, 0)], close=True, fill=FILL, stroke=SOFT, width=1)
        d.poly([(shift - 5, 0), (shift + 5, 0)], width=2.6)
        d.poly([a, b], stroke=NEW, width=2.6)
        if z == 1:
            d.dot(shift + 1, 0, 5)
            d.text(shift + 1, 0, "crossing line", colour=BAD, dx=-14, dy=26, anchor="end")
        d.text(shift, -4.9, label, anchor="middle")
    d.text(-5, 0, "section 1", dx=-2, dy=-8, anchor="end", size=13)
    d.text(17 + 3.2, 2.2, "section 2", colour=NEW, dx=10, dy=-4, size=13)
    d.save("loft-planes-cross.svg", "Side view of the two squares. With the second one 1 high its plane cuts through the first square.")


def hinged():
    d = Sheet(-15, 34, -4, 41, 13)
    f = radians(8)  # drawn much larger than in the case
    def turn(x, z):
        x, z = x + 10, z - 20
        return -10 + x * cos(f) + z * sin(f), 20 - x * sin(f) + z * cos(f)
    d.poly([(-10, 0), (10, 0), (10, 20), (-10, 20)], close=True, fill=FILL)
    d.poly([turn(-10, 20), turn(10, 20), turn(10, 38), turn(-10, 38)], close=True, fill="#bfdbfe", stroke=NEW, opacity=0.6)
    d.dot(-10, 20)
    d.text(-10, 20, "shared", anchor="end", dx=-10, dy=-2, colour=BAD, size=13)
    d.text(-10, 20, "edge", anchor="end", dx=-10, dy=13, colour=BAD, size=13)
    d.text(0, 8, "A", anchor="middle", size=18)
    d.text(3, 30, "B, turned by φ", anchor="middle", size=16, colour=NEW)
    low = 20 - 20 * sin(f)
    d.poly([(10.6, low), (12.2, low)], stroke=BAD)
    d.poly([(10.6, 20), (12.2, 20)], stroke=BAD)
    d.poly([(11.8, low), (11.8, 20)], stroke=BAD, width=2.4)
    d.text(12.6, 19, "strip 20 sin φ high:", colour=BAD, size=13, dx=4)
    d.text(12.6, 17.4, "both end walls lie here, at", colour=BAD, size=13, dx=4)
    d.text(12.6, 15.8, "most 10 φ² apart", colour=BAD, size=13, dx=4)
    d.text(10, -2.8, "drawn with φ = 8°; the fault is at 0.0006° to 0.06°", anchor="middle", colour=SOFT, size=13)
    d.save("hinged-blocks.svg", "Side view of two cubes, the upper one turned about the left edge into the lower one.")


def touch_on_edge():
    d = Sheet(-13, 20, -12.6, 12, 20)
    d.poly([(-10, -10), (10, -10), (10, 10), (-10, 10)], close=True, fill=FILL)
    d.circle(-4, 0, 6, stroke=NEW, fill="#bfdbfe")
    d.circle(-4, 0, 5, fill="#ffffff")
    d.text(-4, 0, "post R5", anchor="middle", dy=5)
    d.dot(-10, 0, 5)
    d.text(10.6, 4, "outline of the round,", colour=NEW, size=13)
    d.text(10.6, 2.8, "radius 6", colour=NEW, size=13)
    d.text(-10, 0, "touches the edge here,", colour=BAD, dx=250, dy=70, size=13)
    d.text(-10, 0, "its start point is here too", colour=BAD, dx=250, dy=88, size=13)
    d.poly([(2.2, -4), (-9.6, -0.3)], stroke=BAD, width=1)
    d.text(0, -12, "block 20 x 20, from above", anchor="middle", colour=SOFT, size=13)
    d.save("mesh-touch-on-edge.svg", "Block from above. The outline of the foot round touches the left edge of the block in one point.")


def touching_feet():
    d = Sheet(-22, 22, -14.4, 12, 18)
    d.poly([(-20, -10), (20, -10), (20, 10), (-20, 10)], close=True, fill=FILL)
    for x in (-6, 6):
        d.circle(x, 0, 6, stroke=NEW, fill="#bfdbfe")
        d.circle(x, 0, 5, fill="#ffffff")
        d.poly([(x, 0), (0, 0)], stroke=BAD, dash="5 4", width=1.4)
        d.text(x * 1.35, 0, "post R5", anchor="middle", dy=5, size=13)
    d.dot(0, 0, 5)
    d.text(0, -11.6, "red: both seams point at the place where the outlines touch, and the rounding fails.", anchor="middle", colour=BAD, size=13)
    d.text(0, -13, "With one of them elsewhere it builds.", anchor="middle", colour=BAD, size=13)
    d.save("touching-foot-rounds.svg", "Plate from above. The outlines of the two foot rounds touch in one point, and both seams lie there.")


def tube_seams():
    d = Sheet(-16, 50, -19, 18.4, 11)
    for shift, turn, label in ((0, 0, "seams in line: builds"), (34, 37, "inner seam turned: refused")):
        d.circle(shift, 0, 14, fill=FILL)
        d.circle(shift, 0, 10, fill="#ffffff")
        d.circle(shift, 0, 12, stroke=NEW, dash="6 5")
        a = radians(turn)
        d.poly([(shift + 12, 0), (shift + 14, 0)], stroke=BAD, width=3)
        d.poly([(shift + 10 * cos(a), 10 * sin(a)), (shift + 12 * cos(a), 12 * sin(a))], stroke=BAD, width=3)
        d.dot(shift + 12, 0)
        d.dot(shift + 12 * cos(a), 12 * sin(a))
        d.text(shift, -17, label, anchor="middle")
    d.text(17, 16.4, "dashed: the circle in which the two rounds meet", anchor="middle", colour=NEW, size=13)
    d.save("tube-end-seams.svg", "Tube end from above, with the outer and the inner seam in line and turned.")


def thin_web():
    d = Sheet(-17, 60, -5, 25, 11)
    d.poly([(-15, 0), (15, 0), (15, 11), (-15, 11)], close=True, fill=FILL)
    d.poly([(25, 9), (55, 9), (55, 20), (25, 20)], close=True, fill=FILL)
    d.poly([(15, 9), (25, 9), (25, 11), (15, 11)], close=True, fill="#fdba74", stroke=BAD)
    d.text(0, 5, "post 1", anchor="middle")
    d.text(40, 14, "post 2", anchor="middle")
    d.text(20, 13, "web, 0.0001 thick", anchor="middle", colour=BAD, dy=-4, size=13)
    d.text(20, -3.6, "side view; the web is drawn 20,000 times too thick", anchor="middle", colour=SOFT, size=13)
    d.save("check-thin-gaps.svg", "Side view of two posts at different heights and the thin web between them.")


def draft_beside_round():
    d = Sheet(-3, 46, -5.4, 25, 17)
    outline = [(0, 0), (20, 0)] + arc(18, 18, 2, 0, 90, 24) + [(0, 20)]
    d.poly(outline, close=True, fill=FILL)
    # the top edge of the leaning side, drawn for atan(0.1) = 5.7 degrees
    t = 1 / 10
    y = 20 - 10 * t
    x = 18 + sqrt(4 - (y - 18) ** 2)
    d.poly([(0, y), (x, y)], stroke=NEW)
    d.dot(18, 20, 5)
    d.text(9, 20, "side drafted about its bottom edge", anchor="middle", dy=-9, size=13)
    d.text(9, y, "its top edge after the draft", anchor="middle", colour=NEW, dy=17, size=13)
    d.text(18, 20, "here the draft starts", colour=BAD, dx=9, dy=-8, size=13)
    d.text(10, 9, "block 20 x 20 x 10,", anchor="middle", size=13)
    d.text(10, 7.7, "from above, one", anchor="middle", size=13)
    d.text(10, 6.4, "upright edge round R2", anchor="middle", size=13)
    # the round's wall unrolled: arc length across, height up
    ox, oy, w = 29, 5, 13.8
    h = 10
    top = acos(1 - h * t / 2)  # where the leaning plane leaves the round at the top
    d.poly([(ox, oy), (ox + w, oy), (ox + w, oy + h), (ox, oy + h)], close=True, stroke=SOFT, dash="5 4", width=1.2)
    k = w / (pi / 2)
    curve = []
    for i in range(61):
        u = top * i / 60  # from the drafted side; height where the leaning plane meets the round
        z = 2 * (1 - cos(u)) / t
        curve.append((ox + u * k, oy + z))
    d.poly(curve + [(ox + w, oy + h), (ox + w, oy)], close=True, stroke="none", fill=FILL)
    d.poly([curve[-1], (ox + w, oy + h), (ox + w, oy), (ox, oy)])
    d.poly(curve, stroke=NEW, width=2.2)
    d.dot(ox, oy, 5)
    d.text(ox + w / 2, oy + h, "the round's wall, unrolled", anchor="middle", dy=-10, size=13)
    d.text(ox, oy, "both edges leave this corner in one direction", colour=BAD, dx=-24, dy=24, size=13)
    d.text(21.5, -4.4, "drawn for 5.7 deg", anchor="middle", colour=SOFT, size=13)
    d.save("draft-beside-round.svg", "Left: block from above with one drafted side beside a round edge. Right: the round's wall unrolled, where the new edge starts tangent to the bottom edge.")


def foot_past_side():
    d = Sheet(-10, 24, -10.8, 9.6, 24)
    e = 0.5
    side = -(6 - e)
    d.poly([(9.5, 7.6), (side, 7.6), (side, -7.6), (9.5, -7.6)], close=True, fill=FILL, stroke="none")
    d.poly([(9.5, 7.6), (side, 7.6), (side, -7.6), (9.5, -7.6)])
    a = degrees(acos((6 - e) / 6))
    d.poly(arc(0, 0, 6, -180 + a, 180 - a), close=True, stroke="none", fill="#bfdbfe")
    d.poly(arc(0, 0, 6, -180 + a, 180 - a), stroke=NEW)
    d.poly(arc(0, 0, 6, 180 - a, 180 + a), stroke=BAD, dash="5 4")
    d.circle(0, 0, 5, fill="#ffffff")
    d.text(0, 0, "post R5", anchor="middle", dy=5)
    d.poly([(-6.0, 0.4), (-7.4, 3.4)], stroke=BAD, width=1)
    d.text(-9.6, 5.0, "past the", colour=BAD, size=13)
    d.text(-9.6, 4.2, "side by e", colour=BAD, size=13)
    d.text(10.4, 4.6, "outline of the foot round, radius 6,", colour=NEW, size=13)
    d.text(10.4, 3.7, "cut off at the plate's side", colour=NEW, size=13)
    d.text(10.4, 1.4, "seam at 0 or 90 deg: builds for every e", size=13)
    d.text(10.4, 0.5, "seam at 1, 37, 179 or 180 deg: fails", colour=BAD, size=13)
    d.text(10.4, -0.4, "for some e between 0.00002 and 0.005", colour=BAD, size=13)
    d.text(2, -9.4, "plate from above; e is drawn as 0.5", anchor="middle", colour=SOFT, size=13)
    d.save("foot-round-past-side.svg", "Plate from above. The outline of the foot round reaches a little past the plate's side and is cut there.")


for f in (lens_top, loft_start, sweep_crosses, loft_planes, hinged, touch_on_edge, touching_feet, tube_seams, thin_web, draft_beside_round, foot_past_side):
    f()
