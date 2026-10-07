#!/usr/bin/env python3
"""Validate immutable RGB/supervision pairs and optionally create PNG views.
Only frame.json is a commit marker. Incomplete directories are reported, never used.
"""
import argparse, collections, hashlib, json, pathlib, struct
p=argparse.ArgumentParser();p.add_argument('capture',type=pathlib.Path);p.add_argument('--png',action='store_true');p.add_argument('--manifest',type=pathlib.Path);a=p.parse_args()
rows=[];seen=set();classes=collections.Counter();poses=set()
for path in sorted(a.capture.glob('*/frame.json')):
    j=json.loads(path.read_text()); assert j['schema']=='daedalus.navigation-frame/1' and j['complete']
    key=tuple(j[k] for k in ('producer_epoch','frame_seq','timestamp_ns'));assert all(x>0 for x in key) and key not in seen;seen.add(key)
    w,h=j['width'],j['height'];n=w*h; files={}
    for name,length in [('rgb.rgba',n*4),('semantic.u8',n),('instance.u32le',n*4),('region.u8',n)]:
        f=path.parent/name; data=f.read_bytes();assert len(data)==length,(f,len(data),length)
        files[name]={'bytes':len(data),'sha256':hashlib.sha256(data).hexdigest()}
    sem=(path.parent/'semantic.u8').read_bytes();classes.update(sem);assert set(sem)<={0,1,2,3,4,5,6,255}
    ids=[v[0] for v in struct.iter_unpack('<I',(path.parent/'instance.u32le').read_bytes())];valid={i['id'] for i in j['instances']}|{0};assert set(ids)<=valid
    assert all((x==0)==(i==0) for x,i in zip(sem,ids)), 'background/instance mismatch'
    assert len(j['world_from_camera_column_major'])==16 and len(j['world_from_body_column_major'])==16
    assert len(j['world_from_chassis_column_major'])==16
    assert all(__import__('math').isfinite(j[k]) for k in ('gimbal_chassis_yaw_rad','gimbal_pitch_rad'))
    poses.add(tuple(round(v,3) for v in j['world_from_camera_column_major']))
    if a.png:
        from PIL import Image
        rgb=Image.frombytes('RGBA',(w,h),(path.parent/'rgb.rgba').read_bytes()).convert('RGB')
        mask=Image.frombytes('P',(w,h),sem);pal=[0]*768
        for k,c in {0:(100,160,230),1:(70,170,70),2:(245,185,40),3:(220,60,60),4:(180,60,220),5:(120,120,120),6:(40,80,210),255:(0,0,0)}.items():pal[k*3:k*3+3]=c
        mask.putpalette(pal)
        for name,im in [('rgb.png',rgb),('semantic.png',mask)]:
            f=path.parent/name
            if not f.exists():
                with f.open('xb') as out: im.save(out,format='PNG')
    rows.append({'identity':key,'path':path.parent.name,'files':files})
assert rows,'no committed frame pairs'
result={'schema':'daedalus.navigation-capture-manifest/1','frames':rows,'class_pixel_counts':dict(classes),'distinct_camera_poses_1mm':len(poses),'incomplete_directories':[p.name for p in a.capture.iterdir() if p.is_dir() and not (p/'frame.json').exists()]}
if a.manifest:
    with a.manifest.open('x') as f:json.dump(result,f,indent=2)
print(json.dumps({k:v for k,v in result.items() if k!='frames'}));print('validated_frames=',len(rows))
