#include <daedalus_sim_sdk/navigation_client.hpp>
#include <iostream>
#include <chrono>
using namespace daedalus::sim::sdk::v1;
int main(int argc,char** argv) {
  if(argc<3 || argc>4) { std::cerr << "Usage: daedalus_navigation SESSION OP [JSON_ARGS]\n"; return 2; }
  SceneControlOptions options; options.session_id=argv[1];
  options.first_command_id=static_cast<std::uint64_t>(std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::system_clock::now().time_since_epoch()).count());
  NavigationClient client(options);
  auto result=client.scene().request(argv[2],argc==4?argv[3]:"{}");
  if(!result) {std::cerr << result.status.message << '\n';return 1;}
  auto& r=*result.value;
  std::cout << "command_id=" << r.command_id << " applied_frame_seq=" << r.applied_frame_seq << " message=" << r.message << "\n" << r.data_json << '\n';
  return r.status==SceneControlStatus::Ok?0:1;
}
