use std::collections::HashMap;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use player_runtime::{
    DownloadProgressSnapshot, DownloadTaskId, DownloadTaskSnapshot, DownloadTaskStatus,
};
use serde::{Deserialize, Serialize};

use super::{DesktopDownloadController, PreparedDownloadTask};

#[derive(Deserialize, Serialize)]
struct Record {
    version: u8,
    label: String,
    task: DownloadTaskSnapshot,
}

struct Checkpoint {
    status: DownloadTaskStatus,
    progress: DownloadProgressSnapshot,
    at: Instant,
}

/// One writer owns a durable task collection. Media and records live in separate directories.
pub struct PersistentDesktopDownloads {
    controller: DesktopDownloadController,
    records: PathBuf,
    checkpoints: HashMap<DownloadTaskId, Checkpoint>,
    dirty: bool,
    _lock: File,
}

impl PersistentDesktopDownloads {
    pub fn open(directory: &Path, auto_start: bool) -> Result<Self> {
        fs::create_dir_all(directory)?;
        let directory = directory.canonicalize()?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("downloads.lock"))?;
        lock.try_lock()
            .context("another download manager is using this directory")?;
        let records = directory.join("tasks");
        fs::create_dir_all(&records)?;
        let media = directory.join("media");
        fs::create_dir_all(&media)?;
        // The exclusive lock makes every unfinished curl transfer from the previous
        // session disposable. Completed range prefixes remain in the media tree.
        let transfers = records.join(".transfers");
        match fs::remove_dir_all(&transfers) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        fs::create_dir(&transfers)?;
        let mut controller =
            DesktopDownloadController::configured(None, media, auto_start, Some(transfers));
        let mut tasks = Vec::new();
        for entry in fs::read_dir(&records)? {
            let path = entry?.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let record: Record = serde_json::from_reader(BufReader::new(File::open(&path)?))
                .with_context(|| format!("reading download record {}", path.display()))?;
            ensure!(
                record.version == 1,
                "unsupported download record version {}",
                record.version
            );
            let id = record.task.task_id.get();
            ensure!(
                id > 0 && path == records.join(format!("{id}.json")),
                "download record ID mismatch"
            );
            super::desktop_download_target_directory(record.task.asset_id.as_str())?;
            ensure!(
                record.task.profile.target_directory.as_deref()
                    == Some(
                        controller
                            .managed_root
                            .join(record.task.asset_id.as_str())
                            .as_path()
                    ),
                "invalid download destination"
            );
            super::validate_download_paths(&record.task.asset_index)?;
            // Only retain managed output paths in the restored public snapshot.
            if let Some(path) = record.task.asset_index.completed_path.as_ref() {
                ensure!(
                    Some(path) == super::resolve_completed_path(&record.task).as_ref(),
                    "invalid completed download path"
                );
            }
            controller
                .asset_labels
                .insert(record.task.asset_id.as_str().to_owned(), record.label);
            tasks.push(record.task);
        }
        controller.manager.restore_tasks(tasks, Instant::now())?;
        let mut collection = Self {
            controller,
            records,
            checkpoints: HashMap::new(),
            dirty: true,
            _lock: lock,
        };
        collection.checkpoint(true)?;
        Ok(collection)
    }

    pub fn tasks(&self) -> Vec<DownloadTaskSnapshot> {
        self.controller
            .tasks()
            .into_iter()
            .filter(|t| t.status != DownloadTaskStatus::Removed)
            .collect()
    }

    pub fn label(&self, task: &DownloadTaskSnapshot) -> &str {
        self.controller
            .label_for_asset(task.asset_id.as_str())
            .unwrap_or("")
    }

    pub fn create(
        &mut self,
        asset_id: String,
        label: String,
        mut prepared: PreparedDownloadTask,
    ) -> Result<DownloadTaskId> {
        super::desktop_download_target_directory(&asset_id)?;
        ensure!(
            !self
                .tasks()
                .iter()
                .any(|task| task.asset_id.as_str() == asset_id),
            "asset ID is already in this directory"
        );
        prepared.profile.target_directory = Some(self.controller.managed_root.join(&asset_id));
        let id = self
            .controller
            .create_prepared_task(asset_id, label, prepared)?;
        self.dirty = true;
        if let Err(error) = self.checkpoint(true) {
            self.controller.remove_task(id)?;
            return Err(error);
        }
        Ok(id)
    }

    pub fn action(&mut self, name: &str, id: DownloadTaskId) -> Result<bool> {
        let Some(task) = self.controller.manager.task(id) else {
            return Ok(false);
        };
        use DownloadTaskStatus::{Downloading, Failed, Paused, Preparing, Queued, Removed};
        match (name, task.status) {
            ("startDownloadTask", Queued | Failed)
            | ("pauseDownloadTask", Preparing | Downloading)
            | ("resumeDownloadTask", Paused) => self.controller.trigger_primary_action(id)?,
            ("removeDownloadTask", state) if state != Removed => self.controller.remove_task(id)?,
            _ => return Ok(false),
        }
        self.dirty = true;
        self.checkpoint(true)?;
        Ok(true)
    }

    pub fn poll(&mut self) -> Result<bool> {
        let changed = self.controller.poll().changed;
        self.dirty |= changed;
        if self.dirty {
            self.checkpoint(false)?;
        }
        Ok(changed)
    }

    fn checkpoint(&mut self, force: bool) -> Result<()> {
        let now = Instant::now();
        let mut deferred = false;
        for task in self.controller.tasks() {
            let id = task.task_id;
            let path = self.records.join(format!("{}.json", id.get()));
            if task.status == DownloadTaskStatus::Removed {
                if self.checkpoints.contains_key(&id) {
                    fs::remove_file(&path)?;
                    self.checkpoints.remove(&id);
                }
                continue;
            }
            if let Some(old) = self.checkpoints.get(&id)
                && old.status == task.status
            {
                if old.progress == task.progress {
                    continue;
                }
                if !force && now.duration_since(old.at) < Duration::from_secs(1) {
                    deferred = true;
                    continue;
                }
            }
            let saved = Checkpoint {
                status: task.status,
                progress: task.progress.clone(),
                at: now,
            };
            let record = Record {
                version: 1,
                label: self.label(&task).to_owned(),
                task,
            };
            let mut temp = tempfile::NamedTempFile::new_in(&self.records)?;
            serde_json::to_writer(temp.as_file_mut(), &record)?;
            temp.as_file().sync_all()?;
            temp.persist(&path)?;
            self.checkpoints.insert(id, saved);
        }
        self.dirty = deferred;
        Ok(())
    }
}
