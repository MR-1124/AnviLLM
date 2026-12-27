#!/usr/bin/env python3
"""Work out the brain's shape and every expert's place ahead of time.

    python3 tools/bake_brain.py brain_mri_nevit_dilmen-nih3d.glb

Needs numpy, scipy and contourpy. Writes data/brain-scan.bin: surface, contour lines and expert
places from the 3D scan. The scan ends just below the brain stem; the start of the spinal cord
under it is drawn by hand, see cord().

Scan: "Brain Model", NIH 3D entry 3DPX-002739, by Nevit Dilmen, CC BY.

Every expert keeps MARGIN to the surface in all directions, so it stays inside the outline
from every angle and its glow does too.
"""
import json
import struct
import sys
from pathlib import Path

import contourpy
import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

ROOT = Path(__file__).resolve().parent.parent
LAYERS, EXPERTS = 40, 256
VOXEL = 0.2
MARGIN = 1.7
# Dots along the grooves and on the skin between them.
GROOVE_POINTS, CROWN_POINTS = 8500, 3000
GROOVE = 0.25
# Dots on the brain stem and the cord, which are thin and would otherwise get only a few.
STEM_POINTS, CORD_POINTS = 650, 450
CORD_TOP, CORD_BOTTOM = -17.6, -25.5
CENTER_Y = 9.0
LOW = np.array([-26.0, -24.0, -32.0])
SHAPE = np.array([261, 271, 321])


def grid():
    axes = [LOW[i] + VOXEL * np.arange(SHAPE[i]) for i in range(3)]
    return np.meshgrid(*axes, indexing="ij", sparse=True)


def load_glb(path):
    data = Path(path).read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    info = json.loads(data[20 : 20 + size])
    blob = data[28 + size :]
    primitive = info["meshes"][0]["primitives"][0]

    def read(index, kind, width):
        accessor = info["accessors"][index]
        view = info["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        return np.frombuffer(blob, kind, accessor["count"] * width, start).reshape(-1, width)

    points = read(primitive["attributes"]["POSITION"], "<f4", 3).astype(float)
    faces = read(primitive["indices"], "<u4", 1).reshape(-1, 3)
    # Millimetres with the front along -x, to the app's space with the front along +z.
    turn = lambda v: np.stack([v[:, 2], v[:, 1], -v[:, 0]], 1)
    return turn(points - [0, 85, 0]) * 0.32 + [0, CENTER_Y, 0], faces


def solid_from_mesh(points, faces, radius):
    """The filled scan, with holes and grooves narrower than twice the radius closed."""
    corners = points[faces]
    shell = np.zeros(SHAPE, bool)
    steps = 6
    for i in range(steps + 1):
        for j in range(steps + 1 - i):
            weights = np.array([i, j, steps - i - j]) / steps
            at = np.einsum("fcx,c->fx", corners, weights)
            shell[tuple(np.rint((at - LOW) / VOXEL).astype(int).T)] = True
    gap = ndimage.distance_transform_edt(~shell) * VOXEL
    regions, _ = ndimage.label(gap > radius)
    solid = ndimage.distance_transform_edt(regions != regions[0, 0, 0]) * VOXEL > radius
    return solid, gap


def cerebrum_only(solid):
    """Leave out the cerebellum and the brain stem, as in the terminal brain."""
    x, y, z = grid()
    y = (y - CENTER_Y) / 0.32 + 85
    x, z = x / 0.32, z / 0.32
    cerebellum = ((z + 42) / 34) ** 2 + ((y - 35) / 20) ** 2 + (x / 48) ** 2 < 1
    stem = (np.abs(x) < 16) & (y < 52)
    return solid & ~cerebellum & ~stem


def places(solid):
    """Layers from back to front, the same room for each, experts spread evenly in a layer."""
    depth = ndimage.distance_transform_edt(solid) * VOXEL
    room, count = ndimage.label(depth >= MARGIN)
    room = room == 1 + np.argmax(ndimage.sum_labels(room > 0, room, range(1, count + 1)))
    voxels = np.argwhere(room) * VOXEL + LOW
    voxels = voxels[np.lexsort((voxels[:, 0], voxels[:, 1], voxels[:, 2]))]
    random = np.random.default_rng(7)
    result = []
    for slab in np.array_split(voxels, LAYERS):
        chosen = slab[random.choice(len(slab), EXPERTS, replace=False)]
        for _ in range(25):
            _, owner = cKDTree(chosen).query(slab)
            size = np.maximum(np.bincount(owner, minlength=EXPERTS), 1)
            chosen = np.stack(
                [np.bincount(owner, slab[:, i], EXPERTS) / size for i in range(3)], 1
            )
        result.append(slab[cKDTree(slab).query(chosen)[1]])
    result = np.concatenate(result)
    index = tuple(np.rint((result - LOW) / VOXEL).astype(int).T)
    print(f"  {len(voxels) * VOXEL**3:.0f} units of room, closest expert to the surface "
          f"{depth[index].min():.2f}")
    return result


def surface(solid, gap):
    """Dots on the outside. Most follow the grooves, where the filled skin has a gap to the
    scan below it, because the grooves are what makes the folds visible."""
    skin = np.argwhere(solid & (ndimage.distance_transform_edt(solid) < 1.01))
    slope = np.stack(np.gradient(ndimage.gaussian_filter(solid.astype(np.float32), 4)), -1)
    outward = -slope[tuple(skin.T)]
    outward /= np.maximum(np.linalg.norm(outward, axis=1, keepdims=True), 1e-9)
    depth = ndimage.gaussian_filter(gap, 1)[tuple(skin.T)]
    random = np.random.default_rng(3)
    order = random.permutation(len(skin))
    skin, outward, depth = skin[order], outward[order], depth[order]
    at = (skin + random.uniform(-0.5, 0.5, skin.shape)) * VOXEL + LOW

    def spread(wanted, count):
        """Indices of about `count` dots at even distances."""
        low, high = 0.1, 4.0
        for _ in range(14):
            spacing = (low + high) / 2
            _, first = np.unique(np.floor(at[wanted] / spacing), axis=0, return_index=True)
            low, high = (spacing, high) if len(first) > count else (low, spacing)
        return wanted[first]

    groove = spread(np.flatnonzero(depth > GROOVE), GROOVE_POINTS)
    crown = spread(np.flatnonzero(depth <= GROOVE), CROWN_POINTS)
    print(f"  {np.mean(depth > GROOVE):.0%} of the skin is groove")
    chosen = np.r_[groove, crown]
    strength = np.r_[np.clip((depth[groove] - GROOVE) / 0.3, 0, 1), np.full(len(crown), -0.8)]
    return at[chosen], outward[chosen], strength


def contours(closed):
    """Outlines of a few slices, as closed loops. The level ones light up with the context."""
    smooth = ndimage.gaussian_filter(closed.astype(np.float32), 2.5)
    points, edges = [], []

    def loops(axis, at, ring):
        flat = np.take(smooth, int(round((at - LOW[axis]) / VOXEL)), axis)
        first, second = [i for i in range(3) if i != axis]
        for line in contourpy.contour_generator(z=flat.T).lines(0.5):
            lengths = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))] * VOXEL
            count = int(lengths[-1] / 0.9)
            if count < 14:
                continue
            even = np.linspace(0, lengths[-1], count, endpoint=False)
            loop = np.full((count, 3), at, float)
            loop[:, first] = LOW[first] + VOXEL * np.interp(even, lengths, line[:, 0])
            loop[:, second] = LOW[second] + VOXEL * np.interp(even, lengths, line[:, 1])
            start = sum(map(len, points))
            points.append(loop)
            edges.extend((start + i, start + (i + 1) % count, ring) for i in range(count))

    for ring, y in enumerate([0.5, 7.0, 13.5, 20.0]):
        loops(1, y, ring)
    for z in [-14.0, 0.0, 13.0]:
        loops(2, z, 255)
    for x in [-9.0, 9.0]:
        loops(0, x, 255)
    return np.concatenate(points), edges


def is_stem(at):
    """The scanned stem where it shows below the brain, without the cerebellum behind it."""
    x, y, z = at.T
    return (np.abs(x - 0.4) < 3.4) & (y < -7) & (z > -11.6) & (z < -4.5)


def stem_surface(solid):
    """More dots on the scanned stem, as bright as the grooves."""
    skin = np.argwhere(solid & (ndimage.distance_transform_edt(solid) < 1.01))
    skin = skin[is_stem(skin * VOXEL + LOW)]
    slope = np.stack(np.gradient(ndimage.gaussian_filter(solid.astype(np.float32), 2)), -1)
    outward = -slope[tuple(skin.T)]
    outward /= np.maximum(np.linalg.norm(outward, axis=1, keepdims=True), 1e-9)
    random = np.random.default_rng(5)
    chosen = random.choice(len(skin), min(STEM_POINTS, len(skin)), replace=False)
    at = (skin[chosen] + random.uniform(-0.5, 0.5, (len(chosen), 3))) * VOXEL + LOW
    return at, outward[chosen], np.full(len(chosen), 0.7)


def cord_at(y, angle):
    """Hand-drawn: carries on from the end of the scanned stem, a little thinner and further
    back on the way down, as the real cord does."""
    down = (CORD_TOP - y) / (CORD_TOP - CORD_BOTTOM)
    width = 1.0 - 0.3 * down
    outward = np.stack([np.cos(angle), np.zeros_like(angle), np.sin(angle)], -1)
    x = 0.5 + 1.9 * width * outward[..., 0]
    z = -8.8 - 1.5 * down + 1.35 * width * outward[..., 2]
    return np.stack([x, np.broadcast_to(y, x.shape), z], -1), outward


def cord():
    """Dots and lines for the start of the spinal cord."""
    random = np.random.default_rng(9)
    y = random.uniform(CORD_BOTTOM, CORD_TOP, CORD_POINTS)
    at, outward = cord_at(y, random.uniform(0, 2 * np.pi, CORD_POINTS))
    dots = at, outward, np.full(CORD_POINTS, 0.7)
    points, edges = [], []
    turn = np.linspace(0, 2 * np.pi, 14, endpoint=False)
    for y in [-18.5, -22.0, CORD_BOTTOM]:
        start = sum(map(len, points))
        points.append(cord_at(np.full(14, y), turn)[0])
        edges += [(start + i, start + (i + 1) % 14, 255) for i in range(14)]
    for angle in np.pi * np.array([0.25, 0.75, 1.25, 1.75]):
        start = sum(map(len, points))
        points.append(cord_at(np.linspace(CORD_TOP, CORD_BOTTOM, 9), np.full(9, angle))[0])
        edges += [(start + i, start + i + 1, 255) for i in range(8)]
    return dots, (np.concatenate(points), edges)


def check_outline(solid, neurons):
    """Smallest distance from any expert to the outline, over a full turn."""
    x, y, z = (np.argwhere(solid)[::3] * VOXEL + LOW).T
    closest = 9.0
    for yaw in np.linspace(0, 2 * np.pi, 72, endpoint=False):
        def flat(x, y, z, pitch=0.20):
            side, near = x * np.cos(yaw) + z * np.sin(yaw), z * np.cos(yaw) - x * np.sin(yaw)
            up, near = (y * np.cos(pitch) - near * np.sin(pitch),
                        y * np.sin(pitch) + near * np.cos(pitch))
            scale = 170 / (170 - near)
            return tuple(np.rint(np.stack([side, up]) * scale / VOXEL).astype(int) + 250)
        picture = np.zeros((500, 500), bool)
        picture[flat(x, y, z)] = True
        inside = ndimage.distance_transform_edt(ndimage.binary_closing(picture)) * VOXEL
        closest = min(closest, inside[flat(*neurons.T)].min())
    print(f"  closest expert to the outline from 72 angles: {closest:.2f}")
    assert closest > MARGIN * 0.75


def write(name, neurons, surface, wires):
    fixed = lambda v: np.rint(v * 1000).astype("<i2")
    at, normal, ridge = surface
    points, edges = wires
    data = b"AXB1" + struct.pack("<4I", len(neurons), len(at), len(points), len(edges))
    data += fixed(neurons).tobytes() + fixed(at).tobytes()
    data += np.rint(np.c_[normal, ridge] * 127).astype("i1").tobytes()
    data += fixed(points).tobytes()
    data += b"".join(struct.pack("<HHB", *edge) for edge in edges)
    (ROOT / "data" / name).write_bytes(data)
    print(f"  {name}: {len(data)} bytes, {len(at)} surface points, {len(edges)} lines")


def main():
    points, faces = load_glb(sys.argv[1])
    closed, _ = solid_from_mesh(points, faces, 1.2)
    print(f"  volume {closed.sum() * VOXEL**3 / 0.32**3 / 1000:.0f} cm3")
    neurons = places(cerebrum_only(closed))
    check_outline(closed, neurons)
    # Wider grooves too, for the skin on which they are drawn.
    skin, gap = solid_from_mesh(points, faces, 2.4)
    cord_dots, (cord_points, cord_edges) = cord()
    dots = [np.concatenate(parts) for parts in
            zip(surface(skin, gap), stem_surface(closed), cord_dots)]
    points, edges = contours(closed)
    edges += [(len(points) + a, len(points) + b, ring) for a, b, ring in cord_edges]
    write("brain-scan.bin", neurons, dots, (np.concatenate([points, cord_points]), edges))


main()
