use std::fs;

use player_desktop_download::PersistentDesktopDownloads;

#[test]
fn reopening_reclaims_interrupted_transfers_and_preserves_media() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let collection = PersistentDesktopDownloads::open(root.path(), false)?;
    let transfer = root.path().join("tasks/.transfers/interrupted.part");
    let media = root.path().join("media/episode.mp4");
    fs::write(&transfer, b"uncommitted response")?;
    fs::write(&media, b"completed prefix")?;

    assert!(PersistentDesktopDownloads::open(root.path(), false).is_err());
    assert!(transfer.exists());
    drop(collection);

    let _restored = PersistentDesktopDownloads::open(root.path(), false)?;
    assert!(!transfer.exists());
    assert_eq!(fs::read(media)?, b"completed prefix");
    Ok(())
}
