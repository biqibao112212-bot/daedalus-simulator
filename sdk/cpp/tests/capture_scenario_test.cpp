#include <daedalus_sim_sdk/scene_control_client.hpp>
#include <limits>
#include <string>
using namespace daedalus::sim::sdk::v1;
int main(){CaptureScenario a;auto x=encodeCaptureScenarioArgs(a);if(!x||x.value->find("camera_position_world_m")==std::string::npos)return 1;a.camera_look_at_world_m=a.camera_position_world_m;if(encodeCaptureScenarioArgs(a))return 2;a=CaptureScenario{};a.light_direction_world={0,0,0};if(encodeCaptureScenarioArgs(a))return 3;a=CaptureScenario{};a.ambient_brightness=std::numeric_limits<float>::quiet_NaN();if(encodeCaptureScenarioArgs(a))return 4;a=CaptureScenario{};a.target=1;if(encodeCaptureScenarioArgs(a))return 5;a=CaptureScenario{};a.target_position_world_m[2]=4;if(encodeCaptureScenarioArgs(a))return 6;return 0;}
