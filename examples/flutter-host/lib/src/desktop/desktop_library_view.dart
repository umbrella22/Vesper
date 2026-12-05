import 'package:material_ui/material_ui.dart';

import '../player/example_player_helpers.dart';
import '../shell/example_host_navigation.dart';
import '../shell/example_host_strings.dart';
import '../shell/example_library_catalog.dart';
import 'desktop_theme.dart';
import 'desktop_widgets.dart';

class DesktopRecentItemViewData {
  const DesktopRecentItemViewData({
    required this.uri,
    required this.label,
    required this.positionMs,
  });

  final String uri;
  final String label;
  final int positionMs;
}

class DesktopLibraryView extends StatelessWidget {
  const DesktopLibraryView({
    super.key,
    required this.collections,
    required this.openCollection,
    required this.recentItems,
    required this.onOpenCollection,
    required this.onPlayItem,
    required this.onPlayRecent,
  });

  final List<ExampleLibraryCollection> collections;
  final ExampleLibraryCollectionId? openCollection;
  final List<DesktopRecentItemViewData> recentItems;
  final ValueChanged<ExampleLibraryCollectionId> onOpenCollection;
  final ValueChanged<ExampleLibraryItem> onPlayItem;
  final ValueChanged<DesktopRecentItemViewData> onPlayRecent;

  @override
  Widget build(BuildContext context) {
    final s = ExampleHostStrings.of(context);
    if (openCollection != null) {
      final collection = exampleLibraryCollectionById(openCollection!);
      return _CollectionDetailView(
        collection: collection,
        strings: s,
        onPlayItem: onPlayItem,
      );
    }

    return LayoutBuilder(
      builder: (context, constraints) {
        final width = constraints.maxWidth;
        final columns = width >= 980
            ? 3
            : width >= 620
            ? 2
            : 1;
        return ListView(
          key: const ValueKey<String>('desktop-library-home'),
          padding: const EdgeInsets.fromLTRB(28, 22, 28, 32),
          children: <Widget>[
            if (recentItems.isNotEmpty) ...<Widget>[
              Text(
                s[ExampleHostText.desktopRecent],
                style: const TextStyle(
                  fontSize: 15,
                  fontWeight: FontWeight.w600,
                  color: DesktopCinemaColors.textPrimary,
                ),
              ),
              const SizedBox(height: 12),
              Wrap(
                spacing: 12,
                runSpacing: 12,
                children: <Widget>[
                  for (final item in recentItems.take(6))
                    SizedBox(
                      width: columns == 1
                          ? width - 56
                          : ((width - 56 - (columns - 1) * 12) / columns),
                      child: _RecentMediaCard(
                        item: item,
                        onTap: () => onPlayRecent(item),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 28),
            ],
            Text(
              s[ExampleHostText.libraryCollections],
              style: const TextStyle(
                fontSize: 15,
                fontWeight: FontWeight.w600,
                color: DesktopCinemaColors.textPrimary,
              ),
            ),
            const SizedBox(height: 4),
            Text(
              s[ExampleHostText.librarySubtitle],
              style: const TextStyle(
                fontSize: 12,
                color: DesktopCinemaColors.textSecondary,
              ),
            ),
            const SizedBox(height: 14),
            Wrap(
              spacing: 14,
              runSpacing: 14,
              children: <Widget>[
                for (final collection in collections)
                  SizedBox(
                    width: columns == 1
                        ? width - 56
                        : ((width - 56 - (columns - 1) * 14) / columns),
                    child: _DesktopCollectionCard(
                      collection: collection,
                      strings: s,
                      onTap: () => onOpenCollection(collection.id),
                    ),
                  ),
              ],
            ),
          ],
        );
      },
    );
  }
}

class _RecentMediaCard extends StatefulWidget {
  const _RecentMediaCard({required this.item, required this.onTap});

  final DesktopRecentItemViewData item;
  final VoidCallback onTap;

  @override
  State<_RecentMediaCard> createState() => _RecentMediaCardState();
}

class _RecentMediaCardState extends State<_RecentMediaCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: DesktopPressScale(
        child: GestureDetector(
          onTap: widget.onTap,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 140),
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: _hovered
                  ? DesktopCinemaColors.surfaceHover
                  : DesktopCinemaColors.surfaceElevated,
              borderRadius: BorderRadius.circular(12),
              border: Border.all(
                color: _hovered
                    ? DesktopCinemaColors.amber.withValues(alpha: 0.45)
                    : DesktopCinemaColors.borderHairline,
              ),
            ),
            child: Row(
              children: <Widget>[
                Container(
                  width: 36,
                  height: 36,
                  decoration: BoxDecoration(
                    color: DesktopCinemaColors.surfaceActive,
                    borderRadius: BorderRadius.circular(9),
                  ),
                  child: const Icon(
                    Icons.play_arrow_rounded,
                    size: 19,
                    color: DesktopCinemaColors.amber,
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        widget.item.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: const TextStyle(
                          fontSize: 13,
                          fontWeight: FontWeight.w500,
                          color: DesktopCinemaColors.textPrimary,
                        ),
                      ),
                      if (widget.item.positionMs > 0) ...<Widget>[
                        const SizedBox(height: 2),
                        Text(
                          formatMillis(widget.item.positionMs),
                          style: const TextStyle(
                            fontSize: 11,
                            color: DesktopCinemaColors.amber,
                            fontFeatures: <FontFeature>[
                              FontFeature.tabularFigures(),
                            ],
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _DesktopCollectionCard extends StatefulWidget {
  const _DesktopCollectionCard({
    required this.collection,
    required this.strings,
    required this.onTap,
  });

  final ExampleLibraryCollection collection;
  final ExampleHostStrings strings;
  final VoidCallback onTap;

  @override
  State<_DesktopCollectionCard> createState() => _DesktopCollectionCardState();
}

class _DesktopCollectionCardState extends State<_DesktopCollectionCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final s = widget.strings;
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: DesktopPressScale(
        child: GestureDetector(
          key: ValueKey<String>(
            'desktop-library-collection-${widget.collection.id.name}',
          ),
          onTap: widget.onTap,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 140),
            padding: const EdgeInsets.all(18),
            decoration: BoxDecoration(
              color: _hovered
                  ? DesktopCinemaColors.surfaceHover
                  : DesktopCinemaColors.surfaceElevated,
              borderRadius: BorderRadius.circular(14),
              border: Border.all(
                color: _hovered
                    ? DesktopCinemaColors.amber.withValues(alpha: 0.50)
                    : DesktopCinemaColors.borderHairline,
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    Container(
                      width: 42,
                      height: 42,
                      decoration: BoxDecoration(
                        color: DesktopCinemaColors.surfaceActive,
                        borderRadius: BorderRadius.circular(10),
                        border: Border.all(
                          color: DesktopCinemaColors.amber.withValues(
                            alpha: 0.28,
                          ),
                        ),
                      ),
                      child: Icon(
                        _collectionIcon(widget.collection.id),
                        size: 20,
                        color: DesktopCinemaColors.amber,
                      ),
                    ),
                    const Spacer(),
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
                        s.itemCount(widget.collection.itemCount),
                        style: const TextStyle(
                          fontSize: 11,
                          color: DesktopCinemaColors.textSecondary,
                          fontFeatures: <FontFeature>[
                            FontFeature.tabularFigures(),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 14),
                Text(
                  s[widget.collection.titleKey],
                  style: const TextStyle(
                    fontSize: 15,
                    fontWeight: FontWeight.w600,
                    color: DesktopCinemaColors.textPrimary,
                  ),
                ),
                const SizedBox(height: 4),
                Text(
                  s[widget.collection.summaryKey],
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 12,
                    height: 1.45,
                    color: DesktopCinemaColors.textSecondary,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _CollectionDetailView extends StatelessWidget {
  const _CollectionDetailView({
    required this.collection,
    required this.strings,
    required this.onPlayItem,
  });

  final ExampleLibraryCollection collection;
  final ExampleHostStrings strings;
  final ValueChanged<ExampleLibraryItem> onPlayItem;

  @override
  Widget build(BuildContext context) {
    return ListView(
      key: ValueKey<String>('desktop-library-detail-${collection.id.name}'),
      padding: const EdgeInsets.fromLTRB(28, 22, 28, 32),
      children: <Widget>[
        Row(
          children: <Widget>[
            Expanded(
              child: Text(
                strings[collection.summaryKey],
                style: const TextStyle(
                  fontSize: 13,
                  color: DesktopCinemaColors.textSecondary,
                ),
              ),
            ),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
              decoration: BoxDecoration(
                color: DesktopCinemaColors.surfaceSubtle,
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: DesktopCinemaColors.borderHairline),
              ),
              child: Text(
                strings.itemCount(collection.itemCount),
                style: const TextStyle(
                  fontSize: 11,
                  color: DesktopCinemaColors.textSecondary,
                  fontFeatures: <FontFeature>[FontFeature.tabularFigures()],
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 16),
        for (final item in collection.items)
          Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: _CollectionStreamRow(
              item: item,
              strings: strings,
              onTap: () => onPlayItem(item),
            ),
          ),
      ],
    );
  }
}

class _CollectionStreamRow extends StatefulWidget {
  const _CollectionStreamRow({
    required this.item,
    required this.strings,
    required this.onTap,
  });

  final ExampleLibraryItem item;
  final ExampleHostStrings strings;
  final VoidCallback onTap;

  @override
  State<_CollectionStreamRow> createState() => _CollectionStreamRowState();
}

class _CollectionStreamRowState extends State<_CollectionStreamRow> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: DesktopPressScale(
        child: GestureDetector(
          key: ValueKey<String>(
            'desktop-library-item-${widget.item.playlistItemId}',
          ),
          onTap: widget.onTap,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 130),
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
            decoration: BoxDecoration(
              color: _hovered
                  ? DesktopCinemaColors.surfaceHover
                  : DesktopCinemaColors.surfaceElevated,
              borderRadius: BorderRadius.circular(12),
              border: Border.all(
                color: _hovered
                    ? DesktopCinemaColors.amber.withValues(alpha: 0.45)
                    : DesktopCinemaColors.borderHairline,
              ),
            ),
            child: Row(
              children: <Widget>[
                Container(
                  width: 38,
                  height: 38,
                  decoration: BoxDecoration(
                    color: _hovered
                        ? DesktopCinemaColors.amber
                        : DesktopCinemaColors.surfaceActive,
                    borderRadius: BorderRadius.circular(9),
                  ),
                  child: Icon(
                    Icons.play_arrow_rounded,
                    size: 20,
                    color: _hovered
                        ? DesktopCinemaColors.amberInk
                        : DesktopCinemaColors.amber,
                  ),
                ),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        widget.strings[widget.item.titleKey],
                        style: const TextStyle(
                          fontSize: 14,
                          fontWeight: FontWeight.w600,
                          color: DesktopCinemaColors.textPrimary,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        widget.strings[widget.item.subtitleKey],
                        style: const TextStyle(
                          fontSize: 12,
                          color: DesktopCinemaColors.textSecondary,
                        ),
                      ),
                    ],
                  ),
                ),
                Text(
                  widget.strings[ExampleHostText.playNow],
                  style: TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.w600,
                    color: _hovered
                        ? DesktopCinemaColors.amber
                        : DesktopCinemaColors.textSecondary,
                  ),
                ),
                const SizedBox(width: 4),
                Icon(
                  Icons.chevron_right_rounded,
                  size: 18,
                  color: _hovered
                      ? DesktopCinemaColors.amber
                      : DesktopCinemaColors.textMuted,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

IconData _collectionIcon(ExampleLibraryCollectionId id) {
  return switch (id) {
    ExampleLibraryCollectionId.vod => Icons.movie_outlined,
    ExampleLibraryCollectionId.live => Icons.sensors_rounded,
    ExampleLibraryCollectionId.adaptive => Icons.equalizer_rounded,
    ExampleLibraryCollectionId.dolby => Icons.hdr_on_rounded,
  };
}
