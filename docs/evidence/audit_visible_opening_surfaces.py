#!/usr/bin/env python3
"""CPU-only supplemental geometry/visibility evidence; requires NumPy."""
from pathlib import Path
import json,struct,numpy as np
import argparse,hashlib,collections,math
p=argparse.ArgumentParser();p.add_argument('--asset',type=Path,required=True);p.add_argument('--output',type=Path,required=True);args=p.parse_args();ASSET=args.asset
HASH='91a8fbbbe0eca7d5c9d889ae4255f65a00ca5883a6cce0666cf3c766b6c933e4'
assert hashlib.sha256(ASSET.read_bytes()).hexdigest()==HASH
assert not args.output.exists()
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
T=triangles(9,3)
def clipping(poly,axis,bound,greater):
 out=[]
 for a,b in zip(poly,np.roll(poly,-1,axis=0)):
  va=(a[axis]-bound)*(1 if greater else -1);vb=(b[axis]-bound)*(1 if greater else -1)
  if va>=-1e-10:out.append(a)
  if (va>0 and vb<0) or (va<0 and vb>0):out.append(a+(b-a)*va/(va-vb))
 return np.array(out)
def surface(role,ids,primitive=3,clip=None,association='beam_body'):
 ts=triangles(9,primitive)[ids];polys=[]
 for k,tri in zip(ids,ts):
  poly=tri
  if clip:
   for axis,lower,upper in clip:
    poly=clipping(poly,axis,lower,True)
    if len(poly):poly=clipping(poly,axis,upper,False)
  if len(poly)>=3:
   area=sum(np.linalg.norm(np.cross(poly[i]-poly[0],poly[i+1]-poly[0]))/2 for i in range(1,len(poly)-1))
   if area>1e-10:polys.append(dict(triangle_id=k,vertices_xyz_m=poly.tolist(),area_m2=float(area)))
 assert polys
 v=np.concatenate([p['vertices_xyz_m'] for p in polys]);return dict(role=role,association=association,node=9,mesh=7,primitive=primitive,triangle_ids=ids,clip_axis_lower_upper=clip,polygons=polys,bounds_xyz_m=[v.min(0).tolist(),v.max(0).tolist()])
def topology(ids):
 verts={};faces=[];edges=collections.defaultdict(list)
 for f,tri in enumerate(T[ids]):
  vs=[]
  for p in tri:
   k=tuple(np.round(p,6));vs.append(verts.setdefault(k,len(verts)))
  faces.append(vs)
  for a,b in zip(vs,vs[1:]+vs[:1]):edges[tuple(sorted((a,b)))].append(f)
 adj=[set() for _ in faces]
 for fs in edges.values():
  for f in fs:adj[f].update(fs)
 seen={0};todo=[0]
 while todo:
  for q in adj[todo.pop()]-seen:seen.add(q);todo.append(q)
 assert len(seen)==len(ids) and all(len(e)==2 for e in edges.values())
 # Check that no outside primitive-3 triangle shares a whole welded shell edge.
 shell_edges=set()
 for tri in T[ids]:
  vs=[tuple(np.round(v,6)) for v in tri]
  for a,b in zip(vs,vs[1:]+vs[:1]):shell_edges.add(tuple(sorted((a,b))))
 shared=0;selected=set(ids)
 for k,tri in enumerate(T):
  if k in selected:continue
  vs=[tuple(np.round(v,6)) for v in tri]
  shared+=sum(tuple(sorted((a,b))) in shell_edges for a,b in zip(vs,vs[1:]+vs[:1]))
 assert shared==0
 return dict(outside_primitive3_shared_edges=shared,weld_rounding_decimal_places=6,vertices=len(verts),edges=len(edges),faces=len(faces),connected=True,every_edge_has_two_incident_faces=True,euler_characteristic=len(verts)-len(edges)+len(faces))
outer={
 'outer_low_beam_zpos':dict(top=[2094,2097],x_negative=[2096,2098,2099,2101,2104,2106,2125,2128],x_positive=[2110,2111,2113,2114,2115,2119,2120,2121],z_negative_end=[2100,2105,2108,2112],z_positive_end=[2117,2118,2122,2123],z_negative_top_bevel=[2107,2109],z_positive_top_bevel=[2093,2095],end_undersides=[2102,2103,2116,2124],opening_soffit=[2126,2127]),
 'outer_low_beam_zneg':dict(top=[1922,1956],x_negative=[1930,1932,1935,1936,1937,1940,1942,1943],x_positive=[1924,1925,1926,1948,1949,1951,1952,1953],z_negative_end=[1938,1939,1944,1947],z_positive_end=[1927,1929,1933,1934],z_negative_top_bevel=[1945,1946],z_positive_top_bevel=[1921,1923],end_undersides=[1928,1931,1941,1950],opening_soffit=[1954,1955])}
beams=[]
for name,groups in outer.items():
 ids=sorted(k for group in groups.values() for k in group);assert len(ids)==len(set(ids))==36
 beams.append(dict(id=name,association_basis='single closed 36-triangle shell containing the audited soffit; geometric opening context, not a traversability label',topology=topology(ids),surfaces=[surface(role,ids) for role,ids in groups.items()]))
# End rails are shared neighboring terrain, not automatically dedicated supports.
beams[0]['adjacent_support_candidates']=[surface('shared_curb_near_zmin',[0,307],clip=[[0,float(T[2126,:,0].min()),float(T[2126,:,0].max())]],association='adjacent_shared_curb_not_proven_dedicated_support'),surface('shared_curb_near_zmax',[243,244],primitive=0,clip=[[0,float(T[2126,:,0].min()),float(T[2126,:,0].max())]],association='adjacent_shared_curb_not_proven_dedicated_support')]
beams[1]['adjacent_support_candidates']=[surface('shared_curb_near_zmax',[265,272],clip=[[0,float(T[1954,:,0].min()),float(T[1954,:,0].max())]],association='adjacent_shared_curb_not_proven_dedicated_support'),surface('shared_curb_near_zmin',[159,164],primitive=0,clip=[[0,float(T[1954,:,0].min()),float(T[1954,:,0].max())]],association='adjacent_shared_curb_not_proven_dedicated_support')]
inner=[('inner_low_arch_zpos',[67,71],{'z_positive_front':[66,95],'z_negative_back':[68,70],'top':[94,107]},[60,63,64,65,69,72,73,91,92,93,96,97,98,101,103],{'x_negative_post':[85,86,88,89,90,99,100,102],'x_positive_post':[61,62,74,75,76,77]}),('inner_low_arch_zneg',[200,204],{'z_negative_front':[199,232],'z_positive_back':[202,203],'top':[233,261]},[194,197,198,201,205,206,207,228,229,230,234,235,236,237,238],{'x_positive_post':[216,217,218,219,220,222,224,231],'x_negative_post':[195,196,208,209,210,211]})]
for name,soffit,groups,junction,posts in inner:
 v=T[soffit].reshape(-1,3);low,high=v.min(0),v.max(0);clip=[[0,float(low[0]),float(high[0])],[1,float(low[1]),float(low[1]+.1000001)]]
 surfaces=[surface('opening_soffit',soffit)]+[surface(role,ids,clip=clip,association='conservative_beam_core_requires_clipping') for role,ids in groups.items()]
 beams.append(dict(id=name,association_basis='core directly above audited soffit; monolithic arch merges into posts, so complete-triangle semantics are not assumed at joints',core_clip=clip,surfaces=surfaces,junctions=[surface('end_junctions',junction,association='opening_frame_junction_not_pure_beam_or_post')],supports=[surface(role,ids,association='local_post_below_end_junction_not_beam') for role,ids in posts.items()],pure_x_end_caps=[],unknown_rule='Outside listed/clipped core, joint and post subsets remains unknown; no invented X end cap'))
# CPU occlusion: opaque/double-sided GROUND_DENSE alone can disqualify a view.
parts=[triangles(9,p) for p in range(22)];tt=np.concatenate(parts);keys=np.array([(p,k) for p,t in enumerate(parts) for k in range(len(t))]);v0=tt[:,0];e1=tt[:,1]-v0;e2=tt[:,2]-v0;lo=tt.min(1);hi=tt.max(1)
def first_blocker(start,end):
 o=np.array(start);d=np.array(end)-o;low=np.minimum(o,end);high=np.maximum(o,end);idx=np.where(np.all(hi>=low-1e-7,axis=1)&np.all(lo<=high+1e-7,axis=1))[0]
 h=np.cross(np.broadcast_to(d,e2[idx].shape),e2[idx]);det=np.einsum('ij,ij->i',e1[idx],h);ok=abs(det)>1e-10;idx=idx[ok];h=h[ok];det=det[ok];s=o-v0[idx];u=np.einsum('ij,ij->i',s,h)/det;q=np.cross(s,e1[idx]);v=q@d/det;f=np.einsum('ij,ij->i',e2[idx],q)/det;mask=(u>=-1e-7)&(v>=-1e-7)&(u+v<=1+1e-7)&(f>1e-5)&(f<1-1e-4)
 if not mask.any():return None
 candidates=np.where(mask)[0];i=candidates[np.argmin(f[candidates])];return dict(primitive=int(keys[idx[i],0]),triangle=int(keys[idx[i],1]),fraction=float(f[i]),point_xyz_m=(o+d*f[i]).tolist())
steps=[]
for name,x,zsign,dirsign,ids,wall_ids in [('step_edge_xneg_zpos',-10.283674366772175,1,-1,[304,307],[1489,1492,1493]),('step_edge_xpos_zneg',10.316346995532513,-1,1,[104,105],[313,314,317])]:
 probes=[]
 for dist in [.8,1.2,1.8]:
  for zabs in [4.1,4.8,5.6,6.5,7.1]:
   for y in [0,.15,.4]:
    for dz in [-.3,0,.3]:
     cam=[x+dirsign*dist,y,zsign*zabs+dz];target=[x,-.145722127,zsign*zabs];block=first_blocker(cam,target);assert block is not None
     probes.append(dict(camera_xyz_m=cam,target_xyz_m=target,horizontal_standoff_m=dist,first_blocker=block))
 cam=[-11.3 if zsign==1 else 11.3,.1,4.5*zsign];target=[x,-.145722127,4.5*zsign]
 steps.append(dict(id=name,target=dict(node=9,mesh=7,primitive=0,triangle_ids=ids),recommended_positive_views=[],status='existing_selected_risers_are_occluded_from_checked_ordinary_road_views; do not use as RGB-positive targets',occluding_wall_selector=dict(node=9,mesh=7,primitive=3,triangle_ids=wall_ids),view_tests=len(probes),unoccluded_tests=0,diagnostic_view=dict(camera_xyz_m=cam,target_xyz_m=target,optical_heading_about_world_y_rad=-math.pi/2 if zsign==1 else math.pi/2,optical_elevation_deg=math.degrees(math.atan2(target[1]-cam[1],abs(x-cam[0]))),distance_to_riser_xz_m=abs(x-cam[0]),first_blocker=first_blocker(cam,target),purpose='observe occluding wall / reproduce rejection, not a stair positive'),probes=probes))
# Record explicitly tested ordinary-floor support and side-face visibility.
for step in steps:
    road_points=sorted(set((v['camera_xyz_m'][0],v['camera_xyz_m'][2]) for v in step['probes']))
    for x,z in road_points:
        hit=first_blocker([x,3,z],[x,-.3,z]);assert hit is not None and abs(hit['point_xyz_m'][1]+.245722294)<.002
    step['flat_ordinary_floor_xz_points_verified']=len(road_points)
    step['floor_height_tolerance_m']=.002
    step['supersedes']='RGB-positive suitability of f91dcf3 vertical_step_riser selectors; original face coordinates remain correct'
for beam,face in zip(beams,[2113,1935,70,202]):
    target=T[face].mean(0);normal=normals(T[[face]])[0][0];camera=target+normal*.9;camera[1]=.15
    block=first_blocker(camera,target);assert block is None
    beam['side_visibility_probe']={'camera_xyz_m':camera.tolist(),'target_xyz_m':target.tolist(),'target_primitive':3,'target_triangle':face,'first_ground_dense_blocker':block,'scope':'Static GROUND_DENSE line of sight only; not rendered RGB or full-scene/dynamic visibility'}
report=dict(schema='daedalus.opening-visible-surfaces/1',asset_sha256=HASH,node=9,mesh=7,execution='CPU NumPy; no simulator/GPU',units='Bevy +Y up, metres; all indices zero-based original GLB',beams=beams,steps=steps,scope='Conservative static geometry association; no assertion every face is visible in every frame. Full-scene nearest-surface occlusion still required.')
with args.output.open('x') as f:json.dump(report,f,indent=2);f.write('\n')
print(json.dumps({'beam_ids':[b['id'] for b in beams],'inner_zneg_top':inner[1][2]['top'],'step_tests':sum(s['view_tests'] for s in steps),'visible_step_tests':0},indent=2))
