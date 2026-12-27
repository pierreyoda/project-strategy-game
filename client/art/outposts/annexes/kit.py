"""Modelling kit for the outposts' annexes, in the look of the painted building sheets.

Local axes: +X runs to the lower right of the picture, +Y to the upper right, Z up. The two walls that
show are therefore -Y (on the left) and +X (on the right). A pad is about ten units wide.
"""
import json
import math
import random
from contextlib import contextmanager

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

PI = math.pi
SOFT = 0  # the pass index of what is painted on a surface: hardly any line around it

# --------------------------------------------------------------------------- scene


def hexa(code):
    return tuple(((int(code[j : j + 2], 16) / 255 + 0.055) / 1.055) ** 2.4 for j in (0, 2, 4))


class Kit:
    def __init__(self):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        self.scene = bpy.context.scene
        self.stack = [Matrix.Identity(4)]
        self.next_id = 1
        self.random = random.Random(7)
        self.stacks = []  # where smoke leaves, in world units
        self.mats = {}
        m = self.material
        m("cream", "f0decb")
        m("slate", "7f8698")
        m("dark", "50576a")
        m("ink", "20232d", wear=0.0, rough=0.9)
        m("yellow", "f8b40c", rough=0.4, spec=0.5)
        m("coral", "f5311e", rough=0.6)
        m("white", "ffffff", wear=0.0, glow=0.25)
        m("glass", "0cc0d0", wear=0.0, rough=0.25, spec=0.2, glow=0.24, fade=True)
        m("shine", "6fe9ee", wear=0.0, glow=0.3)
        m("orb", "05b7c8", wear=0.0, rough=0.2, spec=0.3, glow=0.04, rim=True)
        m("amber", "ffae14", wear=0.0, glow=0.55, fade=True)
        m("brass", "e2a02c", wear=0.4, rough=0.3, spec=0.8)
        m("copper", "c67a32", rough=0.32, spec=0.7)
        m("wood", "c99350", wear=0.45)
        m("olive", "7c8658", wear=0.5)
        m("rubber", "383d4a", wear=0.35)
        m("oil", "15151d", wear=0.0, rough=0.06, spec=1.0)
        m("sheen", "4a4f68", wear=0.0, rough=0.1, spec=0.4)
        m("sand", "d9bd86", wear=0.3)

    def material(self, name, code, wear=0.4, rough=0.72, spec=0.15, glow=0.0, fade=False, rim=False):
        """A flat paint, lighter along its edges, dirtier in its corners, uneven like brushwork."""
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        t = mat.node_tree
        p = t.nodes["Principled BSDF"]
        base = (*hexa(code), 1)
        p.inputs["Roughness"].default_value = rough
        p.inputs["Specular IOR Level"].default_value = spec
        new, link = t.nodes.new, t.links.new

        def mix(kind, a, b, fac):
            n = new("ShaderNodeMix")
            n.data_type = "RGBA"
            n.blend_type = kind
            for key, v in ((6, a), (7, b), (0, fac)):
                if hasattr(v, "type") and hasattr(v, "node"):
                    link(v, n.inputs[key])
                else:
                    n.inputs[key].default_value = v
            return n.outputs[2]

        geo = new("ShaderNodeNewGeometry")
        noise = new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 0.9
        noise.inputs["Detail"].default_value = 5
        link(geo.outputs["Position"], noise.inputs["Vector"])
        ramp = new("ShaderNodeMapRange")
        link(noise.outputs[0], ramp.inputs[0])
        for i, v in zip((1, 2, 3, 4), (0.35, 0.65, 0.0, 0.2 if wear else 0.04)):
            ramp.inputs[i].default_value = v
        color = mix("MULTIPLY", base, (0.72, 0.66, 0.66, 1), ramp.outputs[0])
        if wear:
            ao = new("ShaderNodeAmbientOcclusion")
            ao.samples = 6
            ao.inputs["Distance"].default_value = 0.7
            inv = new("ShaderNodeMapRange")
            link(ao.outputs["AO"], inv.inputs[0])
            for i, v in zip((1, 2, 3, 4), (0.25, 0.95, 0.62, 0.0)):
                inv.inputs[i].default_value = v
            color = mix("MULTIPLY", color, (0.5, 0.42, 0.46, 1), inv.outputs[0])
        if rim:
            facing = new("ShaderNodeLayerWeight")
            facing.inputs[0].default_value = 0.35
            color = mix("MULTIPLY", color, (0.12, 0.3, 0.42, 1), facing.outputs["Facing"])
        if fade:
            # darker towards the top of the opening, as if the light came from within
            tex = new("ShaderNodeTexCoord")
            split = new("ShaderNodeSeparateXYZ")
            link(tex.outputs["Generated"], split.inputs[0])
            down = new("ShaderNodeMapRange")
            link(split.outputs[1], down.inputs[0])
            for i, v in zip((1, 2, 3, 4), (0.15, 1.0, 0.0, 0.75)):
                down.inputs[i].default_value = v
            color = mix("MULTIPLY", color, (0.42, 0.5, 0.6, 1), down.outputs[0])
        link(color, p.inputs["Base Color"])
        if glow:
            link(color, p.inputs["Emission Color"])
            p.inputs["Emission Strength"].default_value = glow
        mat.pass_index = 1 if name == "coral" else 0
        self.mats[name] = mat

    # ----------------------------------------------------------------------- placing

    @contextmanager
    def at(self, *loc, turn=0.0, scale=1.0, matrix=None):
        m = matrix or Matrix.Translation(Vector((*loc, 0, 0, 0)[:3]))
        if turn:
            m = m @ Matrix.Rotation(math.radians(turn), 4, "Z")
        if scale != 1.0:
            m = m @ Matrix.Scale(scale, 4)
        self.stack.append(self.stack[-1] @ m)
        yield
        self.stack.pop()

    def face(self, o, u, v):
        """A plane to draw on: its X along `u`, its Y along `v`, its Z out of the wall."""
        u, v = Vector(u).normalized(), Vector(v).normalized()
        n = u.cross(v).normalized()
        v = n.cross(u)
        return self.at(matrix=Matrix(((u.x, v.x, n.x, o[0]), (u.y, v.y, n.y, o[1]), (u.z, v.z, n.z, o[2]), (0, 0, 0, 1))))

    def left(self, x, y, z):
        return self.face((x, y, z), (1, 0, 0), (0, 0, 1))

    def right(self, x, y, z):
        return self.face((x, y, z), (0, 1, 0), (0, 0, 1))

    # ----------------------------------------------------------------------- solids

    def emit(self, bm, mat, bevel=0.0, seg=3, pid=None, sharp=35):
        me = bpy.data.meshes.new("m")
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
        for f in me.polygons:
            f.use_smooth = True
        me.set_sharp_from_angle(angle=math.radians(sharp))
        o = bpy.data.objects.new("o", me)
        self.scene.collection.objects.link(o)
        me.materials.append(self.mats[mat])
        o.matrix_world = self.stack[-1]
        if pid is None:
            pid = self.next_id
            self.next_id += 1
        o.pass_index = pid
        if bevel:
            b = o.modifiers.new("b", "BEVEL")
            b.width = bevel
            b.segments = seg
            b.limit_method = "ANGLE"
            b.angle_limit = math.radians(sharp)
            b.harden_normals = True
        return o

    def box(self, x, y, z, w, d, h, mat="cream", r=0.06, seg=3, pid=None):
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1)
        for v in bm.verts:
            v.co = Vector((x + w * (v.co.x + 0.5), y + d * (v.co.y + 0.5), z + h * (v.co.z + 0.5)))
        return self.emit(bm, mat, min(r, w / 2.05, d / 2.05, h / 2.05), seg, pid)

    def shape(self, pts, z, h, mat="cream", r=0.0, pid=None, taper=None, sharp=35):
        """A flat outline, given thickness."""
        bm = bmesh.new()
        low = [bm.verts.new((x, y, z)) for x, y in pts]
        high = [bm.verts.new((x, y, z + h)) for x, y in (taper or pts)]
        n = len(pts)
        bm.faces.new(low[::-1])
        bm.faces.new(high)
        for i in range(n):
            bm.faces.new((low[i], low[(i + 1) % n], high[(i + 1) % n], high[i]))
        return self.emit(bm, mat, r, 3, pid, sharp)

    def lathe(self, x, y, profile, mat="cream", n=48, r=0.0, pid=None, sharp=35):
        """A solid of revolution: `profile` lists (radius, height) from the bottom."""
        bm = bmesh.new()
        rows = []
        for rad, z in profile:
            rows.append([bm.verts.new((x + rad * math.cos(2 * PI * i / n), y + rad * math.sin(2 * PI * i / n), z)) for i in range(n)])
        for a, b in zip(rows, rows[1:]):
            for i in range(n):
                bm.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
        bm.faces.new(rows[0][::-1])
        bm.faces.new(rows[-1])
        return self.emit(bm, mat, r, 3, pid, sharp)

    def cyl(self, x, y, z, rad, h, mat="cream", top=None, r=0.05, n=48, pid=None):
        return self.lathe(x, y, [(rad, z), (rad if top is None else top, z + h)], mat, n, min(r, h / 2.05), pid)

    def ball(self, x, y, z, rad, mat="orb", squash=1.0, pid=None):
        bm = bmesh.new()
        bmesh.ops.create_uvsphere(bm, u_segments=40, v_segments=24, radius=rad)
        for v in bm.verts:
            v.co = Vector((x + v.co.x, y + v.co.y, z + v.co.z * squash))
        return self.emit(bm, mat, 0, 3, pid, 180)

    def tube(self, pts, rad, mat="yellow", bend=0.35, n=16, pid=None, closed=False):
        """A pipe through `pts`, its corners bent."""
        pts = [Vector(p) for p in pts]
        path = [pts[0]]
        for a, b, c in zip(pts, pts[1:], pts[2:]):
            k = min(bend, (a - b).length / 2.01, (c - b).length / 2.01)
            p, q = b + (a - b).normalized() * k, b + (c - b).normalized() * k
            for i in range(9):
                t = i / 8
                path.append(p * (1 - t) ** 2 + b * 2 * t * (1 - t) + q * t * t)
        path.append(pts[-1])
        bm = bmesh.new()
        rows = []
        side = None
        for i, p in enumerate(path):
            t = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
            if side is None:
                side = t.orthogonal().normalized()
            side = (side - t * side.dot(t)).normalized()
            up = t.cross(side)
            rows.append([bm.verts.new(p + rad * (math.cos(2 * PI * j / n) * side + math.sin(2 * PI * j / n) * up)) for j in range(n)])
        for a, b in zip(rows, rows[1:]):
            for j in range(n):
                bm.faces.new((a[j], a[(j + 1) % n], b[(j + 1) % n], b[j]))
        bm.faces.new(rows[0][::-1])
        bm.faces.new(rows[-1])
        return self.emit(bm, mat, 0, 3, pid, 60)

    def beam(self, a, b, w, mat="slate", h=None, pid=None, r=0.03):
        """A square bar from `a` to `b`."""
        a, b = Vector(a), Vector(b)
        t = (b - a).normalized()
        u = t.cross(Vector((0, 0, 1)))
        u = Vector((1, 0, 0)) if u.length < 1e-3 else u.normalized()
        v = u.cross(t)
        h = h or w
        bm = bmesh.new()
        q = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        lo = [bm.verts.new(a + u * i * w / 2 + v * j * h / 2) for i, j in q]
        hi = [bm.verts.new(b + u * i * w / 2 + v * j * h / 2) for i, j in q]
        bm.faces.new(lo[::-1])
        bm.faces.new(hi)
        for i in range(4):
            bm.faces.new((lo[i], lo[(i + 1) % 4], hi[(i + 1) % 4], hi[i]))
        return self.emit(bm, mat, r, 2, pid)

    # ----------------------------------------------------------------------- outlines

    @staticmethod
    def fillet(pts, r, n=7):
        out = []
        m = len(pts)
        for i in range(m):
            a, b, c = (Vector(pts[(i + k) % m]) for k in (-1, 0, 1))
            k = min(r, (a - b).length / 2.02, (c - b).length / 2.02)
            p, q = b + (a - b).normalized() * k, b + (c - b).normalized() * k
            for j in range(n):
                t = j / (n - 1)
                v = p * (1 - t) ** 2 + b * 2 * t * (1 - t) + q * t * t
                out.append((v.x, v.y))
        return out

    def rr(self, x, y, w, h, r=0.1):
        return self.fillet([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], r)

    @staticmethod
    def arch(x, w, h, spring, n=20):
        """A doorway's outline: straight up to `spring`, then round."""
        c = x + w / 2
        return [(x, 0), (x + w, 0)] + [(c + w / 2 * math.cos(PI * i / n), spring + (h - spring) * math.sin(PI * i / n)) for i in range(n + 1)]

    @staticmethod
    def star_points(x, y, r, tilt=0.0):
        return [(x + (r if i % 2 == 0 else r * 0.42) * math.sin(PI * i / 5 + tilt), y + (r if i % 2 == 0 else r * 0.42) * math.cos(PI * i / 5 + tilt)) for i in range(10)]

    # ----------------------------------------------------------------------- shared parts

    def pad(self, pts, h=0.42, r=0.55):
        """The stepped slate slab everything stands on. Its top is at z = 0."""
        self.shape(self.fillet(pts, r), -h, h, "slate", 0.09)

    def seams(self, lines):
        """Joints between the slab's plates."""
        for a, b in lines:
            self.beam((*a, 0.0), (*b, 0.0), 0.045, "dark", 0.02, SOFT, 0)

    def lamp(self, x, y, z=0.0, s=1.0):
        self.cyl(x, y, z, 0.3 * s, 0.52 * s, "cream", 0.27 * s, 0.05)
        self.cyl(x, y, z + 0.52 * s, 0.2 * s, 0.1 * s, "yellow", r=0.03)
        self.ball(x, y, z + 0.8 * s, 0.27 * s)

    def flag(self, x, y, z, h=1.5, s=1.0):
        self.cyl(x, y, z, 0.42 * s, 0.3 * s, "slate")
        self.cyl(x, y, z + 0.3 * s, 0.3 * s, 0.26 * s, "slate")
        self.cyl(x, y, z + 0.5 * s, 0.2 * s, h, "slate")
        top = z + 0.5 * s + h
        self.ball(x, y, top + 0.24 * s, 0.36 * s)
        # the pennant faces the viewer, streaming to the right
        k = 0.7071
        with self.face((x + 0.12 * k * s, y + 0.12 * k * s, top - 0.92 * s), (k, k, 0), (0, 0, 1)):
            self.shape(self.fillet([(0, -0.12 * s), (0.7 * s, 0.1 * s), (1.6 * s, 0.6 * s), (1.0 * s, 0.72 * s), (0, 1.0 * s)], 0.3, 6), -0.03, 0.06, "coral", 0.02)
            self.shape(self.star_points(0.5 * s, 0.46 * s, 0.29 * s), 0.03, 0.02, "white", pid=SOFT)

    def band(self, u, v, w, h, star=True, at=0.5, s=0.36):
        """The nation's colour across a wall, in the plane of the current face."""
        self.shape(self.rr(u, v, w, h, 0.04), 0, 0.035, "coral", 0.01, SOFT)
        if star:
            self.shape(self.star_points(u + w * at, v + h * 0.49, h * s), 0.035, 0.02, "white", pid=SOFT)

    def window(self, u, v, w, h, n=3, r=0.14, frame="slate"):
        self.shape(self.rr(u - 0.1, v - 0.1, w + 0.2, h + 0.2, r + 0.06), 0, 0.09, frame, 0.03)
        self.shape(self.rr(u, v, w, h, r), 0.09, 0.02, "glass", 0, SOFT)
        for i in range(n):
            a, q = u + w * i / n, w / n
            self.shape([(a + q * 0.18, v + h * 0.5), (a + q * 0.42, v + h * 0.86), (a + q * 0.66, v + h * 0.86), (a + q * 0.42, v + h * 0.5)], 0.112, 0.006, "shine", pid=SOFT)
            if i:
                self.shape(self.rr(a - 0.025, v, 0.05, h, 0.01), 0.1, 0.03, "dark", pid=SOFT)

    def door(self, u, w, h, frame="slate"):
        self.shape(self.fillet([(u - 0.16, 0), (u + w + 0.16, 0), (u + w + 0.16, h + 0.17), (u - 0.16, h + 0.17)], 0.13), 0, 0.12, frame, 0.03)
        self.shape(self.fillet([(u, 0), (u + w, 0), (u + w, h), (u, h)], 0.07), 0.12, 0.03, "yellow", 0.01)
        self.shape([(u + w * 0.49, 0), (u + w * 0.53, 0), (u + w * 0.53, h * 0.95), (u + w * 0.49, h * 0.95)], 0.15, 0.01, "copper", pid=SOFT)

    def hazard(self, u, v, w, h, z=0.0, n=None):
        """Yellow and black chevrons on a strip."""
        self.shape(self.rr(u, v, w, h, 0.02), z, 0.03, "ink", pid=SOFT)
        n = n or max(2, round(w / (h * 1.5)))
        q = w / n
        for i in range(n):
            a = u + i * q
            self.shape([(a + 0.02, v), (a + q * 0.5, v), (a + q * 0.5 + min(h, q * 0.45), v + h), (a + 0.02 + min(h, q * 0.45), v + h)], z + 0.03, 0.012, "yellow", pid=SOFT)

    def shutter(self, u, w, h, up=0.0, lit=True):
        """A bay: slate frame, ribbed door, raised by `up` of its height over a lit inside."""
        f = 0.17
        self.shape(self.fillet([(u - f, 0), (u + w + f, 0), (u + w + f, h + f), (u - f, h + f)], 0.16), 0, 0.14, "slate", 0.04)
        self.shape([(u, 0), (u + w, 0), (u + w, h), (u, h)], 0.14, 0.012, "ink", pid=SOFT)
        if up > 0 and lit:
            self.shape([(u + 0.06, 0), (u + w - 0.06, 0), (u + w - 0.06, h * up), (u + 0.06, h * up)], 0.152, 0.01, "amber", pid=SOFT)
            self.shape([(u + 0.06, 0), (u + w - 0.06, 0), (u + w * 0.8, h * up * 0.62), (u + w * 0.2, h * up * 0.62)], 0.163, 0.008, "copper", pid=SOFT)
        z = h * up
        n = max(2, round((h - z) / 0.24))
        q = (h - z) / n
        for i in range(n):
            self.box(u, z + i * q, 0.14, w, q * 0.9, 0.05, "dark", 0.02, 1, SOFT)
        self.hazard(u, z, w, 0.17, 0.19)

    def vent(self, x, y, z, w=0.8, d=0.6, h=0.24):
        self.box(x, y, z, w, d, h, "slate", 0.06)
        self.box(x + w * 0.16, y + d * 0.16, z + h, w * 0.68, d * 0.68, 0.05, "dark", 0.02)

    def chimney(self, x, y, z, h, rad=0.5, striped=True, base=True):
        if base:
            self.box(x - rad * 1.55, y - rad * 1.55, z, rad * 3.1, rad * 3.1, 0.95, "slate", 0.1)
            z += 0.95
        top = rad * 0.72
        mat = "cream" if striped else "slate"
        self.lathe(x, y, [(rad, z), (top, z + h)], mat, r=0.03)
        if striped:
            for a, b in ((0.34, 0.5), (0.66, 0.82)):
                ra, rb = rad + (top - rad) * a, rad + (top - rad) * b
                self.lathe(x, y, [(ra + 0.02, z + h * a), (rb + 0.02, z + h * b)], "coral", pid=SOFT)
        self.lathe(x, y, [(top + 0.12, z + h), (top + 0.14, z + h + 0.24)], "slate", r=0.05)
        self.cyl(x, y, z + h + 0.235, top - 0.08, 0.02, "ink", r=0, pid=SOFT)
        self.stacks.append(self.stack[-1] @ Vector((x, y, z + h + 0.24)))

    def flange(self, x, y, z, axis="z", rad=0.26, w=0.14, mat="yellow"):
        turn = {"z": Matrix(), "x": Matrix.Rotation(PI / 2, 4, "Y"), "y": Matrix.Rotation(PI / 2, 4, "X")}[axis]
        with self.at(matrix=Matrix.Translation((x, y, z)) @ turn):
            self.cyl(0, 0, -w / 2, rad, w, mat, r=0.03)

    def crate(self, x, y, z=0.0, s=0.7, mat="wood", turn=0):
        with self.at(x, y, z, turn=turn):
            self.box(-s / 2, -s / 2, 0, s, s, s * 0.82, mat, 0.04)
            for f in (self.left(-s / 2, -s / 2, 0), self.right(s / 2, -s / 2, 0)):
                with f:
                    self.shape(self.rr(s * 0.06, s * 0.06, s * 0.88, s * 0.13, 0.02), 0, 0.02, "copper" if mat == "wood" else "dark", pid=SOFT)
                    self.shape(self.rr(s * 0.06, s * 0.62, s * 0.88, s * 0.13, 0.02), 0, 0.02, "copper" if mat == "wood" else "dark", pid=SOFT)

    def drum(self, x, y, z=0.0, s=1.0, mat="dark", band="yellow"):
        """An oil drum."""
        self.cyl(x, y, z, 0.32 * s, 0.82 * s, mat, r=0.04)
        self.cyl(x, y, z + 0.3 * s, 0.335 * s, 0.22 * s, band, r=0.01, pid=SOFT)
        for h in (0.05, 0.74):
            self.cyl(x, y, z + h * s, 0.345 * s, 0.05 * s, mat, r=0.02, pid=SOFT)

    def ladder(self, a, b, w=0.42, mat="yellow", along=(1, 0, 0)):
        a, b, u = Vector(a), Vector(b), Vector(along).normalized() * w / 2
        self.beam(a - u, b - u, 0.07, mat)
        self.beam(a + u, b + u, 0.07, mat)
        n = max(2, round((b - a).length / 0.34))
        for i in range(1, n):
            p = a.lerp(b, i / n)
            self.beam(p - u, p + u, 0.055, mat)

    def rail(self, pts, h=0.42, mat="yellow", every=0.8, closed=False):
        """A handrail along `pts`."""
        run = list(pts) + ([pts[0]] if closed else [])
        for a, b in zip(run, run[1:]):
            a, b = Vector(a), Vector(b)
            up = Vector((0, 0, h))
            self.beam(a + up, b + up, 0.07, mat)
            n = max(1, round((b - a).length / every))
            for i in range(n + 1):
                p = a.lerp(b, i / n)
                self.beam(p, p + up, 0.06, mat)

    def lattice(self, a, b, w, mat="slate", bar=0.13, n=None):
        """A truss girder from `a` to `b`, square in section."""
        a, b = Vector(a), Vector(b)
        t = (b - a).normalized()
        u = t.cross(Vector((0, 0, 1)))
        u = Vector((1, 0, 0)) if u.length < 1e-3 else u.normalized()
        v = u.cross(t)
        q = [(u * i + v * j) * w / 2 for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        for c in q:
            self.beam(a + c, b + c, bar, mat)
        n = n or max(2, round((b - a).length / w))
        for i in range(n):
            p, r = a.lerp(b, i / n), a.lerp(b, (i + 1) / n)
            for k in range(4):
                c, d = q[k], q[(k + 1) % 4]
                self.beam(p + (c if i % 2 else d), r + (d if i % 2 else c), bar * 0.62, mat)

    def gantry(self, x0, x1, y, h, w=0.55, trolley=0.5, drop=1.2, mat="yellow", leg="slate"):
        """A crane bridge along X, on two slate towers. Returns where its hook hangs."""
        for x in (x0, x1):
            self.box(x - 0.45, y - 0.45, 0, 0.9, 0.9, 0.35, "slate", 0.08)
            self.lattice((x, y, 0.3), (x, y, h - w / 2), w * 0.95, leg, 0.17, n=4)
            self.box(x - 0.36, y - 0.36, h + w / 2, 0.72, 0.72, 0.2, "slate", 0.07)
        self.lattice((x0 - 0.5, y, h), (x1 + 0.5, y, h), w, mat, 0.16, n=round((x1 - x0 + 1) / 0.95))
        x = x0 + (x1 - x0) * trolley
        self.box(x - 0.4, y - 0.36, h + w / 2, 0.8, 0.72, 0.32, "slate", 0.08)
        self.box(x - 0.32, y - 0.32, h - w / 2 - 0.3, 0.64, 0.64, 0.3, "yellow", 0.06)
        z = h - w / 2 - 0.3 - drop
        self.beam((x, y, h - w / 2 - 0.3), (x, y, z), 0.08, "ink")
        return x, y, z

    def arm(self, x, y, z=0.0, s=1.0, turn=0, claw=True):
        """A yellow robot arm, reaching along its local +X."""
        with self.at(x, y, z, turn=turn, scale=s):
            self.cyl(0, 0, 0, 0.72, 0.28, "slate")
            self.cyl(0, 0, 0.28, 0.52, 0.36, "yellow", 0.42)
            for side in (-0.24, 0.24):
                self.shape_xz([(-0.32, 0.6), (0.32, 0.6), (0.24, 1.2), (-0.24, 1.2)], side - 0.09, 0.18, "yellow", 0.04)
            shoulder, elbow, wrist = Vector((0, 0, 1.15)), Vector((-0.5, 0, 2.55)), Vector((1.15, 0, 2.75))
            self.beam(shoulder, elbow, 0.36, "yellow", 0.46, r=0.1)
            self.beam(elbow, wrist, 0.32, "yellow", 0.4, r=0.1)
            for p, r in ((shoulder, 0.34), (elbow, 0.36), (wrist, 0.26)):
                self.hub(p, r, 0.62)
            self.beam(wrist, wrist + Vector((0.06, 0, -0.55)), 0.2, "slate")
            if claw:
                q = wrist + Vector((0.06, 0, -0.55))
                for k in (-1, 1):
                    self.tube([q, q + Vector((0.3 * k, 0, -0.16)), q + Vector((0.27 * k, 0, -0.48)), q + Vector((0.08 * k, 0, -0.62))], 0.07, "dark", 0.14)
            return self.stack[-1] @ (wrist + Vector((0.06, 0, -1.1)))

    def hub(self, p, r, w, mat="yellow", cap="dark"):
        """A round joint whose axis runs along Y."""
        with self.at(matrix=self.stack_free(p) @ Matrix.Rotation(PI / 2, 4, "X")):
            self.cyl(0, 0, -w / 2, r, w, mat, r=0.05)
            self.cyl(0, 0, w / 2, r * 0.55, 0.05, cap, r=0.02)

    @staticmethod
    def stack_free(p):
        return Matrix.Translation(Vector(p))

    def shape_xz(self, pts, y, w, mat, r=0.0, pid=None):
        """An outline drawn in the XZ plane, thickened along +Y from `y`."""
        with self.face((0, y + w, 0), (1, 0, 0), (0, 0, 1)):
            return self.shape(pts, 0, w, mat, r, pid)

    def belt(self, a, b, w=0.8, z=0.55, legs=True):
        """A conveyor from `a` to `b` on the ground plan, its top at `z`."""
        a, b = Vector((*a, 0)), Vector((*b, 0))
        t = (b - a).normalized()
        L = (b - a).length
        with self.at(matrix=Matrix.Translation(a) @ Matrix.Rotation(math.atan2(t.y, t.x), 4, "Z")):
            r = 0.17
            pts = [(r * math.sin(PI * i / 10) + L, z - r + r * math.cos(PI * i / 10)) for i in range(11)]
            pts += [(-r * math.sin(PI * i / 10), z - r - r * math.cos(PI * i / 10)) for i in range(11)]
            self.shape_xz(pts, -w / 2, w, "dark", 0.0)
            for side in (-w / 2 - 0.09, w / 2):
                self.box(-0.05, side, z - 0.32, L + 0.1, 0.09, 0.26, "yellow", 0.03)
            n = max(2, round(L / 0.42))
            for i in range(1, n):
                self.box(L * i / n - 0.02, -w / 2 + 0.03, z - 0.005, 0.04, w - 0.06, 0.02, "slate", 0, 1, SOFT)
            if legs:
                for i in range(max(2, round(L / 1.6))):
                    u = 0.25 + (L - 0.5) * i / max(1, round(L / 1.6) - 1)
                    for side in (-w / 2 + 0.05, w / 2 - 0.15):
                        self.box(u - 0.06, side, 0, 0.12, 0.1, z - 0.3, "slate", 0.02)

    # ----------------------------------------------------------------------- arms and vehicles

    def round(self, x, y, z, rad, h, tip="copper", band=False):
        """A cartridge standing on its rim."""
        c = h * 0.6
        self.lathe(x, y, [(rad * 1.06, z), (rad * 1.06, z + h * 0.035)], "brass", r=rad * 0.05)
        self.cyl(x, y, z + h * 0.035, rad * 0.86, h * 0.035, "copper", r=0, pid=SOFT)
        self.lathe(x, y, [(rad, z + h * 0.07), (rad * 0.97, z + c), (rad * 0.68, z + c + h * 0.08), (rad * 0.68, z + c + h * 0.15)], "brass", r=rad * 0.03, sharp=20)
        n = 14
        a, b = z + c + h * 0.15, z + h
        ogive = [(rad * 0.6 * math.cos(PI / 2 * i / n) ** 0.72 if i < n else 0.02, a + (b - a) * (i / n) ** 0.92) for i in range(n + 1)]
        self.lathe(x, y, ogive, tip, sharp=60)
        if band:
            self.lathe(x, y, [(rad * 1.01, z + h * 0.24), (rad * 1.0, z + h * 0.43)], "coral", pid=SOFT)

    RIFLE = {
        "body": [(0.0, 0.1), (0.62, 0.02), (0.72, -0.02), (0.8, 0.0), (1.55, 0.0), (1.62, 0.04), (2.35, 0.06), (2.35, 0.25), (1.6, 0.27), (1.55, 0.31), (0.75, 0.31), (0.66, 0.24), (0.0, 0.32)],
        "barrel": [(2.35, 0.12), (3.05, 0.12), (3.05, 0.09), (3.22, 0.09), (3.22, 0.24), (3.05, 0.24), (3.05, 0.2), (2.35, 0.2)],
        "clip": [(1.18, 0.02), (1.45, 0.02), (1.58, -0.52), (1.3, -0.56)],
        "grip": [(0.8, 0.02), (0.98, 0.02), (0.86, -0.36), (0.66, -0.34)],
        "sight": [(0.95, 0.31), (1.4, 0.31), (1.36, 0.45), (0.99, 0.45)],
    }

    def rifle(self, s=1.0, thick=0.16, stock="yellow", metal="dark"):
        """A rifle lying in the current plane, its butt at the origin."""
        for key, mat, t in (("barrel", metal, 0.55), ("clip", metal, 0.7), ("grip", metal, 0.6), ("body", stock, 1.0), ("sight", metal, 0.6)):
            pts = [(a * s, b * s) for a, b in self.RIFLE[key]]
            self.shape(pts, thick * (1 - t) / 2, thick * t, mat, 0.015 * s)
        self.shape([(a * s, b * s) for a, b in [(0.82, 0.06), (1.55, 0.06), (1.55, 0.25), (0.82, 0.25)]], thick, thick * 0.12, metal, 0.01, SOFT)

    def rifles(self, x, y, z, s, turn=0, lean=12, stock="yellow", n=1, step=0.5):
        """Rifles standing in a row, butt down, leaning back a little."""
        for i in range(n):
            with self.at(x, y, z, turn=turn):
                with self.at(i * step, 0, 0):
                    a = math.radians(lean)
                    with self.face((0, 0, 0), (0, math.sin(a), math.cos(a)), (-1, 0, 0)):
                        self.rifle(s, 0.13 * s, stock)

    def wheels(self, xs, y, r, w, mat="rubber", hub="yellow"):
        for x in xs:
            with self.at(matrix=Matrix.Translation((x, y, r)) @ Matrix.Rotation(PI / 2, 4, "X")):
                self.cyl(0, 0, -w / 2, r, w, mat, r=0.05)
                self.cyl(0, 0, w / 2, r * 0.5, 0.04, hub, r=0.02)

    def armor(self, x, y, z=0.0, s=1.0, turn=0, hull="cream", turret=True, gun=True, body=True):
        """A tank heading along its local +X."""
        with self.at(x, y, z, turn=turn, scale=s):
            if body:
                for side in (-0.98, 0.5):
                    r, L = 0.33, 1.25
                    track = [(L + r * math.sin(PI * i / 10) * 1.1, r - r * math.cos(PI * i / 10)) for i in range(11)]
                    track += [(-L - r * math.sin(PI * i / 10) * 1.1, r + r * math.cos(PI * i / 10)) for i in range(11)]
                    self.shape_xz(track, side, 0.48, "rubber", 0.05)
                    for i in range(5):
                        with self.at(matrix=Matrix.Translation((-1.12 + i * 0.56, side, 0.31)) @ Matrix.Rotation(PI / 2, 4, "X")):
                            self.cyl(0, 0, 0, 0.21, 0.05, "slate", r=0.03)
                            self.cyl(0, 0, 0.05, 0.09, 0.03, "yellow", r=0.01, pid=SOFT)
                pts = [(-1.5, 0.42), (1.28, 0.42), (1.62, 0.62), (0.98, 0.95), (-1.42, 0.95), (-1.62, 0.7)]
                self.shape_xz(pts, -0.82, 1.64, hull, 0.07)
                for side in (-1.04, 0.5):
                    self.box(-1.5, side, 0.66, 2.75, 0.54, 0.12, hull, 0.05)
                self.box(-1.36, -0.4, 0.95, 0.42, 0.8, 0.07, "dark", 0.02)
                for side in (-0.62, 0.62):
                    self.ball(1.36, side, 0.76, 0.09, "amber")
                with self.left(-1.3, -1.04, 0):
                    pass
            if turret:
                self.turret(0, 0, 0.95 if body else 0, hull, gun)

    def turret(self, x, y, z, hull="cream", gun=True):
        with self.at(x, y, z):
            self.cyl(-0.12, 0, 0, 0.6, 0.1, "dark", r=0.02)
            low = [(-0.92, -0.5), (-0.92, 0.5), (0.2, 0.62), (0.66, 0.3), (0.66, -0.3), (0.2, -0.62)][::-1]
            high = [(a * 0.8 - 0.05, b * 0.74) for a, b in low]
            self.shape(low, 0.1, 0.48, hull, 0.06, taper=high)
            top = [(-0.62, -0.27), (0.18, -0.27), (0.18, 0.27), (-0.62, 0.27)]
            self.shape(self.fillet(top, 0.06), 0.575, 0.03, "coral", 0.01, SOFT)
            self.cyl(-0.42, 0.12, 0.58, 0.2, 0.12, "slate", r=0.04)
            if gun:
                self.beam((0.55, 0, 0.33), (0.86, 0, 0.36), 0.32, "dark", 0.26)
                self.tube([(0.8, 0, 0.36), (2.0, 0, 0.46)], 0.085, "slate")
                self.tube([(1.86, 0, 0.449), (2.12, 0, 0.47)], 0.13, "dark")

    def tanker(self, x, y, z=0.0, s=1.0, turn=0, load="dark"):
        """A road tanker heading along its local +X."""
        with self.at(x, y, z, turn=turn, scale=s):
            self.box(-1.75, -0.5, 0.36, 3.3, 1.0, 0.18, "dark", 0.04)
            for side in (-0.56, 0.4):
                self.wheels((-1.3, -0.62, 1.12), side + 0.08, 0.34, 0.26)
            self.box(0.72, -0.62, 0.46, 0.98, 1.24, 1.05, "yellow", 0.16)
            with self.right(1.7, -0.62, 0.46):
                self.shape(self.rr(0.12, 0.48, 1.0, 0.42, 0.08), 0, 0.02, "glass", pid=SOFT)
                self.shape(self.rr(0.1, 0.06, 1.04, 0.18, 0.04), 0, 0.05, "slate", 0.02)
            with self.left(0.72, -0.62, 0.46):
                self.shape(self.rr(0.34, 0.48, 0.5, 0.4, 0.06), 0, 0.02, "glass", pid=SOFT)
            with self.at(matrix=Matrix.Translation((-1.82, 0, 1.12)) @ Matrix.Rotation(PI / 2, 4, "Y")):
                n = 6
                R, L, k = 0.6, 2.36, 0.18
                prof = [(R * math.sin(PI / 2 * i / n) * 0.98 + 0.01, k * (1 - math.cos(PI / 2 * i / n))) for i in range(n + 1)]
                prof += [(R * math.cos(PI / 2 * i / n) * 0.98 + 0.01, L - k + k * math.sin(PI / 2 * i / n)) for i in range(n + 1)]
                self.lathe(0, 0, prof, load, sharp=60)
                for a in (0.52, 1.5):
                    self.cyl(0, 0, a, R + 0.02, 0.24, "yellow", r=0.01, pid=SOFT)
            self.box(-1.0, -0.2, 1.68, 0.5, 0.4, 0.14, "slate", 0.04)

    def target(self, x, y, z=0.0, s=1.0, turn=0):
        """A shooting target on its stand, facing its local -Y."""
        with self.at(x, y, z, turn=turn, scale=s):
            for k in (-0.45, 0.45):
                self.beam((k, 0.25, 0), (k * 0.7, 0.02, 1.9), 0.13, "wood")
            self.beam((-0.42, 0.14, 0.75), (0.42, 0.14, 0.75), 0.12, "wood")
            with self.at(matrix=Matrix.Translation((0, 0, 1.35)) @ Matrix.Rotation(PI / 2, 4, "X")):
                self.cyl(0, 0, 0, 0.92, 0.12, "cream", r=0.04)
                for r, mat in ((0.74, "coral"), (0.5, "cream"), (0.27, "coral")):
                    self.cyl(0, 0, 0.12, r, 0.012 + (0.8 - r) * 0.05, mat, r=0, pid=SOFT)

    def sandbags(self, x, y, n=4, rows=2, turn=0, s=1.0):
        with self.at(x, y, 0, turn=turn, scale=s):
            for j in range(rows):
                for i in range(n - j):
                    self.box(i * 0.62 + j * 0.31, 0, j * 0.27, 0.6, 0.38, 0.3, "sand", 0.13, 4)

    # ----------------------------------------------------------------------- larger parts

    def hut(self, x, y, w=1.9, d=1.8, h=1.75, door="left", star="right", vent=True, z=0.0):
        """The crew's cabin."""
        self.box(x, y, z, w, d, h, "cream", 0.3, 5)
        self.box(x - 0.05, y - 0.05, z, w + 0.1, d + 0.1, 0.2, "slate", 0.06)
        for name, plane, long in (("left", self.left(x, y, z), w), ("right", self.right(x + w, y, z), d)):
            with plane:
                if name == star:
                    self.band(0.2, h * 0.52, long - 0.4, h * 0.3)
                else:
                    self.window(0.34, h * 0.56, long - 0.68, h * 0.24, 3, 0.1)
                if name == door:
                    self.door(long * 0.5 - 0.3, 0.6, h * 0.42)
        if vent:
            self.vent(x + w * 0.5 - 0.35, y + d * 0.5 - 0.28, z + h - 0.02, 0.7, 0.56, 0.2)

    def bunker(self, x, y, z, w, d, h, lean, mat="cream", r=0.09):
        """A block whose walls lean inwards, as the fort's do."""
        low = [(x, y), (x + w, y), (x + w, y + d), (x, y + d)]
        q = lean
        high = [(x + q, y + q), (x + w - q, y + q), (x + w - q, y + d - q), (x + q, y + d - q)]
        return self.shape(low, z, h, mat, r, taper=high)

    def lean_left(self, x, y, z, h, lean):
        return self.face((x, y, z), (1, 0, 0), (0, lean, h))

    def lean_right(self, x, y, z, h, lean):
        return self.face((x, y, z), (0, 1, 0), (-lean, 0, h))

    def slit(self, u, v, w, h=0.2):
        """A narrow lit opening in an armoured wall."""
        self.shape(self.rr(u - 0.1, v - 0.09, w + 0.2, h + 0.18, 0.07), 0, 0.07, "slate", 0.02)
        self.shape(self.rr(u, v, w, h, 0.04), 0.07, 0.02, "amber", pid=SOFT)

    def portal(self, u, w, h, bars=0):
        """An armoured doorway, lit from inside."""
        c = 0.42
        out = [(u - 0.42, 0), (u + w + 0.42, 0), (u + w + 0.42, h - 0.1), (u + w + 0.42 - c, h + 0.42), (u - 0.42 + c, h + 0.42), (u - 0.42, h - 0.1)]
        gap = [(u, 0), (u + w, 0), (u + w, h - 0.3), (u + w - 0.3, h), (u + 0.3, h), (u, h - 0.3)]
        self.shape(self.fillet(out, 0.08), 0, 0.3, "slate", 0.06)
        self.shape(gap, 0.3, 0.012, "ink", pid=SOFT)
        self.shape([(a + (0.09 if a < u + w / 2 else -0.09), max(0, b - 0.09)) for a, b in gap], 0.312, 0.01, "amber", pid=SOFT)
        self.shape([(u + 0.1, 0), (u + w - 0.1, 0), (u + w * 0.78, h * 0.55), (u + w * 0.22, h * 0.55)], 0.322, 0.008, "copper", pid=SOFT)
        for i in range(bars):
            self.box(u + w * (i + 0.5) / bars - 0.05, 0, 0.33, 0.1, h * 0.96, 0.06, "dark", 0.02, 1)
        self.hazard(u + 0.1, h + 0.1, w - 0.2, 0.2, 0.3)

    def stairs(self, x, y, r, z0, z1, a0, a1, w=0.42):
        """Steps winding up a tank, with their handrail."""
        n = max(6, round((z1 - z0) / 0.19))
        line = []
        for i in range(n + 1):
            t = i / n
            a = math.radians(a0 + (a1 - a0) * t)
            z = z0 + (z1 - z0) * t
            with self.at(x, y, z, turn=math.degrees(a)):
                self.box(r - 0.02, -0.16, -0.05, w, 0.32, 0.08, "yellow", 0.02, 1)
            p = (x + (r + w) * math.cos(a), y + (r + w) * math.sin(a))
            line.append((*p, z + 0.5))
            if i % 3 == 0:
                self.beam((*p, z), (*p, z + 0.5), 0.05, "yellow")
        self.tube(line, 0.045, "yellow", 0.02)

    def vessel(self, x, y, z, rad, L, mat="dark", bands=(), n=10):
        """A tank lying along X, its ends domed. `bands` lists (from, to, paint) along its length."""
        with self.at(matrix=Matrix.Translation((x, y, z)) @ Matrix.Rotation(PI / 2, 4, "Y")):
            k = rad * 0.38
            prof = [(max(0.02, rad * math.sin(PI / 2 * i / n)), k * (1 - math.cos(PI / 2 * i / n))) for i in range(n + 1)]
            prof += [(max(0.02, rad * math.cos(PI / 2 * i / n)), L - k + k * math.sin(PI / 2 * i / n)) for i in range(n + 1)]
            self.lathe(0, 0, prof, mat, sharp=60, n=64)
            for a, b, paint_ in bands:
                self.lathe(0, 0, [(rad + 0.02, a), (rad + 0.02, b)], paint_, pid=SOFT, n=64)

    def fill_arm(self, x, y, h=2.9, reach=1.5, turn=-90):
        """The arm that fills what stops beneath it."""
        with self.at(x, y, 0, turn=turn):
            self.cyl(0, 0, 0, 0.36, 0.25, "slate")
            self.cyl(0, 0, 0.25, 0.17, h - 0.35, "slate")
            self.ball(0, 0, h, 0.24, "yellow")
            self.tube([(0, 0, h), (reach, 0, h + 0.1), (reach, 0, h - 0.75)], 0.13, "yellow", 0.4)
            self.cyl(reach, 0, h - 1.0, 0.2, 0.28, "slate")
            self.beam((0, 0, h - 0.9), (reach * 0.6, 0, h - 0.02), 0.09, "slate")

    def ammo_box(self, x, y, z=0.0, s=1.0, turn=0, nx=3, ny=2):
        """An open box of rounds, standing on their rims."""
        with self.at(x, y, z, turn=turn, scale=s):
            w, d = nx * 0.36 + 0.22, ny * 0.36 + 0.22
            self.box(-w / 2, -d / 2, 0, w, d, 0.5, "dark", 0.05)
            with self.left(-w / 2, -d / 2, 0):
                self.shape(self.rr(0.08, 0.16, w - 0.16, 0.17, 0.03), 0, 0.02, "yellow", pid=SOFT)
            with self.right(w / 2, -d / 2, 0):
                self.shape(self.rr(0.08, 0.16, d - 0.16, 0.17, 0.03), 0, 0.02, "yellow", pid=SOFT)
            for i in range(nx):
                for j in range(ny):
                    self.round(-w / 2 + 0.29 + i * 0.36, -d / 2 + 0.29 + j * 0.36, 0.2, 0.15, 0.95)

    # ----------------------------------------------------------------------- rendering

    def render(self, path, size=1500, samples=24):
        s = self.scene
        s.render.engine = "CYCLES"
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "METAL"
        prefs.get_devices()
        for d in prefs.devices:
            d.use = d.type == "METAL"
        s.cycles.device = "GPU"
        s.cycles.samples = samples
        s.cycles.use_denoising = True
        s.cycles.max_bounces = 3
        s.render.film_transparent = True
        s.view_settings.view_transform = "Standard"
        s.world = bpy.data.worlds.new("w")
        s.world.use_nodes = True
        s.world.node_tree.nodes["Background"].inputs[0].default_value = (0.90, 0.90, 1.0, 1)
        s.world.node_tree.nodes["Background"].inputs[1].default_value = 0.6

        def sun(direction, power, color, angle):
            light = bpy.data.lights.new("s", "SUN")
            light.energy, light.color, light.angle = power, color, angle
            o = bpy.data.objects.new("s", light)
            o.rotation_euler = Vector(direction).to_track_quat("-Z", "Y").to_euler()
            s.collection.objects.link(o)

        sun((0.42, 0.7, -1.2), 2.35, (1, 0.95, 0.88), 0.3)
        sun((-1, 0.25, -0.35), 0.75, (1, 0.86, 0.8), 0.8)

        cam = bpy.data.cameras.new("c")
        cam.type = "ORTHO"
        rig = bpy.data.objects.new("c", cam)
        s.collection.objects.link(rig)
        s.camera = rig
        e = math.radians(27)
        look = Vector((-math.cos(e) * 0.70711, math.cos(e) * 0.70711, -math.sin(e)))
        rig.rotation_euler = look.to_track_quat("-Z", "Y").to_euler()
        # frame everything: measure the picture's bounds in the camera's own axes
        turn = rig.rotation_euler.to_matrix().transposed()
        lo, hi = Vector((1e9, 1e9)), Vector((-1e9, -1e9))
        for o in s.objects:
            if o.type != "MESH":
                continue
            for c in o.data.vertices:
                p = turn @ (o.matrix_world @ c.co)
                lo = Vector((min(lo.x, p.x), min(lo.y, p.y)))
                hi = Vector((max(hi.x, p.x), max(hi.y, p.y)))
        w, h = hi.x - lo.x, hi.y - lo.y
        span = max(w, h) * 1.04
        mid = (lo + hi) / 2
        rig.location = rig.rotation_euler.to_matrix() @ Vector((mid.x, mid.y, 60))
        cam.ortho_scale = span
        cam.clip_end = 200
        unit = size / w  # the sprite is `size` pixels wide, whatever its height
        s.render.resolution_x = s.render.resolution_y = round(span * unit)
        layer = s.view_layers[0]
        layer.use_pass_z = layer.use_pass_object_index = layer.use_pass_normal = layer.use_pass_material_index = True
        s.render.image_settings.media_type = "MULTI_LAYER_IMAGE"
        s.render.image_settings.file_format = "OPEN_EXR_MULTILAYER"
        s.render.image_settings.color_depth = "32"
        s.render.filepath = path + ".exr"
        bpy.ops.render.render(write_still=True)
        window = paint(path, size, turn)
        # where the smoke leaves, as shares of the picture
        res = s.render.resolution_x
        mouths = []
        for p in self.stacks:
            p = turn @ p
            x, y = (p.x - mid.x) / span * res + res / 2, res / 2 - (p.y - mid.y) / span * res
            mouths.append([(x - window[1].start) / (window[1].stop - window[1].start), (y - window[0].start) / (window[0].stop - window[0].start)])
        with open(path + ".json", "w") as f:
            json.dump({"smoke": mouths}, f)


# --------------------------------------------------------------------------- the painter's pass


def shift(a, dy, dx):
    return np.roll(np.roll(a, dy, 0), dx, 1)


def blur(a, sigma):
    r = max(1, int(sigma * 3))
    k = np.exp(-(np.arange(-r, r + 1) ** 2) / (2 * sigma * sigma))
    k /= k.sum()
    out = sum(w * shift(a, i - r, 0) for i, w in enumerate(k))
    return sum(w * shift(out, 0, i - r) for i, w in enumerate(k))


def grow(a, r):
    out = a.copy()
    n = int(math.ceil(r))
    for dy in range(-n, n + 1):
        for dx in range(-n, n + 1):
            if 0 < dy * dy + dx * dx <= r * r + 0.3:
                out = np.maximum(out, shift(a, dy, dx))
    return out


def brush(rgb, r=3):
    """A Kuwahara filter: every spot takes the calmest of its four corners, as a brush would leave it."""

    def mean(a):
        c = np.cumsum(np.cumsum(np.pad(a, ((r + 1, r), (r + 1, r), (0, 0)), "edge"), 0), 1)
        q = r + 1
        H, W = a.shape[:2]
        out = []
        for oy in (0, r):
            for ox in (0, r):
                y0, x0 = np.arange(H) + oy, np.arange(W) + ox
                box = c[np.ix_(y0 + q, x0 + q)] - c[np.ix_(y0, x0 + q)] - c[np.ix_(y0 + q, x0)] + c[np.ix_(y0, x0)]
                out.append(box / (q * q))
        return out

    means = mean(rgb)
    squares = mean(rgb * rgb)
    spread = np.stack([(s - m * m).sum(2) for m, s in zip(means, squares)])
    pick = spread.argmin(0)
    return np.take_along_axis(np.stack(means), pick[None, :, :, None], 0)[0]


def paint(path, size, turn):
    """Turn the render into the sheet's look: brushed colour under dark lines, thick around, thin inside."""
    import OpenImageIO as oiio

    f = oiio.ImageInput.open(path + ".exr")
    names, parts = [], []
    while f.seek_subimage(len(parts), 0):
        spec = f.spec()
        parts.append(f.read_image("float").reshape(spec.height, spec.width, spec.nchannels))
        names += list(spec.channelnames)
    raw = np.concatenate(parts, 2)
    f.close()

    def pick(*ends):
        for e in ends:
            for i, n in enumerate(names):
                if n.endswith(e):
                    return raw[:, :, i]
        raise KeyError((ends, names))

    rgb = np.stack([pick("Combined." + c) for c in "RGB"], 2)
    alpha = np.clip(pick("Combined.A"), 0, 1)
    index = np.rint(pick("Object Index.X", "IndexOB.X", "Object Index.V")).astype(int)
    paint_of = pick("Material Index.X", "Material Index.V", "IndexMA.X")
    depth = pick("Depth.Z", "Depth.V", "Z.X", "Depth.X")
    inside = alpha > 0.5
    rgb = rgb / np.maximum(alpha, 1e-4)[:, :, None]
    rgb = np.clip(rgb, 0, 1)
    rgb = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - 0.055)
    px = size / 1000
    index = np.where(inside, index, -1)
    depth = np.where(inside, depth, 1e6)
    outer = np.zeros(alpha.shape)
    inner = np.zeros(alpha.shape)
    for dy, dx in ((1, 0), (0, 1)):
        a, b = index, shift(index, dy, dx)
        za, zb = depth, shift(depth, dy, dx)
        jump = np.abs(za - zb)
        rim = (a >= 0) != (b >= 0)
        part = (a != b) & ~rim
        soft = part & ((a == SOFT) | (b == SOFT))
        far = (jump > 0.35) & ~rim
        outer = np.maximum(outer, rim * 1.0)
        w = np.where(far, 0.95, np.where(part & ~soft, 0.72, np.where(soft, 0.2, 0)))
        inner = np.maximum(inner, w)
    outer = np.clip(blur(grow(outer, 1.7 * px), 0.8 * px), 0, 1)
    inner = np.clip(blur(grow(inner, 1.1 * px), 0.75 * px), 0, 1)
    # spread the colour a little past the edge so that the outline has paint under it
    for _ in range(int(6 * px)):
        empty = ~inside
        acc = np.zeros_like(rgb)
        n = np.zeros(alpha.shape)
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            m = shift(inside, dy, dx) & empty
            acc += shift(rgb, dy, dx) * m[:, :, None]
            n += m
        rgb = np.where((n > 0)[:, :, None], acc / np.maximum(n, 1)[:, :, None], rgb)
        inside = inside | (n > 0)
    rgb = brush(rgb, max(2, round(2.4 * px)))
    # light catches every raised edge, dirt settles in every fold
    normal = np.stack([pick("Normal." + c) for c in "XYZ"], 2) @ np.array(turn).T
    whole = alpha > 0.98
    nx, ny = blur(normal[:, :, 0], 0.7 * px), blur(normal[:, :, 1], 0.7 * px)
    bend = (shift(nx, 0, -1) - shift(nx, 0, 1)) + (shift(ny, 1, 0) - shift(ny, -1, 0))
    near = grow((np.abs(depth - shift(depth, 1, 0)) > 0.25) * 1.0 + (np.abs(depth - shift(depth, 0, 1)) > 0.25) * 1.0, 3 * px) > 0
    bend = np.where(whole & ~near, bend, 0)
    light = np.clip(blur(np.clip(bend * px, 0, 0.5), 1.1 * px) * 2.6, 0, 0.55)[:, :, None]
    fold = np.clip(blur(np.clip(-bend * px, 0, 0.5), 1.4 * px) * 2.0, 0, 0.4)[:, :, None]
    rgb = rgb + (np.clip(rgb * 1.12 + 0.2, 0, 1) - rgb) * light
    rgb = rgb * (1 - fold * 0.6)
    # the hand is never quite even
    rng = np.random.default_rng(3)
    grain = sum(w * blur(rng.standard_normal(alpha.shape), q * px) * q * px for q, w in ((2.5, 0.022), (9, 0.03), (26, 0.03)))
    rgb = rgb * (1 + np.clip(grain, -0.09, 0.09)[:, :, None] * 1.4)
    # a touch more colour and bite
    grey = rgb.mean(2, keepdims=True)
    rgb = np.clip(grey + (rgb - grey) * 1.12, 0, 1)
    ink = np.array([0.20, 0.19, 0.215])
    m = inner[:, :, None]
    rgb = rgb * (1 - m) + (rgb * 0.3 + ink * 0.42) * m
    m = outer[:, :, None]
    rgb = rgb * (1 - m) + ink * m
    a = np.maximum(alpha, outer)
    # the last channel of the second picture tells where the nation's colour is
    nation = blur(grow((np.rint(paint_of) == 1) * 1.0, 1.0), 0.6 * px) * a
    ys, xs = np.nonzero(a > 0.03)
    window = (slice(ys.min(), ys.max() + 1), slice(xs.min(), xs.max() + 1))
    save(path + ".png", np.dstack([rgb, a])[window])
    save(path + "_nation.png", np.dstack([np.ones_like(rgb), nation])[window])
    return window


def save(path, picture):
    import OpenImageIO as oiio

    out = np.ascontiguousarray((np.clip(picture, 0, 1) * 255 + 0.5).astype(np.uint8))
    spec = oiio.ImageSpec(out.shape[1], out.shape[0], 4, "uint8")
    spec.attribute("oiio:UnassociatedAlpha", 1)
    w = oiio.ImageOutput.create(path)
    w.open(path, spec)
    w.write_image(out)
    w.close()
