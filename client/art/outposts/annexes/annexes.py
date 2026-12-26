"""The outposts' annexes: three designs of each, `A` to `C`, three levels of each design.

Every one is a function of the kit and its level. The larger the level, the longer the plant and the
more of its product stands outside.
"""
from kit import SOFT


# --------------------------------------------------------------------------- small arms factory


def small_arms_a(k, level):
    """Cartridge works: giant rounds stand by the hall as silos would."""
    w, d, h = [(4.0, 3.2, 3.05), (4.6, 3.4, 3.1), (5.6, 3.6, 3.1)][level - 1]
    rounds = [2, 3, 4][level - 1]
    x0, y0 = [-3.6, -4.4, -5.4][level - 1], -0.6
    x1 = x0 + w
    right = x1 + 2.15
    front = [-2.5, -3.1, -3.6][level - 1]
    k.pad([(x0 - 0.6, front + 0.5), (x0 + w * 0.6, front + 0.5), (x0 + w * 0.7, front), (right, front), (right, y0 + d), (right - 0.6, y0 + d + 0.6), (x0 - 0.6, y0 + d + 0.6)])
    if level > 1:
        k.chimney(x0 + 0.95, y0 + d - 0.7, h - 0.5, [0, 2.3, 2.5][level - 1], 0.44, striped=False, base=False)
    k.box(x0, y0, 0, w, d, h, "cream", 0.36, 5)
    k.box(x0 - 0.06, y0 - 0.06, 0, w + 0.12, d + 0.12, 0.26, "slate", 0.08)
    # a clerestory along the roof
    k.box(x0 + 0.5, y0 + 0.75, h - 0.1, w - 1.0, d - 1.5, 0.72, "cream", 0.22, 5)
    with k.left(x0 + 0.5, y0 + 0.75, h - 0.1):
        k.window(0.3, 0.24, w - 1.6, 0.3, level + 2, 0.08)
    with k.left(x0, y0, 0):
        k.band(0.32, h * 0.63, w - 0.64, 0.66, at=0.17, s=0.46)
        k.shutter(w * 0.42, 1.5, 1.4, 0.7 if level > 1 else 0.35)
        k.door(0.55, 0.66, 1.2)
    with k.right(x1, y0, 0):
        k.window(0.5, h * 0.56, d - 1.0, 0.5, 4)
        k.box(0.7, 0.3, 0, 1.3, 0.62, 0.22, "slate", 0.05)
    k.flag(x1 - 0.95, y0 + d - 0.75, h + 0.55, 1.2)
    # the rounds, in a row along the right wall
    step = 1.5
    for i in range(rounds):
        y = y0 + d - 0.75 - i * step
        k.cyl(x1 + 1.08, y, 0, 0.88, 0.26, "slate", r=0.07)
        k.round(x1 + 1.08, y, 0.26, 0.71, [4.4, 4.4, 4.2][level - 1], "copper", band=True)
    if level == 1:
        k.ammo_box(-0.75, -1.55, 0, 1.12)
        k.crate(-2.9, -1.45, 0, 0.74)
    else:
        # a belt brings the small ones out of the hall
        bx = x0 + w * 0.42 + 0.75
        k.belt((bx, y0 + 0.1), (bx, y0 - 2.1), 0.92, 0.62)
        for i in range(3):
            for s in (-0.22, 0.22):
                k.round(bx + s, y0 - 0.5 - i * 0.66, 0.62, 0.17, 0.95)
        k.ammo_box(bx + 1.75, -1.9, 0, 1.1)
        k.crate(x0 + 0.5, -1.6, 0, 0.78)
    if level == 3:
        k.ammo_box(bx + 3.35, -2.7, 0, 1.1)
        k.crate(x0 + 0.5, -1.6, 0.64, 0.56, turn=18)
        k.arm(bx - 1.4, -2.05, 0, 0.8, turn=0)
    k.lamp(x0 - 0.15, front + 0.95)
    if level < 3:
        k.lamp(right - 0.45, front + 0.45)


def small_arms_b(k, level):
    """Armoury and range: walls that lean like the fort's, and targets to try every rifle on."""
    w, d, h = [(4.2, 3.6, 2.4), (5.2, 4.2, 2.9), (6.2, 4.8, 3.3)][level - 1]
    lanes = level
    x0, y0 = [-3.9, -4.7, -5.6][level - 1], -0.9
    x1 = x0 + w
    lane = [1.75, 1.6, 1.5][level - 1]
    right = x1 + 0.5 + lanes * lane + 0.3
    back = y0 + d + 0.4
    k.pad([(x0 - 0.5, -3.0), (x1 - 0.7, -3.0), (x1 - 0.2, -3.7), (right, -3.7), (right, back - 0.5), (right - 0.6, back), (x0 - 0.5, back)])
    lean = 0.62
    k.bunker(x0 - 0.12, y0 - 0.12, 0, w + 0.24, d + 0.24, 0.5, 0.12, "slate", 0.08)
    k.bunker(x0, y0, 0.2, w, d, h - 0.2, lean, "cream", 0.12)
    # buttresses at the corners
    for u in (0.0, w - 0.72):
        k.shape([(x0 + u, y0 - 0.34), (x0 + u + 0.72, y0 - 0.34), (x0 + u + 0.72, y0 + 0.5), (x0 + u, y0 + 0.5)], 0, h * 0.78, "slate", 0.08, taper=[(x0 + u + 0.12, y0 + 0.3), (x0 + u + 0.6, y0 + 0.3), (x0 + u + 0.6, y0 + 0.7), (x0 + u + 0.12, y0 + 0.7)])
    k.shape([(x1 - 0.5, y0 + d - 0.9), (x1 + 0.34, y0 + d - 0.9), (x1 + 0.34, y0 + d - 0.18), (x1 - 0.5, y0 + d - 0.18)], 0, h * 0.78, "slate", 0.08, taper=[(x1 - 0.7, y0 + d - 0.78), (x1 - 0.3, y0 + d - 0.78), (x1 - 0.3, y0 + d - 0.3), (x1 - 0.7, y0 + d - 0.3)])
    with k.lean_left(x0, y0, 0.2, h - 0.2, lean):
        k.band(1.0, h * 0.62, w - 2.0, 0.6, at=0.5, s=0.44)
        k.portal(w / 2 - 0.55, 1.1, 1.02, bars=4)
        for u in (0.95, w - 1.45):
            k.slit(u, 0.62, 0.42)
    with k.lean_right(x1, y0, 0.2, h - 0.2, lean):
        k.band(0.75, h * 0.62, d - 1.9, 0.6, star=False)
        for i in range(level + 1):
            k.slit(0.62 + i * (d - 2.0) / max(1, level), 0.6, 0.5)
    # the upper deck
    k.bunker(x0 + lean + 0.45, y0 + lean + 0.45, h, w - 2 * lean - 0.9, d - 2 * lean - 0.9, 0.62, 0.22, "slate", 0.08)
    with k.lean_left(x0 + lean + 0.45, y0 + lean + 0.45, h, 0.62, 0.22):
        k.slit(0.42, 0.18, w - 2 * lean - 1.74, 0.18)
    k.flag(x0 + w / 2, y0 + d / 2 + 0.1, h + 0.6, 1.1)
    # the range: firing line in front, targets at the far end
    r0 = x1 + 0.55
    top = back - 0.75
    for i in range(lanes):
        a = r0 + i * lane
        k.shape(k.rr(a + 0.1, -2.75, lane - 0.2, top + 2.95, 0.08), 0, 0.05, "sand", 0.02)
        k.target(a + lane / 2, top - 0.35, 0.03, [1.0, 0.92, 0.88][level - 1])
        k.sandbags(a + 0.18, -3.05, 2, 2, s=1.08)
    for i in range(lanes + 1):
        a = r0 + i * lane
        k.box(a - 0.07, -2.4, 0, 0.14, top + 2.4, 0.34, "slate", 0.05)
    if level > 1:
        # rifles in their rack, by the door
        k.box(x0 + 0.5, -2.35, 0, 1.75, 0.5, 0.3, "wood", 0.05)
        k.rifles(x0 + 0.78, -2.15, 0.25, 0.6, lean=8, n=3, step=0.56)
        k.beam((x0 + 0.5, -1.82, 1.25), (x0 + 2.25, -1.82, 1.25), 0.12, "wood")
        for u in (0.56, 2.2):
            k.beam((x0 + u, -1.82, 0), (x0 + u, -1.82, 1.3), 0.12, "wood")
    else:
        k.crate(x0 + 0.65, -2.2, 0, 0.72)
    if level == 3:
        k.crate(x1 - 1.3, -2.3, 0, 0.74)
        k.crate(x1 - 1.3, -2.3, 0.6, 0.52, turn=20)
    k.lamp(x0 - 0.1, -2.55)
    k.lamp(x1 - 0.1, -3.25)


def small_arms_c(k, level):
    """Rifle works: a rifle the size of the roof, and its smaller sisters coming down the line."""
    w, d, h = [(5.0, 3.0, 2.2), (5.6, 3.3, 2.4), (7.4, 3.5, 2.5)][level - 1]
    x0, y0 = [-3.3, -4.0, -4.9][level - 1], -0.3
    x1 = x0 + w
    front = [-2.8, -3.5, -3.8][level - 1]
    right = x1 + [0.8, 1.9, 2.1][level - 1]
    k.pad([(x0 - 0.6, front + 0.6), (x0 + w * 0.4, front + 0.6), (x0 + w * 0.48, front), (right, front), (right, 1.6), (right - 0.6, 2.2), (right - 0.6, y0 + d + 0.5), (x0 - 0.6, y0 + d + 0.5)])
    if level > 1:
        k.chimney(x1 + 0.3, y0 + d - 0.6, 0, 3.2 + 0.4 * level, 0.46, striped=True)
    k.box(x0, y0, 0, w, d, h, "cream", 0.36, 5)
    k.box(x0 - 0.06, y0 - 0.06, 0, w + 0.12, d + 0.12, 0.26, "slate", 0.08)
    for i in range(level + 1):
        k.vent(x0 + 0.7 + i * (w - 1.9) / max(1, level), y0 + d - 1.2, h - 0.02, 0.9, 0.7, 0.26)
    with k.left(x0, y0, 0):
        k.band(0.3, h * 0.62, w - 0.6, 0.58, at=0.1, s=0.45)
        if level == 1:
            k.window(0.5, 0.62, 1.6, 0.5, 3)
            k.shutter(2.75, 1.6, 1.12, 0.5)
        else:
            k.shutter(0.6, 1.5, 1.2, 0.78)
            k.shutter(w - 2.1, 1.5, 1.2, 0.78 if level == 3 else 0.0)
            k.window(2.7, 0.6, w - 5.4, 0.55, 2 * level - 2)
    with k.right(x1, y0, 0):
        k.window(0.5, h * 0.56, d - 1.0, 0.5, 4)
        k.door(d / 2 - 0.35, 0.7, 0.98)
    # the sign
    s = w / 3.4
    for u in (0.26, 0.62):
        k.beam((x0 + w * u, y0 + 0.35, h - 0.1), (x0 + w * u, y0 + 0.35, h + 0.8), 0.17, "slate")
    with k.left(x0 + w * 0.03, y0 + 0.3, h + 0.72):
        k.rifle(s, 0.34)
    k.flag(x0 + 0.75, y0 + d - 0.7, h, 1.75)
    if level == 1:
        k.crate(-2.7, -1.25, 0, 0.72)
        k.box(-1.45, -1.7, 0, 2.3, 0.75, 0.42, "wood", 0.05)
        for i in range(3):
            with k.at(-1.3, -1.57 + i * 0.22, 0.42):
                with k.face((0, 0, 0), (1, 0, 0), (0, 0.1, 1)):
                    k.rifle(0.62, 0.1)
    else:
        y = front + 0.95
        long = [0, 5.6, 8.0][level - 1]
        k.belt((x0 + 0.2, y), (x0 + 0.2 + long, y), 0.86, 0.62)
        n = [0, 2, 3][level - 1]
        for i in range(n):
            with k.left(x0 + 0.42 + i * (long - 0.2) / n, y + 0.08, 0.86):
                k.rifle(0.72, 0.16)
        k.arm(x0 + 0.2 + long * (0.62 if level == 3 else 0.5), y + 1.25, 0, 0.62, turn=-60)
    if level == 3:
        k.arm(x0 + 0.2 + long * 0.28, y + 1.25, 0, 0.62, turn=-60)
    if level > 1:
        k.crate(right - 0.85, front + 2.0, 0, 0.8)
        k.crate(right - 0.85, front + 2.0, 0.66, 0.58, turn=15)
    k.lamp(x0 - 0.15, front + 1.0)
    k.lamp(right - 0.45, front + 0.45)
    if level > 1:
        k.lamp(right - 0.45, 1.15)


# --------------------------------------------------------------------------- vehicle factory


def vehicle_a(k, level):
    """Assembly hall: a long hall under strips of roof light, armour rolling out of its bays."""
    w = [5.0, 7.0, 9.4][level - 1]
    bays = level
    y0, d, h = -0.5, 3.6, 2.8
    x0 = -w / 2 - 0.4
    x1 = x0 + w
    k.pad([(x0 - 0.6, -3.0), (x0 + w * 0.4, -3.0), (x0 + w * 0.46, -3.6), (x1 + 1.5, -3.6), (x1 + 1.5, 1.6), (x1 + 1.2, 2.0), (x1 + 1.2, y0 + d + 0.5), (x0 - 0.6, y0 + d + 0.5)])
    if level > 1:
        k.chimney(x1 + 0.35, 2.5, 0, 3.6 + level * 0.3, 0.52)
    k.box(x0, y0, 0, w, d, h, "cream", 0.34, 5)
    k.box(x0 - 0.06, y0 - 0.06, 0, w + 0.12, d + 0.12, 0.28, "slate", 0.08)
    n = [3, 4, 6][level - 1]
    for i in range(n):
        q = (w - 0.9) / n
        a = x0 + 0.45 + i * q
        k.box(a + 0.1, y0 + 0.5, h - 0.05, q - 0.3, d - 1.0, 0.38, "slate", 0.1)
        with k.at(a + 0.2, y0 + 0.62, h + 0.33):
            k.shape(k.rr(0, 0, q - 0.5, d - 1.24, 0.08), 0, 0.02, "glass", pid=SOFT)
            for j in range(1, 4):
                k.box(0, (d - 1.24) * j / 4 - 0.03, 0.01, q - 0.5, 0.06, 0.04, "dark", 0, 1, SOFT)
    with k.left(x0, y0, 0):
        q = w / bays
        for i in range(bays):
            bw = min(2.3, q - 0.7)
            u = q * i + (q - bw) / 2 + (0.25 if level == 1 else 0)
            with k.at(u, 0, 0):
                k.shutter(0, bw, 1.56, up=0.62 if i == bays - 1 or (level == 3 and i == 0) else 0.0)
        k.band(0.36, 1.92, w - 0.72, 0.6, at=0.1 if level > 1 else 0.14, s=0.45)
    with k.right(x1, y0, 0):
        k.window(0.5, 1.72, d - 1.0, 0.62, 4)
        k.door(0.45, 0.72, 1.05)
    k.flag(x0 + 0.95, y0 + d - 0.55, h, 1.3)
    k.tube([(x1 - 0.1, 2.0, 1.15), (x1 + 0.55, 2.0, 1.15), (x1 + 0.55, 2.0, 0)], 0.17, "yellow", 0.4)
    k.flange(x1 + 0.55, 2.0, 0.1)
    q = w / bays
    k.armor(x0 + q * (bays - 0.5) + (0.25 if level == 1 else 0), y0 - 1.55, 0, 0.86, turn=-90)
    if level == 3:
        k.armor(x0 + q * 0.5, y0 - 1.2, 0, 0.8, turn=-90)
    k.crate(x1 + 0.75, -1.2, 0, 0.72)
    if level > 1:
        k.crate(x1 + 0.8, -0.35, 0, 0.6)
    k.lamp(x0 - 0.18, -2.58)
    k.lamp(x1 + 1.05, -3.15)
    k.lamp(x1 + 1.08, 1.1)


def vehicle_b(k, level):
    """Assembly dock: hulls in the open, and a crane that lowers their turrets on."""
    x0, x1 = [(-3.4, 3.4), (-4.3, 4.3), (-5.3, 5.3)][level - 1]
    back = [3.1, 3.7, 4.3][level - 1]
    k.pad([(x0, -2.8), (x0 + 1.9, -2.8), (x0 + 2.4, -3.3), (x1, -3.3), (x1, back - 0.6), (x1 - 0.6, back), (x0, back)])
    y = -0.9
    # the dock's floor
    a, b = x0 + 0.5, x1 - 0.5
    k.shape(k.rr(a, y - 1.25, b - a, 2.5, 0.15), 0, 0.04, "dark", 0.01)
    for v in (y - 1.25, y + 1.07):
        with k.at(0, 0, 0.04):
            k.hazard(a + 0.1, v, b - a - 0.2, 0.18)
    if level == 1:
        k.hut(x0 + 0.5, 1.0, 2.3, 1.7, 1.75, star="none")
        k.flag(x0 + 1.1, 2.2, 1.7, 1.2)
        gx = (x0 + 0.75, x1 - 0.6)
    else:
        w = [0, 5.0, 7.2][level - 1]
        h = 2.5
        k.box(x0 + 0.5, 1.2, 0, w, back - 1.65, h, "cream", 0.34, 5)
        k.box(x0 + 0.44, 1.14, 0, w + 0.12, back - 1.53, 0.26, "slate", 0.08)
        with k.left(x0 + 0.5, 1.2, 0):
            k.band(0.32, h * 0.66, w - 0.64, 0.56, at=0.1, s=0.44)
            for i in range(level - 1):
                k.shutter(0.6 + i * 3.2, 2.0, 1.35, 0.5)
            k.window(w - 1.9 if level == 2 else w - 1.35, 0.72, 1.3 if level == 2 else 0.85, 0.5, 2)
        with k.right(x0 + 0.5 + w, 1.2, 0):
            k.window(0.4, h * 0.56, back - 2.45, 0.5, 3)
        for i in range(level):
            k.vent(x0 + 1.3 + i * 2.1, 2.1, h - 0.02, 1.1, 0.8, 0.28)
        k.flag(x0 + 1.0, back - 0.95, h, 1.25)
        k.chimney(x1 - 1.35, back - 1.35, 0, 3.0 + 0.4 * level, 0.5)
        gx = (x0 + 0.8, x1 - 0.7)
    # hulls on the line, the first still without its turret
    s = 0.98
    hulls = [[-0.25], [-0.7], [-2.4, 1.5]][level - 1]
    h = 4.05
    x = hulls[0]
    s = [0.9, 0.92, 0.92][level - 1]
    k.armor(x, y, 0.04, s, turn=0, turret=False)
    if level == 3:
        k.armor(hulls[1], y, 0.04, s)
    t = (x - gx[0]) / (gx[1] - gx[0])
    hx, hy, hz = k.gantry(*gx, y + 0.05, h, trolley=t, drop=0.35)
    with k.at(x, y, 0.04, scale=s):
        k.turret(0, 0, 1.62)
        for v in (-0.42, 0.42):
            k.beam((0, 0, 3.3), (v - 0.1, v, 2.2), 0.05, "ink")
    if level > 1:
        k.arm(1.75 if level == 2 else -0.45, 0.62, 0, 0.8, turn=215 if level == 2 else 200)
    k.crate(x1 - 0.95, 0.95 if level == 1 else 1.0, 0, 0.72)
    if level == 1:
        k.crate(x1 - 0.9, 1.8, 0, 0.6)
    k.lamp(x0 + 0.42, -2.4)
    k.lamp(x1 - 0.42, -2.85)


def vehicle_c(k, level):
    """Armoured works: walls that lean like the fort's, and a lit gate with a tank in it."""
    w, d, h = [(4.9, 4.0, 3.35), (5.9, 4.4, 3.45), (8.0, 4.8, 3.6)][level - 1]
    x0, y0 = -w / 2 - 0.2, -0.9
    x1 = x0 + w
    lean = 0.8
    right = x1 + [0.7, 1.7, 1.7][level - 1]
    back = y0 + d + 0.4
    k.pad([(x0 - 0.5, -3.1), (x0 + w * 0.2, -3.1), (x0 + w * 0.28, -4.0), (right - 0.5, -4.0), (right, -3.5), (right, back - 0.6), (right - 0.6, back), (x0 - 0.5, back)])
    k.bunker(x0 - 0.12, y0 - 0.12, 0, w + 0.24, d + 0.24, 0.55, 0.12, "slate", 0.08)
    k.bunker(x0, y0, 0.2, w, d, h - 0.2, lean, "cream", 0.12)

    def rib(u, side, wide=0.6):
        if side == "left":
            low = [(x0 + u, y0 - 0.3), (x0 + u + wide, y0 - 0.3), (x0 + u + wide, y0 + 0.5), (x0 + u, y0 + 0.5)]
            high = [(a + (0.08 if i in (0, 3) else -0.08), b + (0.86 if i < 2 else 0.5)) for i, (a, b) in enumerate(low)]
        else:
            low = [(x1 - 0.5, y0 + u), (x1 + 0.3, y0 + u), (x1 + 0.3, y0 + u + wide), (x1 - 0.5, y0 + u + wide)]
            high = [(a - (0.86 if i in (1, 2) else 0.5), b + (0.08 if i < 2 else -0.08)) for i, (a, b) in enumerate(low)]
        k.shape(low, 0, h * 0.94, "slate", 0.08, taper=high)

    gates = [[w / 2 - 1.0], [w / 2 - 1.0], [1.35, w - 3.35]][level - 1]
    rib(0.05, "left")
    rib(w - 0.65, "left")
    rib(d - 0.75, "right")
    if level == 3:
        rib(w / 2 - 0.3, "left")
    with k.lean_left(x0, y0, 0.2, h - 0.2, lean):
        for g in gates:
            k.band(g - 0.2, 2.35, 2.4, 0.62, at=0.5, s=0.45)
        if level < 3:
            for u in (0.95, w - 1.4):
                k.slit(u, 1.45, 0.42)
    for g in gates:
        # the gatehouse stands clear of the sloping wall
        k.box(x0 + g - 0.35, y0 - 0.22, 0, 2.7, 1.2, 2.0, "slate", 0.12)
        with k.left(x0 + g, y0 - 0.22, 0):
            k.portal(0.0, 2.0, 1.62)
    with k.lean_right(x1, y0, 0.2, h - 0.2, lean):
        k.band(0.8, 2.3, d - 1.9, 0.6, star=False)
        for i in range(3):
            k.slit(0.75 + i * (d - 2.3) / 2, 1.3, 0.55)
    # the upper deck, and what watches from it
    uw, ud = w - 2 * lean - 0.7, d - 2 * lean - 0.7
    ux, uy = x0 + lean + 0.35, y0 + lean + 0.35
    k.bunker(ux, uy, h, uw, ud, 0.74, 0.24, "cream", 0.1)
    with k.lean_left(ux, uy, h, 0.74, 0.24):
        k.slit(0.42, 0.24, uw - 0.84, 0.2)
    with k.lean_right(ux + uw, uy, h, 0.74, 0.24):
        k.slit(0.42, 0.24, ud - 0.84, 0.2)
    k.flag(ux + 0.75, uy + ud - 0.7, h + 0.72, 1.1)
    if level > 1:
        with k.at(ux + uw - 1.15, uy + 0.75, h + 0.7, turn=-35, scale=0.92):
            k.turret(0, 0, 0, "cream")
        for i in range(level - 1):
            k.drum(right - 0.6, 1.4 + i * 0.75)
            k.drum(right - 0.6 - 0.05, 0.6 - i * 0.75)
        k.crate(right - 0.7, -1.6 if level == 2 else -1.4, 0, 0.74)
    for g in gates:
        k.armor(x0 + g + 1.0, y0 - 1.5, 0, 0.98, turn=-90)
    k.lamp(x0 - 0.12, -2.65)
    k.lamp(right - 0.55, -3.45)


# --------------------------------------------------------------------------- oil silo


def tank(k, x, y, r, h, star=False):
    """An upright tank: dark as the oil-fired plant's, with a cream lid and the nation's band."""
    k.cyl(x, y, 0, r + 0.22, 0.3, "slate", r=0.08)
    k.cyl(x, y, 0.3, r, h, "dark", r=0.12, n=64)
    k.lathe(x, y, [(r + 0.02, 0.3 + h * 0.16), (r + 0.02, 0.3 + h * 0.27)], "yellow", pid=SOFT, n=64)
    k.lathe(x, y, [(r + 0.02, 0.3 + h * 0.55), (r + 0.02, 0.3 + h * 0.82)], "coral", pid=SOFT, n=64)
    k.lathe(x, y, [(r + 0.07, 0.22 + h), (r + 0.07, 0.42 + h), (r * 0.5, 0.78 + h), (0.45, 0.84 + h)], "cream", r=0.04, sharp=20, n=64)
    k.cyl(x, y, 0.8 + h, 0.42, 0.26, "slate")
    if star:
        c, s = 0.2588, 0.9659
        with k.face((x + c * (r + 0.02), y - s * (r + 0.02), 0.3 + h * 0.685), (s, c, 0), (0, 0, 1)):
            k.shape(k.star_points(0, 0, h * 0.105), 0.0, 0.05, "white", pid=SOFT)


def silo_a(k, level):
    """Tank farm: tall dark tanks, stairs winding up them, and an arm to fill what stops beneath it."""
    if level == 1:
        k.pad([(-3.2, -2.3), (-0.6, -2.3), (-0.1, -3.0), (3.3, -3.0), (3.3, 2.2), (2.7, 2.8), (-3.2, 2.8)])
        tank(k, -0.75, 0.65, 1.72, 4.2, star=True)
        k.stairs(-0.75, 0.65, 1.72, 0.2, 4.65, -48, 72)
        k.hut(1.35, 0.2, 1.6, 1.9, 1.9, door="left", star="right")
        k.flag(2.15, 1.45, 1.85, 1.5)
        k.tube([(0.55, -0.6, 0.55), (1.0, -1.05, 0.55), (1.0, -1.9, 0.55), (1.0, -1.9, 0.0)], 0.16, "yellow", 0.3)
        k.flange(1.0, -1.9, 0.12)
        k.drum(1.75, -1.75)
        k.drum(2.5, -1.75)
        k.drum(2.05, -2.4)
        k.lamp(-2.8, -1.9)
        k.lamp(-0.2, -2.45)
        return
    if level == 2:
        k.pad([(-4.4, -2.7), (-1.0, -2.7), (-0.5, -3.7), (4.4, -3.7), (4.4, 2.8), (3.8, 3.5), (-4.4, 3.5)])
        tank(k, -2.2, 0.8, 1.7, 3.4, star=True)
        tank(k, 1.4, 1.5, 1.62, 4.2, star=True)
        k.stairs(1.4, 1.5, 1.62, 0.2, 4.65, -48, 80)
        k.flag(-2.2, 0.8, 4.2, 1.0)
        k.tube([(-0.9, -0.4, 0.6), (0.1, -0.4, 0.6), (0.1, -0.4, 1.0), (0.1, -1.2, 1.0), (0.1, -1.2, 0)], 0.17, "yellow", 0.3)
        k.flange(0.1, -1.2, 0.12)
        k.fill_arm(3.55, -0.6, 2.9, 1.65)
        k.tanker(2.0, -2.4, 0, 0.98)
        k.drum(-3.3, -1.75)
        k.drum(-2.6, -1.95)
        k.lamp(-4.0, -2.3)
        k.lamp(-0.6, -3.0)
        k.lamp(4.0, 2.2)
        return
    k.pad([(-5.6, -2.8), (-1.6, -2.8), (-1.0, -4.0), (5.5, -4.0), (5.5, 3.2), (4.8, 4.0), (-5.6, 4.0)])
    tank(k, -3.6, 1.2, 1.6, 3.2, star=True)
    tank(k, -0.2, 2.2, 1.6, 4.6, star=True)
    tank(k, 3.3, 2.0, 1.6, 3.7, star=True)
    k.stairs(3.3, 2.0, 1.6, 0.2, 4.15, -48, 72)
    # a walk from lid to lid
    k.beam((-2.6, 1.5, 3.95), (-1.6, 1.8, 3.95), 0.5, "yellow", 0.1)
    k.flag(-0.2, 2.2, 5.6, 0.9)
    for x in (-2.1, 1.4):
        k.tube([(x - 0.4, -0.25, 0.6), (x + 0.5, -0.25, 0.6), (x + 0.5, -0.25, 1.1), (x + 0.5, -1.1, 1.1), (x + 0.5, -1.1, 0)], 0.17, "yellow", 0.3)
        k.flange(x + 0.5, -1.1, 0.12)
    k.fill_arm(4.75, -0.9, 3.0, 1.65)
    k.fill_arm(0.35, -1.0, 3.0, 1.55)
    k.tanker(3.3, -2.65, 0, 1.0)
    k.hut(-5.0, -2.1, 2.2, 1.6, 1.6)
    k.drum(-2.0, -1.9)
    k.drum(-1.3, -2.0)
    k.lamp(-5.2, -2.4 - 0.1)
    k.lamp(-1.0, -3.3)
    k.lamp(5.1, 2.4)


def silo_b(k, level):
    """Buried reservoir: a round slab like the logistics node's, open on the oil it keeps underground."""
    import math

    R = [3.3, 4.2, 5.1][level - 1]
    r = [1.95, 2.45, 2.9][level - 1]
    cy = [-0.35, -0.6, -0.75][level - 1]
    k.lathe(0, 0, [(R, -0.42), (R, 0)], "slate", r=0.09, n=96)
    n = [10, 12, 16][level - 1]
    for i in range(n):
        a = 2 * math.pi * (i + 0.5) / n
        with k.at(R * math.cos(a), R * math.sin(a), 0, turn=math.degrees(a)):
            k.box(-0.32, -0.42, -0.42, 0.42, 0.84, 0.56, "slate", 0.07)
    # the rim, and the oil
    k.lathe(0, cy, [(r + 0.5, 0), (r + 0.42, 0.5), (r, 0.5), (r, 0.1)], "cream", r=0.05, n=72)
    m = [8, 10, 12][level - 1]
    k.cyl(0, cy, 0.1, r - 0.01, 0.22, "oil", r=0, n=72)
    for dx, dy, q in ((-0.62, -0.72, 0.42), (-0.3, -0.98, 0.2), (0.8, -0.72, 0.26)):
        s = r / 1.95
        with k.at(dx * s, cy + dy * s, 0.322, turn=45):
            k.shape([(q * s * 1.5 * math.cos(2 * math.pi * i / 24), q * s * 0.3 * math.sin(2 * math.pi * i / 24)) for i in range(24)], 0, 0.004, "sheen", pid=SOFT)
    for i in range(m):
        a = 2 * math.pi * i / m
        with k.at(0, cy, 0, turn=math.degrees(a)):
            k.box(r + 0.02, -0.16, 0, 0.56, 0.32, 0.6, "slate", 0.06)
    # the lid, half drawn back
    slide = 0.55 * r
    arc = [(0.94 * (r + 0.3) * math.cos(math.pi * i / 30), 0.94 * (r + 0.3) * math.sin(math.pi * i / 30)) for i in range(31)]
    with k.at(0, cy + slide * 0.35, 0.6):
        k.shape(arc, 0, 0.26, "cream", 0.06)
        with k.at(0, 0, 0.27):
            k.hazard(-r * 0.96, 0.06, r * 1.92, 0.22)
        k.shape(k.rr(-r * 0.32, 0.42, r * 0.64, r * 0.6, 0.06), 0.26, 0.03, "coral", 0.01, SOFT)
        k.shape(k.star_points(0, 0.42 + r * 0.3, r * 0.2), 0.29, 0.02, "white", pid=SOFT)
    # the pump house behind, its pipe dipping into the oil
    back = R * 0.52
    if level == 1:
        k.hut(-1.0, 1.75, 2.0, 1.3, 1.6, door="right", star="none")
        k.flag(-0.4, 2.5, 1.55, 1.1)
        k.tube([(1.5, 1.4, 0), (1.5, 1.4, 1.35), (1.05, 0.0, 1.35), (1.05, 0.0, 0.25)], 0.17, "yellow", 0.4)
        k.flange(1.5, 1.4, 0.14)
        k.drum(-2.55, 0.5)
        k.drum(-2.3, 1.2)
    if level == 2:
        k.hut(-1.7, 2.15, 2.4, 1.55, 1.8, door="right", star="none")
        k.flag(-0.95, 3.1, 1.75, 1.15)
        tank(k, 1.95, 2.0, 0.95, 2.0)
        k.tube([(1.75, 1.4, 1.1), (1.75, 0.9, 1.1), (1.55, -0.1, 1.5), (1.55, -0.1, 0.3)], 0.17, "yellow", 0.4)
        k.tube([(-2.3, 1.4, 0), (-2.3, 1.4, 1.4), (-1.55, -0.1, 1.4), (-1.55, -0.1, 0.25)], 0.17, "yellow", 0.4)
        k.flange(-2.3, 1.4, 0.14)
        k.drum(3.25, 0.2)
        k.drum(3.4, -0.65)
        k.drum(-3.4, 0.3)
    if level == 3:
        k.hut(-1.5, 2.6, 3.0, 1.8, 2.2, door="right", star="none")
        k.flag(-0.6, 3.75, 2.15, 1.2)
        for x in (-2.9, 2.7):
            tank(k, x, 2.35, 1.02, 2.5)
        k.tube([(2.2, 1.6, 1.2), (2.2, 1.0, 1.2), (1.95, 0.0, 1.7), (1.95, 0.0, 0.3)], 0.19, "yellow", 0.4)
        k.tube([(-2.4, 1.6, 1.2), (-2.4, 1.0, 1.2), (-1.95, 0.0, 1.7), (-1.95, 0.0, 0.3)], 0.19, "yellow", 0.4)
        k.arm(4.0, -0.5, 0, 0.8, turn=190)
        k.drum(-4.1, 0.2)
        k.drum(-4.25, -0.6)
        k.drum(-3.75, -1.3)
    q = [5, 6, 7][level - 1]
    for i in range(q):
        a = math.radians(-172 + 254 * i / (q - 1))
        k.lamp((R - 0.36) * math.cos(a), (R - 0.36) * math.sin(a), 0, 0.92)


def silo_c(k, level):
    """Fuel point: long tanks lying in their cradles beside a covered pump."""
    if level == 1:
        k.pad([(-3.7, -2.4), (-0.6, -2.4), (-0.1, -3.0), (3.7, -3.0), (3.7, 1.9), (3.1, 2.5), (-3.7, 2.5)])
        tanks = [(-3.0, 0.9, 1.45, 1.12, 5.2)]
    elif level == 2:
        k.pad([(-4.5, -3.0), (-0.9, -3.0), (-0.4, -3.8), (4.5, -3.8), (4.5, 3.0), (3.8, 3.6), (-4.5, 3.6)])
        tanks = [(-3.7, 2.1, 1.5, 1.15, 6.0), (-3.7, -0.45, 1.5, 1.15, 6.0)]
    else:
        k.pad([(-5.3, -3.6), (-1.5, -3.6), (-1.0, -4.5), (5.4, -4.5), (5.4, 3.3), (4.6, 4.0), (-5.3, 4.0)])
        tanks = [(-4.5, 2.5, 1.5, 1.15, 6.6), (-4.5, -0.1, 1.5, 1.15, 6.6), (-4.2, 1.2, 3.42, 1.15, 6.0)]
    for x, y, z, r, L in tanks:
        k.vessel(x, y, z, r, L, "dark", [(L * 0.16, L * 0.22, "yellow"), (L * 0.78, L * 0.84, "yellow"), (L * 0.3, L * 0.56, "coral")])
        q = 0.70711
        if (x, y) != (-3.7, 2.1):
            with k.face((x + L * 0.43, y - (r + 0.02) * 0.92, z + (r + 0.02) * 0.39), (1, 0, 0), (0, 0.39, 0.92)):
                k.shape(k.star_points(0, 0, 0.42), 0, 0.05, "white", pid=SOFT)
        if z < 2:
            for u in (0.18, 0.8):
                k.box(x + L * u - 0.22, y - r * 0.86, 0, 0.44, r * 1.72, z - r * 0.52, "slate", 0.07)
        k.cyl(x + L * 0.28, y, z + r - 0.08, 0.3, 0.34, "slate", r=0.05)
        k.cyl(x + L * 0.72, y, z + r - 0.08, 0.3, 0.34, "slate", r=0.05)
    if level == 3:
        for u in (0.22, 0.78):
            k.box(-4.2 + 6.0 * u - 0.2, 0.55, 2.0, 0.4, 1.3, 0.75, "slate", 0.06)

    def pump(x, y, turn=0):
        with k.at(x, y, 0, turn=turn):
            k.box(-0.42, -0.36, 0, 0.84, 0.72, 0.16, "slate", 0.05)
            k.box(-0.34, -0.28, 0.16, 0.68, 0.56, 1.15, "yellow", 0.1)
            with k.left(-0.34, -0.28, 0.16):
                k.shape(k.rr(0.1, 0.62, 0.48, 0.34, 0.04), 0, 0.02, "glass", pid=SOFT)
            k.tube([(0.34, 0, 0.95), (0.62, 0, 0.95), (0.62, 0, 0.4), (0.38, -0.1, 0.36)], 0.055, "ink", 0.2)

    def canopy(x, y, w, d, h):
        for a in (x + 0.35, x + w - 0.35):
            k.cyl(a, y + d - 0.4, 0, 0.13, h, "slate", r=0.02)
            k.cyl(a, y + d - 0.4, 0, 0.26, 0.2, "slate")
        k.box(x, y, h, w, d, 0.34, "cream", 0.12, 4)
        with k.left(x, y, h):
            k.shape(k.rr(0.1, 0.07, w - 0.2, 0.2, 0.03), 0, 0.03, "coral", pid=SOFT)
        with k.right(x + w, y, h):
            k.shape(k.rr(0.1, 0.07, d - 0.2, 0.2, 0.03), 0, 0.03, "coral", pid=SOFT)

    if level == 1:
        pump(0.7, -1.75)
        pump(1.9, -1.75)
        k.tube([(2.2, 0.4, 0.55), (3.0, 0.1, 0.55), (3.0, -0.9, 0.55), (3.0, -0.9, 0)], 0.15, "yellow", 0.3)
        k.flange(3.0, -0.9, 0.1)
        k.hut(-3.2, -1.95, 1.75, 1.35, 1.45, door="right", star="left")
        k.flag(-2.7, -1.0, 1.4, 1.4)
        k.lamp(-0.3, -2.4)
        k.lamp(3.25, 1.35)
    elif level == 2:
        canopy(0.3, -3.35, 3.7, 1.4, 2.0)
        pump(1.2, -2.35)
        pump(2.8, -2.35)
        k.hut(2.55, 0.1, 1.5, 2.2, 1.7, door="right", star="right")
        k.flag(3.3, 1.7, 1.65, 1.3)
        k.drum(-3.6, -2.2)
        k.drum(-2.9, -2.35)
        k.drum(-2.2, -2.2)
        k.lamp(-4.1, -2.6)
        k.lamp(4.05, 2.7)
    else:
        k.hut(3.0, 0.5, 1.8, 2.6, 1.9, door="right", star="right")
        k.flag(3.9, 2.5, 1.85, 1.4)
        canopy(0.6, -2.55, 4.3, 1.25, 2.15)
        pump(1.7, -1.8)
        pump(3.5, -1.8)
        k.tanker(2.6, -3.3, 0, 1.0)
        k.drum(-4.6, -2.5)
        k.drum(-3.9, -2.7)
        k.drum(-3.2, -2.5)
        k.drum(-2.5, -2.7)
        k.lamp(-4.9, -3.2)
        k.lamp(-0.9, -4.0)
        k.lamp(4.95, 2.6)


ANNEXES = {
    "small_arms_factory": {"A": small_arms_a, "B": small_arms_b, "C": small_arms_c},
    "vehicle_factory": {"A": vehicle_a, "B": vehicle_b, "C": vehicle_c},
    "oil_silo": {"A": silo_a, "B": silo_b, "C": silo_c},
}
