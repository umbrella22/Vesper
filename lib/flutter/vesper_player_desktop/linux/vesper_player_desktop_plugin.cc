#include "include/vesper_player_desktop/vesper_player_desktop_plugin.h"
extern "C" {
#include "vesper_desktop.h"
}

struct Pixels {
  FlPixelBufferTexture parent_instance;
  TexturePlayer* player;
  DesktopFrame last;
  guint inhibit;
};
using PixelsClass = FlPixelBufferTextureClass;
G_DEFINE_TYPE(Pixels, pixels, fl_pixel_buffer_texture_get_type())

static void clear_frame(Pixels* self) {
  vesper_desktop_free_pixels(self->last.bytes, self->last.len);
  self->last = {};
}

static gboolean copy_pixels(FlPixelBufferTexture* base, const uint8_t** data,
                            uint32_t* width, uint32_t* height, GError**) {
  auto* self = reinterpret_cast<Pixels*>(base);
  DesktopFrame next{};
  const int state = vesper_texture_pixels(self->player, &next);
  if (state != 0) {
    clear_frame(self);
    self->last = next;
  }
  static const uint8_t black[] = {0, 0, 0, 255};
  *data = self->last.bytes ? self->last.bytes : black;
  *width = self->last.bytes ? self->last.width : 1;
  *height = self->last.bytes ? self->last.height : 1;
  return TRUE;
}

static void pixels_finalize(GObject* object) {
  auto* self = reinterpret_cast<Pixels*>(object);
  vesper_texture_destroy(self->player);
  clear_frame(self);
  G_OBJECT_CLASS(pixels_parent_class)->finalize(object);
}
static void pixels_class_init(PixelsClass* klass) {
  G_OBJECT_CLASS(klass)->finalize = pixels_finalize;
  FL_PIXEL_BUFFER_TEXTURE_CLASS(klass)->copy_pixels = copy_pixels;
}
static void pixels_init(Pixels*) {}

struct WakeTarget {
  GWeakRef registrar;
  GWeakRef texture;
};
static void mark(void* context) {
  auto* target = static_cast<WakeTarget*>(context);
  g_autoptr(FlTextureRegistrar) registrar = FL_TEXTURE_REGISTRAR(g_weak_ref_get(&target->registrar));
  g_autoptr(FlTexture) texture = FL_TEXTURE(g_weak_ref_get(&target->texture));
  if (registrar && texture) fl_texture_registrar_mark_texture_frame_available(registrar, texture);
}
static void release_wake(void* context) {
  auto* target = static_cast<WakeTarget*>(context);
  g_weak_ref_clear(&target->registrar);
  g_weak_ref_clear(&target->texture);
  delete target;
}

struct Plugin {
  FlTextureRegistrar* registrar;
  GHashTable* textures;
};

static void keep_awake(Pixels* texture, bool active) {
  auto* app = g_application_get_default();
  if (!app || !GTK_IS_APPLICATION(app)) return;
  auto* gtk = GTK_APPLICATION(app);
  if (active && !texture->inhibit) {
    texture->inhibit = gtk_application_inhibit(gtk, gtk_application_get_active_window(gtk),
        GTK_APPLICATION_INHIBIT_IDLE, "Video playback");
  } else if (!active && texture->inhibit) {
    gtk_application_uninhibit(gtk, texture->inhibit);
    texture->inhibit = 0;
  }
}

static void release_plugin(gpointer data) {
  auto* plugin = static_cast<Plugin*>(data);
  GHashTableIter iter;
  gpointer texture;
  g_hash_table_iter_init(&iter, plugin->textures);
  while (g_hash_table_iter_next(&iter, nullptr, &texture)) {
    keep_awake(static_cast<Pixels*>(texture), false);
    fl_texture_registrar_unregister_texture(plugin->registrar, FL_TEXTURE(texture));
  }
  g_hash_table_unref(plugin->textures);
  g_object_unref(plugin->registrar);
  delete plugin;
}

static void handle(FlMethodChannel*, FlMethodCall* call, gpointer data) {
  auto* plugin = static_cast<Plugin*>(data);
  const char* method = fl_method_call_get_name(call);
  FlValue* args = fl_method_call_get_args(call);
  g_autoptr(FlValue) value = nullptr;
  if (g_str_equal(method, "create")) {
    auto* texture = static_cast<Pixels*>(g_object_new(pixels_get_type(), nullptr));
    auto* target = new WakeTarget;
    g_weak_ref_init(&target->registrar, plugin->registrar);
    g_weak_ref_init(&target->texture, texture);
    texture->player = vesper_texture_create(target, mark, release_wake);
    if (!texture->player || !fl_texture_registrar_register_texture(plugin->registrar, FL_TEXTURE(texture))) {
      g_object_unref(texture);
      fl_method_call_respond_error(call, "create", "Could not register the video texture", nullptr, nullptr);
      return;
    }
    const int64_t id = fl_texture_get_id(FL_TEXTURE(texture));
    gint64* key = g_new(gint64, 1);
    *key = id;
    g_hash_table_insert(plugin->textures, key, texture);
    value = fl_value_new_int(id);
  } else {
    auto* identity = fl_value_get_type(args) == FL_VALUE_TYPE_MAP ? fl_value_lookup_string(args, "texture") : nullptr;
    const int64_t id = identity && fl_value_get_type(identity) == FL_VALUE_TYPE_INT ? fl_value_get_int(identity) : -1;
    auto* texture = static_cast<Pixels*>(g_hash_table_lookup(plugin->textures, &id));
    if (!texture) {
      fl_method_call_respond_error(call, "invalidState", "Unknown video texture", nullptr, nullptr);
      return;
    }
    if (g_str_equal(method, "submit")) {
      auto* wire = fl_value_lookup_string(args, "wire");
      if (!wire || fl_value_get_type(wire) != FL_VALUE_TYPE_STRING ||
          !vesper_texture_submit(texture->player, fl_value_get_string(wire))) {
        fl_method_call_respond_error(call, "invalidState", "Could not submit player command", nullptr, nullptr);
        return;
      }
    } else if (g_str_equal(method, "drain")) {
      char* messages = vesper_texture_drain(texture->player);
      if (messages) {
        value = fl_value_new_string(messages);
        vesper_desktop_free_string(messages);
      }
    } else if (g_str_equal(method, "keepAwake")) {
      auto* enabled = fl_value_lookup_string(args, "enabled");
      keep_awake(texture, enabled && fl_value_get_type(enabled) == FL_VALUE_TYPE_BOOL && fl_value_get_bool(enabled));
    } else if (g_str_equal(method, "dispose")) {
      keep_awake(texture, false);
      fl_texture_registrar_unregister_texture(plugin->registrar, FL_TEXTURE(texture));
      g_hash_table_remove(plugin->textures, &id);
    } else {
      fl_method_call_respond_not_implemented(call, nullptr);
      return;
    }
  }
  fl_method_call_respond_success(call, value, nullptr);
}

void vesper_player_desktop_plugin_register_with_registrar(FlPluginRegistrar* registrar) {
  auto* textures = fl_plugin_registrar_get_texture_registrar(registrar);
  auto* plugin = new Plugin{FL_TEXTURE_REGISTRAR(g_object_ref(textures)),
      g_hash_table_new_full(g_int64_hash, g_int64_equal, g_free, g_object_unref)};
  g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
  g_autoptr(FlMethodChannel) channel = fl_method_channel_new(fl_plugin_registrar_get_messenger(registrar),
      "io.github.umbrella22.vesper_player/desktop_texture", FL_METHOD_CODEC(codec));
  fl_method_channel_set_method_call_handler(channel, handle, plugin, release_plugin);
}
