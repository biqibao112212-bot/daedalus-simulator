#!/usr/bin/env python3
"""Owner-side acceptance through the installed SDK CLI and offline scoring files."""
import argparse,json,pathlib,subprocess,time,math
p=argparse.ArgumentParser();p.add_argument('--cli',type=pathlib.Path,required=True);p.add_argument('--capture',type=pathlib.Path,required=True);p.add_argument('--output',type=pathlib.Path,required=True);a=p.parse_args()
commands=[]
def command(op,args=None,ok=True):
    r=subprocess.run([str(a.cli),'nav-acceptance',op,json.dumps(args or {})],capture_output=True,text=True)
    commands.append({'op':op,'args':args,'returncode':r.returncode,'stdout':r.stdout,'stderr':r.stderr})
    assert (r.returncode==0)==ok,(op,r.stdout,r.stderr)
    return r

def frame_after(t):
    deadline=time.monotonic()+15
    while time.monotonic()<deadline:
        frames=[]
        for path in a.capture.glob('*/frame.json'):
            j=json.loads(path.read_text())
            if j['timestamp_ns']>t:frames.append(j)
        if frames:return max(frames,key=lambda x:x['timestamp_ns'])
        time.sleep(.1)
    raise RuntimeError('no committed sample after request')
def pos(j):return j['world_from_body_column_major'][12:15]
def distance(a,b):return math.hypot(a[0]-b[0],a[2]-b[2])
command('create_session');command('set_scene',{'scene':'armor'});command('get_vehicle_geometry')
command('initialize_navigation_episode',{'x_m':-4,'y_m':1,'z_m':-3.8,'yaw_rad':0})
time.sleep(2);before=frame_after(time.time_ns())
start=time.monotonic()
while time.monotonic()-start<1.3:
    command('set_chassis_velocity',{'right_mps':0.0,'forward_mps':0.7,'yaw_rate_rad_s':0,'ttl_ms':250});time.sleep(.08)
# Do not send stop: test lost-controller TTL braking.
time.sleep(.8);stopped=frame_after(time.time_ns());time.sleep(.8);later=frame_after(time.time_ns())
displacement=distance(pos(before),pos(stopped));drift=distance(pos(stopped),pos(later));assert displacement>.25,(displacement,pos(before),pos(stopped));assert drift<.10,drift
command('stop_chassis');command('set_chassis_velocity',{'right_mps':9,'forward_mps':0,'yaw_rate_rad_s':0,'ttl_ms':250},ok=False)
views=[]
for height in [2,8,16]:
    command('set_sampling_view',{'x_m':0,'y_m':height,'z_m':6,'look_x_m':0,'look_y_m':0,'look_z_m':0})
    frame=frame_after(time.time_ns());views.append(frame)
    assert abs(frame['world_from_camera_column_major'][13]-height)<.001
    assert distance(pos(later),pos(frame))<.10
command('set_chassis_velocity',{'right_mps':0,'forward_mps':1,'yaw_rate_rad_s':0,'ttl_ms':250},ok=False)
command('leave_sampling_view')
# Exercise independent chassis yaw and gimbal joints; score the full chain.
command('initialize_navigation_episode',{'x_m':-4,'y_m':1,'z_m':-3.8,'yaw_rad':0.7})
time.sleep(1)
def multiply(a,b):return [[sum(a[i][k]*b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]
def rx(q):
    c,s=math.cos(q),math.sin(q);return [[1,0,0,0],[0,c,-s,0],[0,s,c,0],[0,0,0,1]]
def ry(q):
    c,s=math.cos(q),math.sin(q);return [[c,0,s,0],[0,1,0,0],[-s,0,c,0],[0,0,0,1]]
def matrix(col):return [[col[j*4+i] for j in range(4)] for i in range(4)]
errors=[]
for yaw,pitch in [(0,-math.radians(25)),(.4,-.2),(-.5,-.7)]:
    command('set_navigation_gimbal',{'yaw_rad':yaw,'pitch_rad':pitch})
    frame=frame_after(time.time_ns())
    assert abs(frame['gimbal_chassis_yaw_rad']-yaw)<1e-5
    assert abs(frame['gimbal_pitch_rad']-pitch)<1e-5
    t=[[1,0,0,-.0018309999723],[0,1,0,.194811643337],[0,0,1,-.191965559403],[0,0,0,1]]
    predicted=matrix(frame['world_from_chassis_column_major'])
    for step in [ry(yaw),rx(pitch),t,rx(math.radians(25))]:predicted=multiply(predicted,step)
    actual=matrix(frame['world_from_camera_column_major'])
    error=max(abs(predicted[i][j]-actual[i][j]) for i in range(4) for j in range(4));errors.append(error);assert error<1e-4,error
for scene in ['shooting_range','energy','armor']:command('set_scene',{'scene':scene})
result={'schema':'daedalus.navigation-runtime-smoke/1','drive_displacement_m':displacement,'timeout_drift_m':drift,'initial_body':pos(before),'stopped_body':pos(stopped),'aerial_heights_m':[v['world_from_camera_column_major'][13] for v in views],'kinematic_matrix_max_abs_errors':errors,'commands':commands,'pass':True}
with a.output.open('x') as f:json.dump(result,f,indent=2)
print(json.dumps({k:v for k,v in result.items() if k!='commands'}))
