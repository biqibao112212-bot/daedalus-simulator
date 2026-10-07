#!/usr/bin/env python3
"""Reproduce 1.5.0 exposed platform-edge evidence on CPU, using NumPy only.

Original GLB triangle IDs are retained. No simulator, renderer or GPU is used.
All imported triangles are conservatively double-sided opaque at their import
poses; runtime animation/vehicles and actual RGB visibility are outside scope.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct

import numpy as np

GROUND_HASH = '91a8fbbbe0eca7d5c9d889ae4255f65a00ca5883a6cce0666cf3c766b6c933e4'
SOURCE = 'f8ff2581914be1aa88796ab5078b88e70e36c421'


def local(node):
    if 'matrix' in node:
        return np.array(node['matrix']).reshape(4, 4, order='F')
    x, y, z, w = node.get('rotation', [0, 0, 0, 1])
    result = np.eye(4)
    result[:3, :3] = np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ]) @ np.diag(node.get('scale', [1, 1, 1]))
    result[:3, 3] = node.get('translation', [0, 0, 0])
    return result


def read_glb(path, translation):
    raw = path.read_bytes()
    assert raw[:4] == b'glTF' and struct.unpack_from('<I', raw, 4)[0] == 2
    length = struct.unpack_from('<I', raw, 12)[0]
    doc = json.loads(raw[20:20+length])
    blob = raw[28+length:]

    def accessor(index):
        acc = doc['accessors'][index]
        assert 'sparse' not in acc
        view = doc['bufferViews'][acc['bufferView']]
        dtype = np.dtype({5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}[acc['componentType']])
        components = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[acc['type']]
        return np.ndarray((acc['count'], components), dtype=dtype, buffer=blob,
                          offset=view.get('byteOffset', 0)+acc.get('byteOffset', 0),
                          strides=(view.get('byteStride', dtype.itemsize*components), dtype.itemsize)).copy()

    result = []

    def walk(index, parent):
        node = doc['nodes'][index]
        world = parent @ local(node)
        if 'mesh' in node:
            for primitive, part in enumerate(doc['meshes'][node['mesh']]['primitives']):
                assert part.get('mode', 4) == 4
                vertices = accessor(part['attributes']['POSITION']) @ world[:3, :3].T + world[:3, 3]
                indices = accessor(part['indices']).reshape(-1, 3)
                result.append((index, node['mesh'], primitive, vertices[indices]))
        for child in node.get('children', []):
            walk(child, world)

    root = np.eye(4)
    root[:3, 3] = translation
    for node in doc['scenes'][doc.get('scene', 0)]['nodes']:
        walk(node, root)
    return result


def clip(poly, axis, bound, greater):
    out = []
    for a, b in zip(poly, np.roll(poly, -1, axis=0)):
        va = (a[axis]-bound)*(1 if greater else -1)
        vb = (b[axis]-bound)*(1 if greater else -1)
        if va >= -1e-10:
            out.append(a)
        if (va > 0 and vb < 0) or (va < 0 and vb > 0):
            out.append(a+(b-a)*va/(va-vb))
    return np.array(out)


class Rays:
    def __init__(self, triangles, keys):
        self.t, self.keys = triangles, keys
        self.v0 = triangles[:, 0]
        self.e1, self.e2 = triangles[:, 1]-self.v0, triangles[:, 2]-self.v0
        self.lo, self.hi = triangles.min(1), triangles.max(1)

    def first(self, start, end, end_fraction=1-1e-5):
        origin = np.array(start)
        delta = np.array(end)-origin
        low, high = np.minimum(origin, end), np.maximum(origin, end)
        idx = np.where(np.all(self.hi >= low-1e-8, axis=1) & np.all(self.lo <= high+1e-8, axis=1))[0]
        h = np.cross(np.broadcast_to(delta, self.e2[idx].shape), self.e2[idx])
        det = np.einsum('ij,ij->i', self.e1[idx], h)
        ok = abs(det) > 1e-12
        idx, h, det = idx[ok], h[ok], det[ok]
        s = origin-self.v0[idx]
        u = np.einsum('ij,ij->i', s, h)/det
        q = np.cross(s, self.e1[idx])
        v = q @ delta / det
        frac = np.einsum('ij,ij->i', self.e2[idx], q)/det
        mask = (u >= -1e-8) & (v >= -1e-8) & (u+v <= 1+1e-8) & (frac > 1e-7) & (frac < end_fraction)
        valid = np.where(mask)[0]
        if not len(valid):
            return None
        k = valid[np.argmin(frac[valid])]
        return dict(selector=self.keys[idx[k]], fraction=float(frac[k]), point_xyz_m=(origin+delta*frac[k]).tolist())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--release', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if args.output.exists():
        raise FileExistsError(args.output)
    manifest = json.loads((args.release/'release-manifest.json').read_text())
    assert manifest['source_commit'] == SOURCE and manifest['version'] == '1.5.0'
    hashes = {}
    for entry in manifest['files']:
        payload = (args.release/entry['path']).read_bytes()
        assert len(payload) == entry['bytes']
        digest = hashlib.sha256(payload).hexdigest()
        assert digest == entry['sha256'], entry['path']
        hashes[entry['path']] = digest
    assert hashes['assets/GROUND.glb'] == GROUND_HASH
    parts, keys, dense_parts, dense_keys, ground = [], [], [], [], {}
    imports = []
    for name, shift in [('GROUND', [0, 0, 0]), ('OUTPOST', [0, 0, 0]),
                        ('TECH_CORE', [0, 0, 0]), ('POWER', [0, 0, 0]),
                        ('CALIB', [1, 2.5, 1]), ('CALIB', [2, .5, 2])]:
        imported = read_glb(args.release/'assets'/f'{name}.glb', shift)
        imports.append(dict(asset=f'{name}.glb', translation_xyz_m=shift,
                            sha256=hashes[f'assets/{name}.glb'], triangles=sum(len(t) for _, _, _, t in imported)))
        for node, mesh, primitive, tris in imported:
            selectors = [dict(asset=f'{name}.glb', translation_xyz_m=shift, node=node,
                              mesh=mesh, primitive=primitive, triangle=k) for k in range(len(tris))]
            parts.append(tris)
            keys.extend(selectors)
            if name == 'GROUND' and node == 9:
                ground[primitive] = tris
                dense_parts.append(tris)
                dense_keys.extend(selectors)
    full = Rays(np.concatenate(parts), keys)
    dense = Rays(np.concatenate(dense_parts), dense_keys)
    floor = float(ground[10][2802, 0, 1])
    features = []
    specs = [
        ('exposed_platform_edge_xpos_zneg', [84, 98], 5.6, 6.3, 1),
        ('exposed_platform_edge_xneg_zpos', [284, 286], -6.3, -5.6, -1),
        ('exposed_platform_edge_xneg_zneg', [137, 150], -3.4, -2.4, 1),
        ('exposed_platform_edge_xpos_zpos', [223, 249], 2.4, 3.4, -1),
    ]
    for name, ids, xmin, xmax, direction in specs:
        tris = ground[0][ids]
        z = float(tris[0, 0, 2])
        bottom, top = float(tris[:, :, 1].min()), float(tris[:, :, 1].max())
        assert np.max(abs(tris[:, :, 2]-z)) < 1e-8
        polygons, area = [], 0.0
        for tid, tri in zip(ids, tris):
            poly = clip(clip(tri, 0, xmin, True), 0, xmax, False)
            a = sum(np.linalg.norm(np.cross(poly[k]-poly[0], poly[k+1]-poly[0]))/2 for k in range(1, len(poly)-1))
            if a > 1e-12:
                polygons.append(dict(triangle=tid, vertices_xyz_m=poly.tolist(), area_m2=float(a)))
                area += a
        # Original adjacent faces tile the selected vertical rectangle.
        assert abs(area-(xmax-xmin)*(top-bottom)) < 1e-7
        supports = []
        for x in np.linspace(xmin, xmax, 15):
            for off in [.005, .02, .1, .3, .6, .8]:
                for side, expected, side_sign in [('lower', floor, 1), ('upper', top, -1)]:
                    zz = z+direction*off*side_sign
                    hit = dense.first([x, 3, zz], [x, -1, zz])
                    assert hit and abs(hit['point_xyz_m'][1]-expected) < 2e-6
                    supports.append(dict(side=side, edge_distance_m=off, **hit))
        viewpoints = []
        for x in [xmin+.1, (xmin+xmax)/2, xmax-.1]:
            camera = [x, floor+.35, z+direction*.9]
            support = dense.first([x, 3, camera[2]], [x, -1, camera[2]])
            assert support and abs(support['point_xyz_m'][1]-floor) < 2e-6
            footprint = []
            for dx in np.linspace(-.25, .25, 5):
                for dz in np.linspace(-.25, .25, 5):
                    hit = dense.first([x+dx, 3, camera[2]+dz], [x+dx, -1, camera[2]+dz])
                    assert hit and abs(hit['point_xyz_m'][1]-floor) < 2e-6
                    footprint.append(hit)
            probes = []
            for tx in np.linspace(xmin+.01, xmax-.01, 9):
                for height in [.02, .10, .18]:
                    target = [float(tx), bottom+height, z]
                    obstruction = full.first(camera, target)
                    assert obstruction is None, (name, camera, target, obstruction)
                    # Extend by 0.1% to confirm the named face is actually hit.
                    beyond = np.array(camera)+(np.array(target)-camera)*1.001
                    terminal = full.first(camera, beyond)
                    assert terminal and terminal['selector']['asset'] == 'GROUND.glb'
                    assert terminal['selector']['node'] == 9 and terminal['selector']['primitive'] == 0
                    assert terminal['selector']['triangle'] in ids
                    probes.append(dict(target_xyz_m=target, first_imported_mesh_blocker=None,
                                       extended_segment_target_hit=terminal))
            target = [(xmin+xmax)/2, (bottom+top)/2, z]
            d = np.array(target)-camera
            viewpoints.append(dict(camera_xyz_m=camera, camera_height_above_floor_m=.35,
                                   camera_ground_support=support, look_at_xyz_m=target,
                                   sampled_half_metre_ground_footprint=footprint,
                                   look_direction_unit=(d/np.linalg.norm(d)).tolist(),
                                   elevation_degrees=math.degrees(math.atan2(d[1], np.linalg.norm(d[[0, 2]]))),
                                   line_of_sight_probes=probes))
        # At these coordinates the default boundary colliders cannot intersect
        # camera-to-edge segments: every endpoint has |X|<14 and |Z|<7.5.
        assert max(abs(xmin), abs(xmax)) < 14 and abs(z)+.9 < 7.5
        features.append(dict(id=name, classification='exposed_single_platform_step_edge',
                             semantic_note='Single platform fascia with distinct adjacent lower/upper supports; not a repeated staircase or certified traversable step.',
                             selector=dict(asset='GROUND.glb', node=9, mesh=7, primitive=0, triangle_ids=ids,
                                           clip_x_interval_m=[xmin, xmax], constant_z_m=z, polygons=polygons),
                             continuous_selected_width_m=xmax-xmin, riser_bottom_y_m=bottom,
                             upper_support_y_m=top, lower_support_y_m=floor, support_height_change_m=top-floor,
                             riser_height_m=top-bottom, face_rectangle_area_m2=float(area),
                             lower_side_z_sign=direction, support_samples=supports,
                             sampled_upper_depth_m=.8, sampled_lower_depth_m=.8,
                             viewpoints=viewpoints))
    negative_controls = []
    for camera, target in [([-11.3, .1, 4.5], [-10.283674366772175, -.145722127, 4.5]),
                           ([11.3, .1, -4.5], [10.316346995532513, -.145722127, -4.5])]:
        blocker = full.first(camera, target)
        assert blocker and blocker['selector']['node'] == 9 and blocker['selector']['primitive'] == 3
        negative_controls.append(dict(camera_xyz_m=camera, target_xyz_m=target, first_blocker=blocker,
                                      interpretation='Old hidden riser must remain rejected.'))
    report = dict(schema='daedalus.exposed-platform-edges/1', release='1.5.0/linux-x86_64',
                  source_commit=SOURCE, ground_sha256=GROUND_HASH,
                  execution='CPU NumPy only; no simulator/renderer/GPU',
                  coordinates='Bevy world +Y up, XZ plan, metres. Convert before passing to world_frame=1 SDK.',
                  indexing='Zero-based original GLB node/mesh/primitive/triangle; hierarchy transforms applied.',
                  verified_release_payloads=len(hashes), imported_geometry=imports,
                  imported_triangle_count=len(full.t), ground_dense_triangle_count=len(dense.t),
                  support_scope='Highest GROUND_DENSE vertical intersection at each sampled XZ; not lowest under-floor hit.',
                  visibility_scope='All triangles of six imported instances, at source import poses, treated opaque and double sided. This is CPU geometric visibility, not an RGB capture.',
                  runtime_boundary_check='Default |X|=14 and |Z|=7.5 collision walls are outside all selected segment endpoint bounds.',
                  limitations=['Support sampling is not a continuous vehicle swept-volume or dynamics test.',
                               'Runtime vehicles, moving props/animations, camera-body occlusion and configured nondefault boundaries are excluded.',
                               'State-variant meshes are included together at import poses; visibility is not certified for every runtime frame.',
                               'Only clipped patches are positives; complete original triangles may extend into occluded or unsuitable regions.',
                               'No multi-step staircase or full RM2026 drawing conformity is asserted.'],
                  features=features,
                  blocked_negative_controls=negative_controls,
                  supersession='Old primitive0 [304,307] and [104,105] remain occluded/rejected as RGB positives; this adds different exposed selectors.',
                  total_unblocked_visibility_segments=sum(len(v['line_of_sight_probes']) for f in features for v in f['viewpoints']))
    with args.output.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({k: report[k] for k in ['verified_release_payloads', 'imported_triangle_count',
                                            'ground_dense_triangle_count', 'total_unblocked_visibility_segments']}))


if __name__ == '__main__':
    main()
