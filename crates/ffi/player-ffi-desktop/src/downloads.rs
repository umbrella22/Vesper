use crate::{DesktopOpen, string};
use anyhow::{Context, Result, ensure};
use player_desktop_download::{
    PersistentDesktopDownloads, PreparedDownloadTask, prepare_download_task_with_cancellation,
};
use player_model::MediaSource;
use player_runtime::{DownloadTaskId, DownloadTaskSnapshot};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::{CStr, c_char};
use std::path::Path;
use std::ptr;

pub struct DesktopDownloads {
    manager: PersistentDesktopDownloads,
    last_patches: HashMap<u64, Value>,
}

pub struct DesktopDownloadPlan {
    asset_id: String,
    label: String,
    prepared: PreparedDownloadTask,
}

impl DesktopDownloads {
    fn snapshot(&self) -> Result<Value> {
        let tasks = self
            .manager
            .tasks()
            .iter()
            .map(|t| task_wire(t, self.manager.label(t)))
            .collect::<Result<Vec<_>>>()?;
        Ok(json!({"tasks":tasks}))
    }

    fn events(&mut self) -> Result<Vec<Value>> {
        let tasks = self.manager.tasks();
        let mut old = std::mem::take(&mut self.last_patches);
        let mut events = Vec::new();
        for task in &tasks {
            let id = task.task_id.get();
            let patch = json!({"taskId":id,"state":task.status,"progress":task.progress,"error":task.error_summary,"completedPath":task.asset_index.completed_path});
            match old.remove(&id) {
                None => events.push(
                    json!({"type":"taskCreated","task":task_wire(task,self.manager.label(task))?}),
                ),
                Some(previous) if previous != patch => {
                    events.push(json!({"type":"taskUpdated","patch":patch}))
                }
                _ => {}
            }
            self.last_patches.insert(id, patch);
        }
        events.extend(
            old.keys()
                .map(|id| json!({"type":"taskRemoved","taskId":id})),
        );
        Ok(events)
    }
}

fn task_wire(task: &DownloadTaskSnapshot, label: &str) -> Result<Value> {
    let mut profile = serde_json::to_value(&task.profile)?;
    if let Some(format) = profile["targetOutputFormat"].as_str() {
        profile["targetOutputFormat"] = json!(format.to_ascii_lowercase());
    }
    let uri = task.source.source.uri();
    let proto = match task.source.content_format {
        player_runtime::DownloadContentFormat::HlsSegments => "hls",
        player_runtime::DownloadContentFormat::DashSegments => "dash",
        _ => "progressive",
    };
    Ok(
        json!({"taskId":task.task_id.get(),"assetId":task.asset_id.as_str(),"state":task.status,
        "source":{"source":{"uri":uri,"kind":"remote","protocol":proto,"label":label,"headers":task.source.request_headers},
            "contentFormat":task.source.content_format,"manifestUri":task.source.manifest_uri},
        "profile":profile,"assetIndex":&*task.asset_index,"progress":task.progress,"error":task.error_summary}),
    )
}

fn result_string(value: Result<Value>) -> *mut c_char {
    string(
        value
            .unwrap_or_else(|e| json!({"error":format!("{e:#}")}))
            .to_string(),
    )
}

/// # Safety
/// Supply a live NUL-terminated directory and an error output. Free the returned session once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_downloads_open(
    directory: *const c_char,
    auto_start: bool,
    error: &mut *mut c_char,
) -> *mut DesktopDownloads {
    *error = ptr::null_mut();
    let open = || -> Result<_> {
        // SAFETY: the caller retains the directory string for this call.
        let dir = unsafe { CStr::from_ptr(directory) }.to_str()?;
        Ok(DesktopDownloads {
            manager: PersistentDesktopDownloads::open(Path::new(dir), auto_start)?,
            last_patches: HashMap::new(),
        })
    };
    match open() {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(e) => {
            *error = string(format!("{e:#}"));
            ptr::null_mut()
        }
    }
}

/// # Safety
/// The caller retains the strings and cancellation token until planning returns.
/// Free a returned plan once, or transfer it to vesper_downloads_create.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_downloads_plan(
    args: *const c_char,
    token: &DesktopOpen,
    error: &mut *mut c_char,
) -> *mut DesktopDownloadPlan {
    *error = ptr::null_mut();
    let plan = || -> Result<_> {
        // SAFETY: the borrowed JSON string is valid for the call.
        let obj: Value = serde_json::from_slice(unsafe { CStr::from_ptr(args) }.to_bytes())?;
        let source = &obj["source"]["source"];
        let uri = source["uri"].as_str().context("missing download URL")?;
        ensure!(
            uri.starts_with("http://") || uri.starts_with("https://"),
            "expected a clear HTTP(S) video"
        );
        ensure!(
            source["headers"].as_object().is_none_or(|m| m.is_empty())
                && source["drmConfiguration"].is_null()
                && source["externalSubtitles"]
                    .as_array()
                    .is_none_or(|a| a.is_empty()),
            "download source options are unsupported"
        );
        let profile = &obj["profile"];
        ensure!(
            [
                "targetDirectory",
                "targetOutputFormat",
                "variantId",
                "preferredAudioLanguage",
                "preferredSubtitleLanguage"
            ]
            .iter()
            .all(|k| profile[k].is_null())
                && profile["selectedTrackIds"]
                    .as_array()
                    .is_none_or(|v| v.is_empty())
                && profile["allowMeteredNetwork"] != true,
            "custom download profiles are unsupported"
        );
        let index = &obj["assetIndex"];
        ensure!(
            ["resources", "segments", "streams"]
                .iter()
                .all(|k| index[k].as_array().is_none_or(|v| v.is_empty()))
                && [
                    "completedPath",
                    "version",
                    "etag",
                    "checksum",
                    "totalSizeBytes"
                ]
                .iter()
                .all(|k| index[k].is_null()),
            "use automatic desktop download planning"
        );
        ensure!(
            obj["source"]["manifestUri"]
                .as_str()
                .is_none_or(|v| v == uri),
            "separate manifest URLs are unsupported"
        );
        let asset = obj["assetId"].as_str().context("missing asset ID")?;
        let label = source["label"].as_str().unwrap_or(uri);
        let prepared = prepare_download_task_with_cancellation(
            asset,
            &MediaSource::new(uri),
            label,
            &token.0,
        )?;
        let requested = &obj["source"]["contentFormat"];
        ensure!(
            requested.is_null()
                || requested == "unknown"
                || *requested == serde_json::to_value(prepared.source.content_format)?,
            "source format differs from the planned media"
        );
        Ok(DesktopDownloadPlan {
            asset_id: asset.to_owned(),
            label: label.to_owned(),
            prepared,
        })
    };
    match plan() {
        Ok(p) => Box::into_raw(Box::new(p)),
        Err(e) => {
            *error = string(format!("{e:#}"));
            ptr::null_mut()
        }
    }
}

/// # Safety
/// The session is exclusively borrowed. Ownership of the live plan transfers on every outcome.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_downloads_create(
    session: &mut DesktopDownloads,
    plan: *mut DesktopDownloadPlan,
) -> *mut c_char {
    // SAFETY: the caller transfers ownership of the plan once.
    let plan = unsafe { Box::from_raw(plan) };
    result_string((|| {
        let id = session
            .manager
            .create(plan.asset_id, plan.label, plan.prepared)?;
        Ok(json!({"value":id.get(),"events":session.events()?}))
    })())
}

/// # Safety
/// Release a plan not submitted to create exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_downloads_discard_plan(plan: *mut DesktopDownloadPlan) {
    if !plan.is_null() {
        // SAFETY: the caller transfers its unused plan.
        drop(unsafe { Box::from_raw(plan) });
    }
}

/// # Safety
/// Caller serializes requests and retains the method string. Free each non-null returned string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_downloads_request(
    session: &mut DesktopDownloads,
    name: *const c_char,
    task_id: u64,
) -> *mut c_char {
    let run = || -> Result<Option<Value>> {
        // SAFETY: the caller supplies a borrowed, NUL-terminated method name.
        let name = unsafe { CStr::from_ptr(name) }.to_str()?;
        let changed = session.manager.poll()?;
        if name == "poll" && !changed {
            return Ok(None);
        }
        let value = match name {
            "poll" => Value::Null,
            "refreshDownloadManager" => session.snapshot()?,
            _ => json!(
                session
                    .manager
                    .action(name, DownloadTaskId::from_raw(task_id))?
            ),
        };
        Ok(Some(json!({"value":value,"events":session.events()?})))
    };
    let mut run = run;
    match run() {
        Ok(None) => ptr::null_mut(),
        Ok(Some(v)) => string(v.to_string()),
        Err(e) => result_string(Err(e)),
    }
}

/// # Safety
/// Dispose a live session once, after all requests have finished.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_downloads_close(session: *mut DesktopDownloads) {
    if !session.is_null() {
        // SAFETY: the caller transfers exclusive ownership of the session.
        drop(unsafe { Box::from_raw(session) });
    }
}
