import 'package:material_ui/material_ui.dart';
import 'package:vesper_player/vesper_player.dart';

import '../desktop/desktop_theme.dart';
import '../desktop/desktop_widgets.dart';
import '../player/example_player_helpers.dart';
import '../shell/desktop_url_dialog.dart';
import '../shell/example_host_strings.dart';
import 'example_download_planner.dart';
import 'example_download_sections.dart';

class DesktopDownloads extends StatefulWidget {
  const DesktopDownloads({
    super.key,
    required this.manager,
    required this.onPlay,
    required this.onReveal,
    required this.onRemoved,
    required this.onError,
    required this.onRetry,
  });

  final Future<VesperDownloadManager> manager;
  final Future<void> Function(String path, String label) onPlay;
  final Future<void> Function(String path) onReveal;
  final ValueChanged<String> onRemoved;
  final ValueChanged<Object> onError;
  final VoidCallback onRetry;

  @override
  State<DesktopDownloads> createState() => _DesktopDownloadsState();
}

class _DesktopDownloadsState extends State<DesktopDownloads> {
  bool _planning = false;
  final Set<int> _hidden = <int>{};

  Future<void> _add(VesperDownloadManager manager) async {
    final url = await desktopUrlDialog(context, ExampleHostText.downloadsNew);
    if (!mounted || url == null) return;
    setState(() => _planning = true);
    try {
      final source = VesperPlayerSource.remote(
        uri: url,
        label: exampleDraftDownloadLabelFromUri(url),
        protocol: inferProtocol(url),
      );
      await manager.createTask(
        assetId: 'media-${DateTime.now().microsecondsSinceEpoch}',
        source: VesperDownloadSource.fromSource(source: source),
      );
    } catch (e) {
      if (mounted) widget.onError(e);
    } finally {
      if (mounted) setState(() => _planning = false);
    }
  }

  void _remove(VesperDownloadManager manager, VesperDownloadTaskSnapshot task) {
    final s = ExampleHostStrings.of(context);
    final messenger = ScaffoldMessenger.of(context);
    final error = widget.onError;
    final removed = widget.onRemoved;
    var undo = false;
    setState(() => _hidden.add(task.taskId));
    messenger.hideCurrentSnackBar();
    final bar = messenger.showSnackBar(
      downloadRemovalSnackBar(task.taskId, s, () {
        undo = true;
        if (mounted) setState(() => _hidden.remove(task.taskId));
      }),
    );
    bar.closed.then((_) async {
      try {
        if (!undo && await manager.removeTask(task.taskId)) {
          final path = task.assetIndex.completedPath;
          if (path != null) removed(path);
        }
      } catch (e) {
        error(e);
      } finally {
        if (mounted) setState(() => _hidden.remove(task.taskId));
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final s = ExampleHostStrings.of(context);
    return FutureBuilder<VesperDownloadManager>(
      future: widget.manager,
      builder: (_, state) {
        if (state.hasError) {
          return Center(
            child: Container(
              constraints: const BoxConstraints(maxWidth: 420),
              padding: const EdgeInsets.all(24),
              decoration: BoxDecoration(
                color: DesktopCinemaColors.surfaceElevated,
                borderRadius: BorderRadius.circular(16),
                border: Border.all(color: DesktopCinemaColors.borderHairline),
              ),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  const Icon(
                    Icons.error_outline_rounded,
                    size: 32,
                    color: DesktopCinemaColors.danger,
                  ),
                  const SizedBox(height: 12),
                  SelectableText(
                    state.error.toString(),
                    style: const TextStyle(
                      fontSize: 13,
                      color: DesktopCinemaColors.textSecondary,
                    ),
                  ),
                  const SizedBox(height: 16),
                  FilledButton(
                    onPressed: widget.onRetry,
                    child: Text(s[ExampleHostText.retry]),
                  ),
                ],
              ),
            ),
          );
        }

        final manager = state.data;
        if (manager == null) {
          return const Center(
            child: CircularProgressIndicator(
              strokeWidth: 2.5,
              color: DesktopCinemaColors.amber,
            ),
          );
        }

        return ValueListenableBuilder<VesperDownloadSnapshot>(
          valueListenable: manager.snapshotListenable,
          builder: (_, snapshot, _) {
            final tasks = snapshot.tasks.reversed
                .where(
                  (t) =>
                      t.state != VesperDownloadState.removed &&
                      !_hidden.contains(t.taskId),
                )
                .toList();

            return Padding(
              padding: const EdgeInsets.fromLTRB(28, 22, 28, 0),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  Row(
                    children: <Widget>[
                      Text(
                        s[ExampleHostText.downloadsTasks],
                        style: const TextStyle(
                          fontSize: 18,
                          fontWeight: FontWeight.w600,
                          color: DesktopCinemaColors.textPrimary,
                        ),
                      ),
                      const SizedBox(width: 10),
                      Container(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 8,
                          vertical: 3,
                        ),
                        decoration: BoxDecoration(
                          color: DesktopCinemaColors.surfaceSubtle,
                          borderRadius: BorderRadius.circular(6),
                          border: Border.all(
                            color: DesktopCinemaColors.borderHairline,
                          ),
                        ),
                        child: Text(
                          '${tasks.length}',
                          style: const TextStyle(
                            fontSize: 11,
                            fontWeight: FontWeight.w600,
                            color: DesktopCinemaColors.textSecondary,
                            fontFeatures: <FontFeature>[
                              FontFeature.tabularFigures(),
                            ],
                          ),
                        ),
                      ),
                      const Spacer(),
                      DesktopPressScale(
                        enabled: !_planning,
                        child: FilledButton.icon(
                          onPressed: _planning ? null : () => _add(manager),
                          icon: const Icon(Icons.add_rounded, size: 18),
                          label: Text(
                            s[_planning
                                ? ExampleHostText.downloadPlanning
                                : ExampleHostText.downloadsNew],
                          ),
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 18),
                  if (tasks.isEmpty)
                    Expanded(
                      child: Center(
                        child: DesktopDashedBorderBox(
                          radius: 18,
                          padding: const EdgeInsets.symmetric(
                            horizontal: 36,
                            vertical: 32,
                          ),
                          child: ConstrainedBox(
                            constraints: const BoxConstraints(maxWidth: 360),
                            child: Column(
                              mainAxisSize: MainAxisSize.min,
                              children: <Widget>[
                                Container(
                                  width: 48,
                                  height: 48,
                                  decoration: BoxDecoration(
                                    color: DesktopCinemaColors.surfaceActive,
                                    borderRadius: BorderRadius.circular(14),
                                    border: Border.all(
                                      color: DesktopCinemaColors.amber
                                          .withValues(alpha: 0.30),
                                    ),
                                  ),
                                  child: const Icon(
                                    Icons.download_for_offline_outlined,
                                    size: 24,
                                    color: DesktopCinemaColors.amber,
                                  ),
                                ),
                                const SizedBox(height: 16),
                                Text(
                                  s[ExampleHostText.downloadsEmptyTitle],
                                  style: const TextStyle(
                                    fontSize: 16,
                                    fontWeight: FontWeight.w600,
                                    color: DesktopCinemaColors.textPrimary,
                                  ),
                                ),
                                const SizedBox(height: 6),
                                Text(
                                  s[ExampleHostText.desktopDownloadHint],
                                  textAlign: TextAlign.center,
                                  style: const TextStyle(
                                    fontSize: 13,
                                    color: DesktopCinemaColors.textSecondary,
                                  ),
                                ),
                                const SizedBox(height: 18),
                                OutlinedButton.icon(
                                  onPressed: _planning
                                      ? null
                                      : () => _add(manager),
                                  icon: const Icon(Icons.add_rounded, size: 17),
                                  label: Text(s[ExampleHostText.downloadsNew]),
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    )
                  else
                    Expanded(
                      child: ListView.separated(
                        padding: const EdgeInsets.only(bottom: 28),
                        itemCount: tasks.length,
                        separatorBuilder: (_, _) => const SizedBox(height: 10),
                        itemBuilder: (_, i) => _DesktopDownloadCard(
                          task: tasks[i],
                          strings: s,
                          onPlay: (path, label) => widget
                              .onPlay(path, label)
                              .catchError(widget.onError),
                          onReveal: (path) => widget
                              .onReveal(path)
                              .catchError(widget.onError),
                          onPrimaryAction: () async {
                            try {
                              if (!await runDownloadPrimaryAction(
                                    manager,
                                    tasks[i],
                                  ) &&
                                  mounted) {
                                widget.onError(
                                  s[ExampleHostText.downloadActionFailed],
                                );
                              }
                            } catch (e) {
                              if (mounted) widget.onError(e);
                            }
                          },
                          onRemove: () => _remove(manager, tasks[i]),
                        ),
                      ),
                    ),
                ],
              ),
            );
          },
        );
      },
    );
  }
}

class _DesktopDownloadCard extends StatelessWidget {
  const _DesktopDownloadCard({
    required this.task,
    required this.strings,
    required this.onPlay,
    required this.onReveal,
    required this.onPrimaryAction,
    required this.onRemove,
  });

  final VesperDownloadTaskSnapshot task;
  final ExampleHostStrings strings;
  final void Function(String path, String label) onPlay;
  final void Function(String path) onReveal;
  final VoidCallback onPrimaryAction;
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    final path = task.assetIndex.completedPath;
    final completed =
        task.state == VesperDownloadState.completed && path != null;
    final failed = task.error != null || task.state == VesperDownloadState.failed;
    final label = task.source.source.label;
    final action = downloadPrimaryActionLabel(task.state, strings);
    final progress = task.progress.completionRatio?.clamp(0.0, 1.0);
    final accent = failed
        ? DesktopCinemaColors.danger
        : completed
        ? DesktopCinemaColors.success
        : DesktopCinemaColors.amber;

    return Container(
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: DesktopCinemaColors.surfaceElevated,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: DesktopCinemaColors.borderHairline),
      ),
      child: Row(
        children: <Widget>[
          Container(
            width: 38,
            height: 38,
            decoration: BoxDecoration(
              color: accent.withValues(alpha: 0.14),
              borderRadius: BorderRadius.circular(10),
            ),
            child: Icon(
              completed
                  ? Icons.check_circle_outline_rounded
                  : failed
                  ? Icons.error_outline_rounded
                  : Icons.downloading_rounded,
              size: 19,
              color: accent,
            ),
          ),
          const SizedBox(width: 14),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: DesktopCinemaColors.textPrimary,
                  ),
                ),
                const SizedBox(height: 4),
                Text(
                  <String>[
                    downloadStateLabel(task.state, strings),
                    formatDownloadBytes(task.progress.receivedBytes),
                    if (!completed && progress != null)
                      '${(progress * 100).floor()}%',
                  ].join(' · '),
                  style: TextStyle(
                    fontSize: 12,
                    color: failed ? accent : DesktopCinemaColors.textSecondary,
                    fontFeatures: const <FontFeature>[
                      FontFeature.tabularFigures(),
                    ],
                  ),
                ),
                if (task.error != null) ...<Widget>[
                  const SizedBox(height: 4),
                  Text(
                    task.error!.message,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      fontSize: 12,
                      color: DesktopCinemaColors.danger,
                    ),
                  ),
                ],
                if (task.state == VesperDownloadState.downloading) ...<Widget>[
                  const SizedBox(height: 8),
                  ClipRRect(
                    borderRadius: BorderRadius.circular(999),
                    child: LinearProgressIndicator(
                      value: progress,
                      minHeight: 3,
                      color: DesktopCinemaColors.amber,
                      backgroundColor: DesktopCinemaColors.textPrimary
                          .withValues(alpha: 0.12),
                    ),
                  ),
                ],
              ],
            ),
          ),
          const SizedBox(width: 12),
          if (completed) ...<Widget>[
            DesktopPressScale(
              child: FilledButton.icon(
                onPressed: () => onPlay(path, label),
                icon: const Icon(Icons.play_arrow_rounded, size: 17),
                label: Text(strings[ExampleHostText.playNow]),
              ),
            ),
            const SizedBox(width: 6),
            DesktopGlassIconButton(
              icon: Icons.folder_open_outlined,
              tooltip: strings[ExampleHostText.desktopReveal],
              onPressed: () => onReveal(path),
            ),
          ],
          if (action != null)
            DesktopGlassIconButton(
              tooltip: action,
              icon:
                  task.state == VesperDownloadState.downloading ||
                      task.state == VesperDownloadState.preparing
                  ? Icons.pause_rounded
                  : Icons.play_arrow_rounded,
              onPressed: onPrimaryAction,
            ),
          DesktopGlassIconButton(
            tooltip: strings[ExampleHostText.downloadRemove],
            icon: Icons.delete_outline_rounded,
            onPressed: onRemove,
          ),
        ],
      ),
    );
  }
}
