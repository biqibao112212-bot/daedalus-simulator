#!/usr/bin/env python3
"""CPU-only immutable GROUND.glb terrain audit. Requires NumPy; no renderer/GPU.
Triangle IDs are zero-based in original GLB primitive index accessor order.
This is documentation evidence generation, not simulator implementation.
"""
from pathlib import Path
import argparse,hashlib,json,struct,numpy as np
parser=argparse.ArgumentParser();parser.add_argument('--asset',type=Path,required=True);parser.add_argument('--output',type=Path,required=True);args=parser.parse_args()
ASSET=args.asset
EXPECTED='91a8fbbbe0eca7d5c9d889ae4255f65a00ca5883a6cce0666cf3c766b6c933e4'
assert hashlib.sha256(ASSET.read_bytes()).hexdigest()==EXPECTED,'Face selectors require the exact 1.5.0 asset'
assert not args.output.exists(),'Do not overwrite evidence' 
b=ASSET.read_bytes();n=struct.unpack_from('<I',b,12)[0];j=json.loads(b[20:20+n]);blob=b[28+n:]
def accessor(i):
 a=j['accessors'][i];v=j['bufferViews'][a['bufferView']];dtype={5126:'<f4',5125:'<u4',5123:'<u2',5121:'u1'}[a['componentType']];c={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4}[a['type']];d=np.dtype(dtype)
 return np.ndarray((a['count'],c),dtype=d,buffer=blob,offset=v.get('byteOffset',0)+a.get('byteOffset',0),strides=(v.get('byteStride',d.itemsize*c),d.itemsize)).copy()
def local(n):
 if 'matrix' in n:return np.array(n['matrix']).reshape(4,4,order='F')
 x,y,z,w=n.get('rotation',[0,0,0,1]);T=np.eye(4);T[:3,:3]=np.array([[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],[2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],[2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]])@np.diag(n.get('scale',[1,1,1]));T[:3,3]=n.get('translation',[0,0,0]);return T
world={}
def walk(i,T):
 world[i]=T@local(j['nodes'][i])
 for child in j['nodes'][i].get('children',[]):walk(child,world[i])
for node in j['scenes'][j.get('scene',0)]['nodes']:walk(node,np.eye(4))
def triangles(node,primitive):
 p=j['meshes'][j['nodes'][node]['mesh']]['primitives'][primitive];v=accessor(p['attributes']['POSITION']);T=world[node];v=v@T[:3,:3].T+T[:3,3];idx=accessor(p['indices']).reshape(-1,3);return v[idx]
def normals(t):
 n=np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0]);length=np.linalg.norm(n,axis=1);return n/np.maximum(length[:,None],1e-20),length/2

def group(name,kind,p,ids,**extra):
 t=triangles(9,p)[ids];n,a=normals(t);plane=np.concatenate([n,-np.einsum('ij,ij->i',n,t[:,0])[:,None]],axis=1);angles=np.degrees(np.arccos(np.clip(abs(n[:,1]),0,1)))
 return dict(id=name,kind=kind,node=9,node_name='GROUND_DENSE',mesh=7,primitive=p,triangle_ids=ids,bounds_xyz_m=np.round([t.min((0,1)),t.max((0,1))],9).tolist(),area_m2=float(a.sum()),inclination_deg_range=[float(angles.min()),float(angles.max())],planes_nxyz_d=np.round(plane,10).tolist(),**extra)
features=[]
def add(*a,**kw):
 f=group(*a,**kw);features.append(f);return f
for name,ids in {
 'plateau_xneg_zpos':[296,298,305,306,309,310,312,317],
 'plateau_xpos_zneg':[85,86,87,88,89,101,107,110],
 'plateau_xpos_zpos':[234,235,236,240,250,251,271,274],
 'plateau_xneg_zneg':[112,135,136,138,140,141,142,146],
}.items():add(name,'single_level_platform_tread',0,ids,height_above_main_floor_m=.2)
add('step_edge_xneg_zpos','vertical_step_riser',0,[304,307],height_m=.2,full_height_z_interval_m=[3.688739,7.489262],not_staircase=True)
add('step_edge_xpos_zneg','vertical_step_riser',0,[104,105],height_m=.2,full_height_z_interval_m=[-7.510737,-3.710215],not_staircase=True)
for name,ids in {
 'outer_ramp_xneg_zpos':[295,297],'outer_ramp_xpos_zneg':[76,77],
 'crossing_approach_zpos':[311,313],'crossing_approach_zneg':[99,100],
 'crest_ramp_zpos':[210,212],'crest_ramp_zneg':[187,188],
 'inner_arch_approach_zpos':list(range(29,36)),'inner_arch_approach_zneg':list(range(57,64)),
 'platform_approach_xpos_zpos':[248,252,253,256],'platform_approach_xneg_zneg':[132,133,134,139],
 'central_plateau_approach_zpos':[13,15,72],'central_plateau_approach_zneg':[50,66],
}.items():add(name,'piecewise_planar_ramp',0,ids,periodic_undulating_road=False)
for name,ids in {'upper_tread_xneg_zneg':[125,127,128,129,130,131],'upper_tread_xpos_zpos':[260,261,262,263,264,265]}.items():add(name,'upper_platform_tread',0,ids,height_above_main_floor_m=.4,not_staircase=True)
# Aggregate every collidable GROUND_DENSE primitive; ray tests are double-sided.
parts=[triangles(9,p) for p in range(22)];all_t=np.concatenate(parts);keys=np.array([(p,k) for p,t in enumerate(parts) for k in range(len(t))]);v0=all_t[:,0];e1=all_t[:,1]-v0;e2=all_t[:,2]-v0;lo=all_t.min(1);hi=all_t.max(1);det=e1[:,0]*e2[:,2]-e1[:,2]*e2[:,0]
def hits(x,z):
 ids=np.where((abs(det)>1e-12)&(lo[:,0]<=x+1e-7)&(hi[:,0]>=x-1e-7)&(lo[:,2]<=z+1e-7)&(hi[:,2]>=z-1e-7))[0];dx=x-v0[ids,0];dz=z-v0[ids,2];u=(dx*e2[ids,2]-dz*e2[ids,0])/det[ids];v=(e1[ids,0]*dz-e1[ids,2]*dx)/det[ids];ok=(u>=-1e-6)&(v>=-1e-6)&(u+v<=1+1e-6);ys=v0[ids,1]+u*e1[ids,1]+v*e2[ids,1];return [(float(y),keys[i].tolist()) for y,i in zip(ys[ok],ids[ok])]
def segment_hits(start,end):
 origin=np.array(start);d=np.array(end)-origin;h=np.cross(np.broadcast_to(d,e2.shape),e2);det2=np.einsum('ij,ij->i',e1,h);ids=np.where(abs(det2)>1e-10)[0];ss=origin-v0[ids];u=np.einsum('ij,ij->i',ss,h[ids])/det2[ids];q=np.cross(ss,e1[ids]);v=q@d/det2[ids];tt=np.einsum('ij,ij->i',e2[ids],q)/det2[ids];ok=(u>=-1e-7)&(v>=-1e-7)&(u+v<=1+1e-7)&(tt>1e-7)&(tt<1-1e-7)
 return [{'point_xyz_m':(origin+d*frac).tolist(),'primitive_triangle':keys[i].tolist()} for frac,i in zip(tt[ok],ids[ok])]
beams=[('outer_low_beam_zpos',[2126,2127],[.4,-.1,5.95],[1.3,-.1,5.95]),('outer_low_beam_zneg',[1954,1955],[-1.3,-.1,-5.95],[-.4,-.1,-5.95]),('inner_low_arch_zpos',[67,71],[-4.65,.05,4.8],[-4.65,.05,5.6]),('inner_low_arch_zneg',[200,204],[4.68,.05,-5.6],[4.68,.05,-4.8])]
for name,ids,start,end in beams:
 f=add(name,'short_overhead_soffit',3,ids);ts=triangles(9,3)[ids];n,_=normals(ts);d=-n[0]@ts[0,0];bounds=ts.reshape(-1,3);a=bounds.min(0);b=bounds.max(0);clear=[];floor_refs=set()
 # Corners plus 7x7 interior grid; the selected underside is planar.
 points=[(x,z) for x in [a[0],b[0]] for z in [a[2],b[2]]]+[(x,z) for x in np.linspace(a[0]+1e-4,b[0]-1e-4,7) for z in np.linspace(a[2]+1e-4,b[2]-1e-4,7)]
 for x,z in points:
  ceiling=-(n[0,0]*x+n[0,2]*z+d)/n[0,1];below=[(y,key) for y,key in hits(x,z) if y<ceiling-1e-4];floor,key=max(below,key=lambda a:a[0]);clear.append(ceiling-floor);floor_refs.add(tuple(key))
 f.update(vertical_clearance_m=[min(clear),max(clear)],strict_interior_vertical_clearance_m=[min(clear[4:]),max(clear[4:])],clearance_samples=len(points),closed_footprint_note="Boundary samples may touch jambs/lips; free-space portal uses strict interior and full collision filtering",support_primitive_triangles=[list(v) for v in sorted(floor_refs)],opening_point_segment_xyz_m=[start,end],point_segment_intersections=segment_hits(start,end),vehicle_passage_certified=False)
 assert not f['point_segment_intersections']
for name,ids in {'octagonal_soffit_xneg_zneg':[1961,1962,1963,1970,1971,1973],'octagonal_soffit_xpos_zpos':[2132,2134,2135,2142,2143,2145]}.items():add(name,'overhead_cavity_not_confirmed_through_passage',3,ids,nominal_floor_to_soffit_m=.650782,passage_label_allowed=False)
probes=[]
for y in [-.15,0,.15,.3]:
 for start,end in [([-14.1,y,-5.65],[-11,y,-5.65]),([-12.6,y,-7.55],[-12.6,y,-3.95])]:
  collisions=segment_hits(start,end);assert collisions;probes.append(dict(start_xyz_m=start,end_xyz_m=end,intersections=collisions))
report=dict(schema='daedalus.normal-map-terrain-audit/1',execution='CPU NumPy only; no simulator or GPU invocation',asset_file='assets/GROUND.glb',asset_sha256=EXPECTED,source_release='1.5.0/linux-x86_64',axes='Bevy right-handed +Y up; X/Z plan; metre',indexing='zero-based GLB node, mesh, primitive and triangle in original index-accessor order; no remeshing',ground_dense_node_world_matrix_column_major=world[9].flatten(order='F').tolist(),ground_dense_triangle_count=len(all_t),main_floor=dict(node=9,mesh=7,primitive=10,triangle_ids=[2802,2803],y_m=float(triangles(9,10)[2802,0,1])),features=features,blocked_octagon_probe_segments=probes,classification_limits=['feature names are geometric annotations, not official competition names','catalogued stairs are single risers/platform levels, not a confirmed repeated staircase','catalogued undulation is piecewise ramps/crests/drop-offs, not a periodic wave road','AABB is a search window; label only listed triangles or ray-confirmed free volumes','no vehicle traversal or dynamics tested; point segment clearance is not swept-volume clearance','GROUND_SPLAT is visual marking, not the GROUND_DENSE collider; other static assets and runtime walls require separate occlusion/collision handling'])
with args.output.open('x') as f:json.dump(report,f,indent=2);f.write('\n')
print(json.dumps({'features':len(features),'triangles_audited':len(all_t),'beam_clearances':{f['id']:f['vertical_clearance_m'] for f in features if 'vertical_clearance_m' in f}},indent=2))
