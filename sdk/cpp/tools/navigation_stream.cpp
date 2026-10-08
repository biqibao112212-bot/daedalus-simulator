// Line-oriented SDK adapter, for independent sensor and control processes.
// stdin: OP [JSON_ARGS]. stdout: one JSON response. Transport stays inside SDK.
#include <daedalus_sim_sdk/navigation_client.hpp>
#include <chrono>
#include <iostream>
#include <string>
using namespace daedalus::sim::sdk::v1;
int main(int argc, char** argv) {
  if (argc != 2) return 2;
  SceneControlOptions options;
  options.session_id = argv[1];
  options.first_command_id = static_cast<std::uint64_t>(
      std::chrono::duration_cast<std::chrono::microseconds>(
          std::chrono::system_clock::now().time_since_epoch()).count());
  options.timeout = std::chrono::milliseconds(500);
  NavigationClient client(options);
  std::string line;
  while (std::getline(std::cin, line)) {
    const auto split = line.find(' ');
    const auto op = line.substr(0, split);
    const auto args = split == std::string::npos ? "{}" : line.substr(split + 1);
    auto result = client.scene().request(op, args);
    if (!result) {
      std::cerr << result.status.message << '\n';
      std::cout << "{\"ok\":false,\"transport_error\":true}\n" << std::flush;
      continue;
    }
    const auto& r = *result.value;
    std::cout << "{\"ok\":" << (r.status == SceneControlStatus::Ok ? "true" : "false")
              << ",\"timestamp_ns\":" << r.timestamp_ns
              << ",\"data\":" << (r.data_json.empty() ? "null" : r.data_json)
              << "}\n" << std::flush;
    if (r.status != SceneControlStatus::Ok) std::cerr << r.message << '\n';
  }
}
