# WGPUI desktop playback experiment

This standalone experiment uses stock WGPUI to probe playback and input. The
[desktop player](../../README.md#desktop-rust) runs through `basic-player` and
includes the play queue, download inspector and native HDR output. Both hosts
share the QuickTime-style transport geometry, system-font labels and icons.

From the repository root, with libmpv installed, run

```sh
CARGO_TARGET_DIR=target cargo run --release --locked \
  --manifest-path examples/desktop-wgpui-host/Cargo.toml -- test-video.mp4
```

Move the pointer to reveal the controls. Drag the white timeline to preview a position and release to seek. Click a rate above the control bar to change speed. Right-click the video to open the same rate strip at the pointer. Space toggles playback. The libmpv loader also accepts an explicit library path in `VESPER_LIBMPV_PATH`.

## Windowed playback probe

Use a local, seekable video at least 40 seconds long. On macOS, `--display` selects a zero-based `NSScreen` index. Omit it to use the default display.

```sh
target/release/vesper-wgpui-host test-video.mp4 \
  --probe target/wgpui-probe/sdr-window
```

The probe opens an ordinary window. It delivers pointer events through WGPUI, checks the preview and committed seek against the runtime, selects 1.5× from the context menu and exercises pause and resume. The output directory contains two compositor captures and `report.json`.

Each cadence phase lasts 4.2 seconds. Intervals measure the time between worker observations of WGPUI consuming video textures. The report also counts frames replaced in Vesper's single pending-frame slot. Both are application-side measurements.

For HDR input the worker uploads packed 16-bit samples, applies Vesper's PQ or HLG transfer and gamut mapping, and tone-maps to SDR for the stock WGPUI window. The macOS probe records the actual window color space, Metal pixel format, EDR flag and screen headroom alongside the embedded texture format.
