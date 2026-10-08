#!/usr/bin/env python3
"""SDK-only stationary/rotation sensor acceptance. Run in an isolated simulator."""
import argparse,json,subprocess,time,statistics,math
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--sdk',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
if a.output.exists():raise FileExistsError(a.output)
proc=subprocess.Popen([str(a.sdk),'sensor-acceptance'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
def request(op,args={}):
 proc.stdin.write(op+' '+json.dumps(args)+'\n');proc.stdin.flush();r=json.loads(proc.stdout.readline())
 if not r['ok']:raise RuntimeError((op,r))
 return r['data']
try:
 request('create_session');request('initialize_navigation_episode',dict(x_m=-9,y_m=.5,z_m=3,yaw_rad=0));time.sleep(1)
 calibration=request('configure_navigation_sensors',dict(enabled=True,noise=True,seed=41))
 cursor=dict(epoch=0,after_imu_seq=0,after_scan_seq=0);phases={}
 for phase,rate in [('stationary',0),('yaw',.4),('stopped',0)]:
  imus=[];scans=[];gaps=0;end=time.monotonic()+2.5
  while time.monotonic()<end:
   request('set_chassis_velocity',dict(right_mps=0,forward_mps=0,yaw_rate_rad_s=rate,ttl_ms=250))
   r=request('get_navigation_sensors',cursor);cursor['epoch']=r['epoch'];gaps+=r['imu_gap']
   imus.extend(r['imu'])
   if r['imu']:cursor['after_imu_seq']=r['imu'][-1]['seq']
   if r['scan']:
    scans.append(r['scan']);cursor['after_scan_seq']=r['scan']['seq']
   time.sleep(.025)
  steady=imus[len(imus)//3:]
  mean=lambda key:[statistics.mean(x[key][i] for x in steady) for i in range(3)]
  gyro=mean('gyro_rad_s');accel=mean('specific_force_m_s2')
  assert abs(gyro[1]-rate)<.025,(phase,gyro)
  assert abs(math.sqrt(sum(x*x for x in accel))-9.81)<.15,(phase,accel)
  assert gaps==0 and len(imus)>250 and len(scans)>10,(phase,len(imus),len(scans),gaps)
  for s in scans:
   assert 0<s['start_ns']<s['end_ns']
   offsets=[v[3] for v in s['points']];assert offsets==sorted(offsets)
   assert all(.099<math.sqrt(sum(v[i]**2 for i in range(3)))<40.001 for v in s['points'])
  elapsed=(imus[-1]['timestamp_ns']-imus[0]['timestamp_ns'])*1e-9
  phases[phase]=dict(imu_count=len(imus),scan_count=len(scans),imu_hz=(len(imus)-1)/elapsed,gyro_mean=gyro,accel_mean=accel,imu_gaps=gaps,valid_points_median=statistics.median(len(s['points']) for s in scans))
 request('stop_chassis')
 old=cursor['epoch'];request('initialize_navigation_episode',dict(x_m=-9,y_m=.5,z_m=3,yaw_rad=0));time.sleep(.15)
 reset=request('get_navigation_sensors',cursor);assert reset['epoch']!=old
 a.output.write_text(json.dumps(dict(passed=True,phases=phases,reset_epoch_changed=True,calibration=calibration),indent=2)+'\n')
 print(a.output);print(json.dumps(phases))
finally:
 try:request('stop_chassis')
 finally:proc.stdin.close();proc.wait(timeout=2)
