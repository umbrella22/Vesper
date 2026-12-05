#include "include/vesper_player_desktop/vesper_player_desktop_plugin.h"
#include <flutter/method_channel.h>
#include <flutter/plugin_registrar_windows.h>
#include <flutter/standard_method_codec.h>
#include <map>
#include <memory>
#include <mutex>

extern "C" {
#include "vesper_desktop.h"
}

namespace {
using Value = flutter::EncodableValue;
using Map = flutter::EncodableMap;

struct Frame {
  DesktopFrame pixels{};
  FlutterDesktopPixelBuffer buffer{};
  ~Frame() { vesper_desktop_free_pixels(pixels.bytes, pixels.len); }
};

struct WakeTarget {
  std::mutex lock;
  flutter::TextureRegistrar* registrar = nullptr;
  int64_t id = -1;
};
using WakeRef = std::shared_ptr<WakeTarget>;

void Mark(void* context) {
  auto& target = *static_cast<WakeRef*>(context);
  std::lock_guard<std::mutex> lock(target->lock);
  if (target->registrar && target->id >= 0) target->registrar->MarkTextureFrameAvailable(target->id);
}
void ReleaseWake(void* context) { delete static_cast<WakeRef*>(context); }

struct Output {
  WakeRef wake = std::make_shared<WakeTarget>();
  TexturePlayer* player = vesper_texture_create(new WakeRef(wake), Mark, ReleaseWake);
  bool awake = false;
  std::shared_ptr<Frame> last;
  flutter::TextureVariant texture{flutter::PixelBufferTexture([this](size_t, size_t) { return Pixels(); })};
  ~Output() { vesper_texture_destroy(player); }

  const FlutterDesktopPixelBuffer* Pixels() {
    DesktopFrame next{};
    const int state = vesper_texture_pixels(player, &next);
    if (state != 0 || !last) {
      last = std::make_shared<Frame>();
      last->pixels = next;
      static const uint8_t black[] = {0, 0, 0, 255};
      last->buffer.buffer = next.bytes ? next.bytes : black;
      last->buffer.width = next.bytes ? next.width : 1;
      last->buffer.height = next.bytes ? next.height : 1;
    }
    // Each acquisition has its own release context, even when Flutter reuses the frame.
    struct Lease { std::shared_ptr<Frame> frame; FlutterDesktopPixelBuffer buffer; };
    auto* lease = new Lease{last, last->buffer};
    lease->buffer.release_context = lease;
    lease->buffer.release_callback = [](void* context) { delete static_cast<Lease*>(context); };
    return &lease->buffer;
  }
};

class Plugin : public flutter::Plugin {
 public:
  explicit Plugin(flutter::PluginRegistrarWindows* registrar)
      : registrar_(registrar->texture_registrar()),
        channel_(registrar->messenger(), "io.github.umbrella22.vesper_player/desktop_texture",
                 &flutter::StandardMethodCodec::GetInstance()) {
    channel_.SetMethodCallHandler([this](const auto& call, auto reply) { Handle(call, std::move(reply)); });
  }
  ~Plugin() override {
    channel_.SetMethodCallHandler(nullptr);
    while (!outputs_.empty()) Remove(outputs_.begin());
  }
 private:
  using Outputs = std::map<int64_t, std::shared_ptr<Output>>;
  void Remove(Outputs::iterator it) {
    auto output = it->second;
    { std::lock_guard<std::mutex> guard(output->wake->lock); output->wake->registrar = nullptr; }
    registrar_->UnregisterTexture(it->first, [output]() {});
    outputs_.erase(it);
    SyncAwake();
  }
  void SyncAwake() {
    bool awake = false;
    for (const auto& entry : outputs_) awake |= entry.second->awake;
    SetThreadExecutionState(ES_CONTINUOUS | (awake ? ES_DISPLAY_REQUIRED : 0));
  }
  void Handle(const flutter::MethodCall<Value>& call, std::unique_ptr<flutter::MethodResult<Value>> reply) {
    const auto& method = call.method_name();
    if (method == "create") {
      auto output = std::make_shared<Output>();
      if (!output->player) { reply->Error("create", "Could not start player"); return; }
      auto id = registrar_->RegisterTexture(&output->texture);
      if (id < 0) { reply->Error("create", "Could not register the video texture"); return; }
      { std::lock_guard<std::mutex> guard(output->wake->lock); output->wake->id = id; output->wake->registrar = registrar_; }
      outputs_.emplace(id, output);
      reply->Success(Value(id));
      return;
    }
    const auto* args = call.arguments() ? std::get_if<Map>(call.arguments()) : nullptr;
    if (!args || args->count(Value("texture")) == 0) { reply->Error("invalidState", "Missing video texture"); return; }
    const auto& identity = args->at(Value("texture"));
    if (!std::holds_alternative<int64_t>(identity) && !std::holds_alternative<int32_t>(identity)) {
      reply->Error("invalidState", "Invalid video texture"); return;
    }
    auto it = outputs_.find(identity.LongValue());
    if (it == outputs_.end()) { reply->Error("invalidState", "Unknown video texture"); return; }
    if (method == "dispose") { Remove(it); reply->Success(); return; }
    if (method == "keepAwake") {
      auto found = args->find(Value("enabled"));
      const auto* enabled = found == args->end() ? nullptr : std::get_if<bool>(&found->second);
      it->second->awake = enabled && *enabled;
      SyncAwake();
      reply->Success();
      return;
    }
    if (method == "drain") {
      char* messages = vesper_texture_drain(it->second->player);
      if (!messages) { reply->Success(); return; }
      Value value{std::string(messages)};
      vesper_desktop_free_string(messages);
      reply->Success(value);
      return;
    }
    if (method == "submit") {
      auto wire = args->find(Value("wire"));
      const auto* json = wire != args->end() ? std::get_if<std::string>(&wire->second) : nullptr;
      if (!json || !vesper_texture_submit(it->second->player, json->c_str())) { reply->Error("invalidState", "Could not submit player command"); return; }
      reply->Success();
      return;
    }
    reply->NotImplemented();
  }
  flutter::TextureRegistrar* registrar_;
  flutter::MethodChannel<Value> channel_;
  Outputs outputs_;
};
}

void VesperPlayerDesktopPluginRegisterWithRegistrar(FlutterDesktopPluginRegistrarRef registrar) {
  auto* reg = flutter::PluginRegistrarManager::GetInstance()->GetRegistrar<flutter::PluginRegistrarWindows>(registrar);
  reg->AddPlugin(std::make_unique<Plugin>(reg));
}
