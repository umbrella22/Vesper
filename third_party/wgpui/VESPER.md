# WGPUI in Vesper

The desktop example links the framework library from the published
[`wgpui` 0.4.1 crate](https://crates.io/crates/wgpui/0.4.1). The Cargo
archive has SHA-256 `2dc6846274a0b8745581ab1502bbd0f7420b81bd3e3b3bb9e07a8826719fab57`.
Its VCS metadata identifies [upstream revision 2c65a2a](https://github.com/Muktidaya/wgpui/tree/2c65a2af2f47b5bc5948af588c3e3166685c5530).
This directory includes the library sources, Windows resources, upstream README
and license. The normalized manifest omits the upstream example targets.
Cargo resolves the framework's remaining dependencies through Vesper's lockfile.

## Local changes

- The public window and platform APIs expose surface capabilities and display
  headroom. An optional output shader converts the composed scene to the
  negotiated native format. The default SDR path uses the framework's original
  window format.
- The renderer can compose GPU elements and controls into a float intermediate.
  Final-drawable capture accounts for the actual bytes per pixel in SDR,
  10-bit PQ and extended-linear FP16. Vesper supplies the video mapping and
  display transfer functions from the desktop player.
- The embedded surface can resize when the decoded frame dimensions change,
  release its textures and wake a producer waiting
  for presentation when the player replaces a source. The event loop ignores
  native events queued for a window after the application has released it.
- Native file drops collect winit's per-file notifications into an ordered batch
  for the target window. A submitted batch replaces its hover preview and
  restores pointer input after keyboard navigation.

- Updated the `wgpu` dependency to `31.0.1` (`Cargo.toml`, `src/platform/atlas.rs`,
  `src/platform/renderer.rs`, `src/platform/renderer/window_output.rs`, and
  `src/platform/surface_registry.rs`) for `TextureDescriptor`,
  `TextureViewDescriptor`, and `Queue::submit` compatibility.

The patch touches `src/elements/wgpu_surface.rs`, `src/platform.rs`,
`src/platform/{platform,renderer,window}.rs`, `src/window.rs` and the public
exports in `src/wgpui.rs`. The output pass is in
`src/platform/renderer/window_output.rs`.

## Attribution

The [upstream license](LICENSE) includes the original GPUI and Zed Industries
notices. The [clipboard adaptation](src/platform/clipboard_licenses.txt) and
[Microsoft Terminal adaptation](src/platform/microsoft_terminal_license.txt)
carry their respective MIT notices. The upstream Kit assets and example
illustration are outside this source subset.
