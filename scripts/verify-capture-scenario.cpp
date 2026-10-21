// Runtime acceptance using the public SDK only. Exact truth is offline verification.
#include <daedalus_sim_sdk/contest_client.hpp>
#include <daedalus_sim_sdk/scene_control_client.hpp>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iomanip>
#include <cmath>
#include <thread>
using namespace daedalus::sim::sdk::v1;
template<class T> void ok(const T& r){if(!r)throw std::runtime_error(r.status.message);if(r.value->status!=SceneControlStatus::Ok)throw std::runtime_error(r.value->message);}
template<class T>void arr(std::ostream& o,const T* p,int n){o<<'[';for(int i=0;i<n;i++){if(i)o<<',';o<<p[i];}o<<']';}
int main(int argc,char**argv){try{
 if(argc!=3)throw std::runtime_error("IPC OUTDIR");std::string ipc=argv[1],out=argv[2];std::filesystem::create_directories(out);
 SceneControlOptions opt;opt.session_id="learning-r3-acceptance";opt.timeout=std::chrono::milliseconds(5000);
 ContestClientOptions co;co.ipc_directory=ipc;co.scene_control=opt;co.frame_timeout=std::chrono::milliseconds(4000);ContestClient sim(co);auto connected=sim.connect();if(!connected)throw std::runtime_error(connected.message);
 SceneControlClient control(opt);ok(control.setScene(SceneMode::ShootingRange));RangeTargetMotion motion;motion.target=3;ok(control.setRangeTargetMotion(motion));motion.target=1;ok(control.setRangeTargetMotion(motion));
 TalosMetadataMapping mapping;auto opened=mapping.open(ipc+"/talos_ipc_meta");if(!opened)throw std::runtime_error(opened.message);auto reader=mapping.reader();if(!reader)throw std::runtime_error(reader.status.message);auto k=reader.value->readCameraInfo();if(!k)throw std::runtime_error(k.status.message);
 std::ofstream report(out+"/frames.jsonl");report<<std::setprecision(17);uint64_t seq=0,target_id=0;int misses=0;
 auto capture=[&](std::string name,uint64_t ack,const CaptureScenario* cfg,bool moving=false){int n=0;auto deadline=std::chrono::steady_clock::now()+std::chrono::seconds(20);while(n<8&&std::chrono::steady_clock::now()<deadline){
  auto fr=sim.nextFrame(seq);if(!fr){++misses;continue;}auto&f=*fr.value;auto&h=f.image.header;seq=h.source_sequence;if(seq<ack)continue;
  auto tr=reader.value->readGroundTruthForFrame(seq);if(!tr){++misses;continue;}auto&e=*tr.value;auto&ex=e.exposure_state;
  if(e.producer_epoch!=h.producer_epoch||e.ground_truth.timestamp_ns!=h.capture_timestamp_ns||ex.timestamp_ns!=h.capture_timestamp_ns||f.gimbal.frame_seq!=seq||f.gimbal.timestamp_ns!=h.capture_timestamp_ns)throw std::runtime_error("identity mismatch");
  const GroundTruthTarget* t=nullptr;double far=-1;for(unsigned i=0;i<e.ground_truth.target_count;i++){const auto&x=e.ground_truth.targets[i];if(x.armor_label!=3||x.armor_count!=4||(target_id&&x.target_id!=target_id))continue;double d=0;for(int j=0;j<3;j++)d+=std::pow(x.position[j]-ex.camera_position_world[j],2);if(d>far){far=d;t=&x;}}
  if(!t)continue;target_id=t->target_id;
  if(cfg){for(int j=0;j<3;j++){if(std::abs(ex.camera_position_world[j]-cfg->camera_position_world_m[j])>1e-4)throw std::runtime_error(name+" camera pose mismatch");if(!moving && std::abs(t->position[j]-cfg->target_position_world_m[j])>1e-4)throw std::runtime_error(name+" target pose mismatch");}}
  if(h.width!=1440||h.height!=1080||f.image.payload.size()!=6220800)throw std::runtime_error("native format mismatch");
  std::string raw="";if(n==0){raw=name+".rgba";std::ofstream rf(out+"/"+raw,std::ios::binary);rf.write(reinterpret_cast<const char*>(f.image.payload.data()),f.image.payload.size());}
  report<<"{\"case\":\""<<name<<"\",\"sample\":"<<n<<",\"raw\":\""<<raw<<"\",\"ack_seq\":"<<ack<<",\"producer_epoch\":"<<h.producer_epoch<<",\"frame_seq\":"<<seq<<",\"timestamp_ns\":"<<h.capture_timestamp_ns<<",\"target_id\":"<<t->target_id<<",\"camera_position_world\":";arr(report,ex.camera_position_world,3);report<<",\"camera_quaternion_wxyz\":";arr(report,ex.camera_quaternion_world_wxyz,4);report<<",\"target_position_world\":";arr(report,t->position,3);report<<",\"target_quaternion_wxyz\":";arr(report,t->world_quaternion_wxyz,4);report<<",\"intrinsics\":["<<k.value->fx<<','<<k.value->fy<<','<<k.value->cx<<','<<k.value->cy<<"],\"armors\":[";
  for(int j=0;j<4;j++){if(j)report<<',';const auto&a=t->armors[j];report<<"{\"slot\":"<<int(a.relative_slot)<<",\"position\":";arr(report,a.relative_position,3);report<<",\"normal\":";arr(report,a.outward_normal,3);report<<'}';}report<<"]}\n";report.flush();n++;
 }if(n!=8)throw std::runtime_error(name+" capture timed out");std::cerr<<name<<" frames="<<n<<" ack="<<ack<<'\n';};
 capture("baseline",0,nullptr);
 std::ofstream commands(out+"/commands.jsonl");commands<<std::setprecision(17);
 auto apply=[&](std::string name,CaptureScenario cfg){cfg.allow_partial_corner_labels=true;auto response=control.setCaptureScenario(cfg);ok(response);commands<<"{\"case\":\""<<name<<"\",\"ack_seq\":"<<response.value->applied_frame_seq<<",\"data\":"<<response.value->data_json<<"}\n";commands.flush();capture(name,response.value->applied_frame_seq,&cfg);};
 CaptureScenario cfg;cfg.seed=101;apply("default_fixture",cfg);
 cfg.camera_position_world_m[2]=1.2f;apply("camera_high",cfg);
 cfg.camera_position_world_m[2]=.4f;cfg.target_position_world_m[2]=1.05f;cfg.camera_look_at_world_m[2]=1.05f;cfg.target_rpy_deg={8,20,35};apply("target_high_tilted",cfg);
 cfg=CaptureScenario{};cfg.target_position_world_m[0]=4.4f;cfg.target_position_world_m[2]=.35f;cfg.camera_position_world_m[2]=.7f;cfg.camera_look_at_world_m={4.4f,5.8f,.4f};cfg.camera_roll_deg=12;cfg.target_rpy_deg={0,-15,45};apply("close_oblique",cfg);
 cfg=CaptureScenario{};cfg.target_position_world_m[0]=-2.4f;cfg.camera_look_at_world_m[0]=-2.4f;apply("far",cfg);
 cfg=CaptureScenario{};cfg.ambient_brightness=5;cfg.directional_illuminance_lux=100;apply("dark",cfg);
 cfg.ambient_brightness=1200;cfg.directional_illuminance_lux=60000;cfg.light_direction_world={-1,1,-1};cfg.shadows=true;apply("bright_shadow",cfg);
 auto before=control.getCaptureScenario();ok(before);auto encoded=encodeCaptureScenarioArgs(cfg);if(!encoded)throw std::runtime_error("encode failed");auto malformed=*encoded.value;malformed.insert(malformed.size()-1,",\"unknown_config\":true");auto invalid=control.setCaptureScenario(malformed);if(!invalid||invalid.value->status!=SceneControlStatus::InvalidRequest)throw std::runtime_error("invalid config was not rejected");auto after=control.getCaptureScenario();ok(after);if(before.value->data_json!=after.value->data_json)throw std::runtime_error("invalid request mutated config");commands<<"{\"invalid_atomic_rejection\":true}\n";
 cfg=CaptureScenario{};cfg.allow_partial_corner_labels=true;auto motion_cfg=control.setCaptureScenario(cfg);ok(motion_cfg);
 motion.target=3;motion.mode=RangeMotionMode::Linear;motion.direction_deg=90;motion.linear_speed_mps=.8f;motion.linear_span_m=1;auto moved=control.setRangeTargetMotion(motion);ok(moved);capture("linear_moving",moved.value->applied_frame_seq+2,&cfg,true);
 motion.mode=RangeMotionMode::LinearAndSpin;motion.spin_deg_s=90;auto combined=control.setRangeTargetMotion(motion);ok(combined);capture("combined_moving",combined.value->applied_frame_seq+2,&cfg,true);
 motion.mode=RangeMotionMode::Stationary;motion.linear_speed_mps=0;motion.spin_deg_s=0;ok(control.setRangeTargetMotion(motion));
 auto reset=control.resetCaptureScenario();ok(reset);commands<<"{\"case\":\"reset\",\"ack_seq\":"<<reset.value->applied_frame_seq<<",\"data\":"<<reset.value->data_json<<"}\n";capture("reset",reset.value->applied_frame_seq,nullptr);
 std::cerr<<"exact_metadata_misses="<<misses<<'\n';return 0;
}catch(const std::exception&e){std::cerr<<e.what()<<'\n';return 1;}}
