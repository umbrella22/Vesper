part of '../vesper_player_view.dart';

class _DesktopTextureView extends StatefulWidget {
  const _DesktopTextureView(
      {super.key,
      required this.texture,
      required this.controller,
      required this.onGeometry});
  final int texture;
  final VesperPlayerController controller;
  final ValueChanged<VesperVideoSurfaceGeometry?> onGeometry;
  @override
  State<_DesktopTextureView> createState() => _DesktopTextureViewState();
}

class _DesktopTextureViewState extends State<_DesktopTextureView> {
  Size? _lastSize;
  Rect? _lastRect;
  @override
  Widget build(BuildContext context) =>
      ValueListenableBuilder<VesperPlayerSnapshot>(
        valueListenable: widget.controller.snapshotListenable,
        child: Texture(textureId: widget.texture),
        builder: (context, snapshot, texture) =>
            LayoutBuilder(builder: (context, constraints) {
          final size = constraints.biggest;
          final video = snapshot.videoPresentation;
          final rect = video == null || size.isEmpty
              ? null
              : Alignment.center.inscribe(
                  applyBoxFit(BoxFit.contain,
                          Size(video.displayWidth, video.displayHeight), size)
                      .destination,
                  Offset.zero & size);
          if (_lastSize != size || _lastRect != rect) {
            _lastSize = size;
            _lastRect = rect;
            widget.onGeometry(rect == null
                ? null
                : VesperVideoSurfaceGeometry(
                    width: size.width,
                    height: size.height,
                    contentRect: VesperVideoRect(
                        left: rect.left,
                        top: rect.top,
                        width: rect.width,
                        height: rect.height)));
          }
          return ColoredBox(
              color: const Color(0xff000000),
              child: Stack(fit: StackFit.expand, children: [
                Positioned.fromRect(
                    rect: rect ?? Offset.zero & size, child: texture!),
              ]));
        }),
      );
}
