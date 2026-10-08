#pragma once
#include <daedalus_sim_sdk/scene_control_client.hpp>
#include <sstream>
#include <iomanip>
namespace daedalus::sim::sdk::v1 {
// All motion is local to the camera-carrying vehicle; never a range target.
class NavigationClient {
 public:
  explicit NavigationClient(SceneControlOptions options) : scene_(std::move(options)) {}
  ClientResult<SceneControlResponse> createSession() { return scene_.createSession(); }
  ClientResult<SceneControlResponse> geometry() { return scene_.request("get_vehicle_geometry"); }
  ClientResult<SceneControlResponse> sensorCalibration() { return scene_.request("get_navigation_sensor_calibration"); }
  ClientResult<SceneControlResponse> configureSensors(bool enabled=true, bool noise=true, unsigned seed=41, unsigned rays_per_sample=20) {
    return scene_.request("configure_navigation_sensors", std::string("{\"enabled\":") + (enabled?"true":"false") + ",\"noise\":" + (noise?"true":"false") + ",\"seed\":" + std::to_string(seed) + ",\"rays_per_physics_sample\":" + std::to_string(rays_per_sample) + "}");
  }
  ClientResult<SceneControlResponse> sensors(std::uint64_t epoch, std::uint64_t after_imu, std::uint64_t after_scan) {
    return scene_.request("get_navigation_sensors", "{\"epoch\":" + std::to_string(epoch) + ",\"after_imu_seq\":" + std::to_string(after_imu) + ",\"after_scan_seq\":" + std::to_string(after_scan) + "}");
  }
  ClientResult<SceneControlResponse> scanChunk(std::uint64_t epoch, std::uint64_t scan, std::uint64_t offset) {
    return scene_.request("get_navigation_scan_chunk", "{\"epoch\":" + std::to_string(epoch) + ",\"scan_seq\":" + std::to_string(scan) + ",\"point_offset\":" + std::to_string(offset) + "}");
  }
  ClientResult<SceneControlResponse> drive(double right_mps, double forward_mps, double yaw_rad_s, unsigned ttl_ms=250) {
    std::ostringstream s; s << std::setprecision(9) << "{\"right_mps\":" << right_mps << ",\"forward_mps\":" << forward_mps << ",\"yaw_rate_rad_s\":" << yaw_rad_s << ",\"ttl_ms\":" << ttl_ms << '}';
    return scene_.request("set_chassis_velocity",s.str());
  }
  ClientResult<SceneControlResponse> stop() { return scene_.request("stop_chassis"); }
  ClientResult<SceneControlResponse> initialize(double x,double y,double z,double yaw) {
    std::ostringstream s; s << std::setprecision(9) << "{\"x_m\":" << x << ",\"y_m\":" << y << ",\"z_m\":" << z << ",\"yaw_rad\":" << yaw << '}';
    return scene_.request("initialize_navigation_episode",s.str());
  }
  SceneControlClient& scene() { return scene_; }
 private: SceneControlClient scene_;
};
}
