cmake_minimum_required(VERSION 3.16)
project(vesper_player_desktop LANGUAGES CXX)
set(PLUGIN_NAME vesper_player_desktop_plugin)
add_library(${PLUGIN_NAME} SHARED vesper_player_desktop_plugin.cc)
apply_standard_settings(${PLUGIN_NAME})
# Flutter copies the plugin into bundle/lib without relinking it at install time.
set_target_properties(${PLUGIN_NAME} PROPERTIES
  CXX_VISIBILITY_PRESET hidden
  BUILD_WITH_INSTALL_RPATH TRUE
  INSTALL_RPATH "$ORIGIN"
)
target_include_directories(${PLUGIN_NAME} INTERFACE "${CMAKE_CURRENT_SOURCE_DIR}/include")
target_link_libraries(${PLUGIN_NAME} PRIVATE flutter PkgConfig::GTK)
include(../native/runtime.cmake)
