//! Board folders: a folder of boards the user picks once, like an Obsidian
//! vault. Usually it sits in the app's own iCloud Drive folder
//! ("iCloud Drive › Project MD"), so boards sync between iPhone and Mac.
//!
//! Layout:  <root>/<folder name>/<board>.md
//! where <root> is the iCloud folder or the device's own folder.

use crate::to_path;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct BoardEntry {
    name: String,
    path: String,
    /// Last change, in milliseconds since 1970 (0 if unknown).
    modified: u64,
    /// Still in iCloud, being downloaded.
    cloud: bool,
}

#[derive(Serialize)]
pub struct FolderEntry {
    name: String,
    path: String,
    /// "icloud", "local" (this device) or "other" (picked by the user).
    kind: &'static str,
    boards: usize,
}

#[derive(Serialize)]
pub struct Roots {
    icloud: Option<String>,
    local: String,
}

/// Board file names: `Name.md`, `Name.markdown`.
fn board_name(file: &str) -> Option<&str> {
    file.strip_suffix(".md").or_else(|| file.strip_suffix(".markdown"))
}

/// The app's iCloud Drive folder, or None when iCloud Drive is not available.
pub fn icloud_root() -> Option<PathBuf> {
    // iPhone and the App Store Mac app have the iCloud permission: ask iCloud.
    #[cfg(any(target_os = "ios", all(target_os = "macos", feature = "app-store")))]
    {
        use objc2_foundation::NSFileManager;
        let url = NSFileManager::defaultManager().URLForUbiquityContainerIdentifier(None)?;
        let p = PathBuf::from(url.path()?.to_string()).join("Documents");
        std::fs::create_dir_all(&p).ok()?;
        Some(p)
    }
    // The GitHub Mac app is not sandboxed and reads the same folder directly,
    // once iCloud has created it (the iPhone or App Store app sets it up).
    #[cfg(all(target_os = "macos", not(feature = "app-store")))]
    {
        let home = std::env::var_os("HOME")?;
        let p = PathBuf::from(home).join("Library/Mobile Documents/iCloud~com~projectmd~board/Documents");
        p.is_dir().then_some(p)
    }
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    {
        None
    }
}

/// Folders kept only on this device: "On My iPhone › Project MD" on iOS,
/// Documents › Project MD on a Mac.
fn local_root(app: &AppHandle) -> Result<PathBuf, String> {
    let docs = app.path().document_dir().map_err(|e| e.to_string())?;
    #[cfg(mobile)]
    let root = docs;
    #[cfg(desktop)]
    let root = docs.join("Project MD");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    Ok(root)
}

/// A file or folder name the user typed, made safe for the file system.
pub fn clean_name(name: &str, fallback: &str) -> String {
    let clean: String = name
        .trim()
        .trim_end_matches(".md")
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c })
        .collect();
    let clean = clean.trim().trim_start_matches('.').to_string();
    if clean.is_empty() { fallback.to_string() } else { clean }
}

/// iCloud keeps files it has not downloaded yet as `.Name.md.icloud`.
/// Asks iCloud to download one; harmless for anything else.
#[allow(unused_variables)]
pub fn start_download(path: &Path) {
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let _ = NSFileManager::defaultManager().startDownloadingUbiquitousItemAtURL_error(&url);
    }
}

/// The `.Name.md.icloud` stand-in for a board iCloud has not downloaded yet.
pub fn placeholder(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_string_lossy();
    Some(path.with_file_name(format!(".{name}.icloud")))
}

/// The boards in a folder, including the ones still in iCloud.
fn boards_in(dir: &Path) -> Vec<BoardEntry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let file = e.file_name().to_string_lossy().into_owned();
        let meta = e.metadata().ok();
        if meta.as_ref().is_some_and(|m| m.is_dir()) {
            continue;
        }
        let modified = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if let Some(stub) = file.strip_prefix('.').and_then(|f| f.strip_suffix(".icloud")) {
            if let Some(name) = board_name(stub) {
                let path = dir.join(stub);
                start_download(&path);
                out.push(BoardEntry { name: name.into(), path: path.to_string_lossy().into(), modified, cloud: true });
            }
            continue;
        }
        if file.starts_with('.') {
            continue;
        }
        if let Some(name) = board_name(&file) {
            out.push(BoardEntry { name: name.into(), path: e.path().to_string_lossy().into(), modified, cloud: false });
        }
    }
    out.sort_by_key(|b| b.name.to_lowercase());
    out
}

/// The subfolders of a root, each one a board folder.
fn folders_in(root: &Path, kind: &'static str, out: &mut Vec<FolderEntry>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !e.path().is_dir() {
            continue;
        }
        out.push(FolderEntry {
            boards: boards_in(&e.path()).len(),
            name,
            path: e.path().to_string_lossy().into(),
            kind,
        });
    }
}

#[tauri::command]
pub async fn folder_roots(app: AppHandle) -> Result<Roots, String> {
    Ok(Roots {
        icloud: icloud_root().map(|p| p.to_string_lossy().into()),
        local: local_root(&app)?.to_string_lossy().into(),
    })
}

/// All board folders: the ones in iCloud, the ones on this device and the
/// `extra` folders the user opened elsewhere.
#[tauri::command]
pub async fn list_folders(app: AppHandle, extra: Vec<String>) -> Result<Vec<FolderEntry>, String> {
    let mut out = Vec::new();
    if let Some(root) = icloud_root() {
        folders_in(&root, "icloud", &mut out);
    }
    let local = local_root(&app)?;
    folders_in(&local, "local", &mut out);
    // iPhone: boards made before folders existed sit directly in
    // "On My iPhone › Project MD". Show that as a folder too.
    #[cfg(mobile)]
    {
        let n = boards_in(&local).len();
        if n > 0 {
            out.push(FolderEntry { name: "On My iPhone".into(), path: local.to_string_lossy().into(), kind: "local", boards: n });
        }
    }
    for p in extra {
        if out.iter().any(|f| f.path == p) {
            continue;
        }
        let dir = to_path(&p);
        if !dir.is_dir() {
            continue;
        }
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.clone());
        out.push(FolderEntry { boards: boards_in(&dir).len(), name, path: p, kind: "other" });
    }
    Ok(out)
}

/// Makes a board folder (or reuses one with that name, e.g. made on the
/// other device) and returns its path.
#[tauri::command]
pub async fn create_folder(app: AppHandle, name: String, icloud: bool) -> Result<String, String> {
    let root = if icloud {
        icloud_root().ok_or("iCloud Drive is not available")?
    } else {
        local_root(&app)?
    };
    let dir = root.join(clean_name(&name, "Boards"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.to_string_lossy().into())
}

#[tauri::command]
pub async fn list_boards(path: String) -> Result<Vec<BoardEntry>, String> {
    let dir = to_path(&path);
    if !dir.is_dir() {
        return Err("folder not found".into());
    }
    Ok(boards_in(&dir))
}

/// Renames a board (keeping its .md / .markdown ending) or a board folder, in
/// the same place. Returns the new path. Refuses to overwrite something else.
#[tauri::command]
pub async fn rename_item(path: String, name: String) -> Result<String, String> {
    let from = to_path(&path);
    let parent = from.parent().ok_or("nothing to rename")?;
    if !from.exists() {
        return Err(if placeholder(&from).is_some_and(|s| s.exists()) {
            "This board is still downloading from iCloud. Try again in a moment.".into()
        } else {
            "Not found.".into()
        });
    }
    let to = if from.is_dir() {
        parent.join(clean_name(&name, "Boards"))
    } else {
        let ext = from.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "md".into());
        parent.join(format!("{}.{ext}", clean_name(&name, "Board")))
    };
    if to == from {
        return Ok(from.to_string_lossy().into());
    }
    // Same name in other letter case is fine (the file system sees one name).
    let same = to.to_string_lossy().to_lowercase() == from.to_string_lossy().to_lowercase();
    if !same && (to.exists() || placeholder(&to).is_some_and(|s| s.exists())) {
        return Err(format!("“{}” already exists.", to.file_name().unwrap_or_default().to_string_lossy()));
    }
    std::fs::rename(&from, &to).map_err(|e| e.to_string())?;
    Ok(to.to_string_lossy().into())
}

/// Deletes a board: to the Trash on a Mac, to "Recently Deleted" in Files on
/// iPhone (so it can still be brought back), or for good if that isn't possible.
#[tauri::command]
pub async fn delete_board(path: String) -> Result<(), String> {
    let file = to_path(&path);
    let target = if file.exists() {
        file
    } else {
        placeholder(&file).filter(|s| s.exists()).ok_or("Not found.")?
    };
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let url = NSURL::fileURLWithPath(&NSString::from_str(&target.to_string_lossy()));
        if NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None).is_ok() {
            return Ok(());
        }
    }
    std::fs::remove_file(&target).map_err(|e| e.to_string())
}
