#pragma once
#include <flutter_plugin_registrar.h>
#ifdef FLUTTER_PLUGIN_IMPL
#define VESPER_PLUGIN_EXPORT __declspec(dllexport)
#else
#define VESPER_PLUGIN_EXPORT __declspec(dllimport)
#endif
#ifdef __cplusplus
extern "C" {
#endif
VESPER_PLUGIN_EXPORT void VesperPlayerDesktopPluginRegisterWithRegistrar(FlutterDesktopPluginRegistrarRef registrar);
#ifdef __cplusplus
}
#endif
