use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

mod folders;
#[cfg(target_os = "ios")]
mod folder_picker;

/// Watches the folders that contain open boards and tells the UI when one of
/// the open files changes on disk (edited in another app, or synced in by
/// iCloud / Google Drive). Folders are watched instead of files so that
/// editors that save by replacing the file are still noticed.
#[derive(Default)]
struct WatchState {
    watcher: Option<RecommendedWatcher>,
    /// canonical path -> path string the UI knows the file by
    files: HashMap<PathBuf, String>,
    /// watched folder -> number of open files (and board folders) using it
    dirs: HashMap<PathBuf, usize>,
    /// board folders shown in the app: canonical path -> path the UI knows
    folders: HashMap<PathBuf, String>,
}

type Shared = Mutex<WatchState>;

/// Files the app was asked to open (Finder "Open With", `open -a`, or command
/// line) before the UI was ready to receive them.
#[derive(Default)]
struct PendingOpens(Mutex<Vec<String>>);

#[tauri::command]
fn take_pending_opens(state: State<PendingOpens>) -> Vec<String> {
    state.0.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
}

fn request_open(app: &AppHandle, paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    if let Ok(mut v) = app.state::<PendingOpens>().0.lock() {
        v.extend(paths.iter().cloned());
    }
    let _ = app.emit("open-files", ());
}

/// Accepts plain paths and file:// URLs (what the file picker returns on iOS).
pub(crate) fn to_path(p: &str) -> PathBuf {
    #[cfg(target_os = "ios")]
    if let Some(path) = scoped::access(p) {
        return relocate(path);
    }
    let mut path = PathBuf::from(p);
    if p.starts_with("file://") {
        if let Ok(u) = tauri::Url::parse(p) {
            if let Ok(fp) = u.to_file_path() {
                path = fp;
            }
        }
    }
    #[cfg(mobile)]
    let path = relocate(path);
    #[cfg(all(target_os = "macos", feature = "app-store"))]
    let path = scoped::access_path(&path).unwrap_or(path);
    path
}

/// True in the Mac App Store build, which leaves updates to the App Store.
#[tauri::command]
fn app_store_build() -> bool {
    cfg!(feature = "app-store")
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

#[tauri::command]
async fn read_file(path: String) -> Result<String, String> {
    let file = to_path(&path);
    // A board iCloud has not downloaded yet: ask for it and wait a little.
    if !file.exists() {
        if let Some(stub) = folders::placeholder(&file).filter(|s| s.exists()) {
            folders::start_download(&file);
            for _ in 0..100 {
                if file.exists() && !stub.exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
        }
    }
    std::fs::read_to_string(&file).map_err(|e| e.to_string())
}

#[tauri::command]
fn write_file(path: String, contents: String) -> Result<(), String> {
    std::fs::write(to_path(&path), contents).map_err(|e| e.to_string())?;
    // Mac App Store: a board just made with the save panel only exists now,
    // so its bookmark can only be kept after this first write.
    #[cfg(all(target_os = "macos", feature = "app-store"))]
    to_path(&path);
    Ok(())
}

fn ensure_watcher(app: &AppHandle, s: &mut WatchState) -> Result<(), String> {
    if s.watcher.is_some() {
        return Ok(());
    }
    let handle = app.clone();
    let watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        let Ok(ev) = res else { return };
        if matches!(ev.kind, EventKind::Access(_)) {
            return;
        }
        let st = handle.state::<Shared>();
        let Ok(s) = st.lock() else { return };
        for p in &ev.paths {
            let known = s.files.get(&canon(p)).or_else(|| s.files.get(p));
            if let Some(orig) = known {
                let _ = handle.emit("file-changed", orig.clone());
            }
            // A board added, removed or renamed in a board folder.
            if let Some(dir) = p.parent() {
                if let Some(orig) = s.folders.get(&canon(dir)).or_else(|| s.folders.get(dir)) {
                    let _ = handle.emit("folder-changed", orig.clone());
                }
            }
        }
    })
    .map_err(|e| e.to_string())?;
    s.watcher = Some(watcher);
    Ok(())
}

/// Starts watching a folder, shared by the files and board folders in it.
fn watch_dir(s: &mut WatchState, dir: PathBuf) -> Result<(), String> {
    let c = s.dirs.entry(dir.clone()).or_insert(0);
    *c += 1;
    if *c == 1 {
        if let Some(w) = s.watcher.as_mut() {
            w.watch(&dir, RecursiveMode::NonRecursive).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn unwatch_dir(s: &mut WatchState, dir: &Path) {
    let remaining = match s.dirs.get_mut(dir) {
        Some(c) => {
            *c = c.saturating_sub(1);
            *c
        }
        None => return,
    };
    if remaining == 0 {
        s.dirs.remove(dir);
        if let Some(w) = s.watcher.as_mut() {
            let _ = w.unwatch(dir);
        }
    }
}

#[tauri::command]
fn watch_file(app: AppHandle, state: State<Shared>, path: String) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    ensure_watcher(&app, &mut s)?;
    let file = canon(&to_path(&path));
    if s.files.contains_key(&file) {
        return Ok(());
    }
    let dir = file.parent().ok_or("file has no parent folder")?.to_path_buf();
    s.files.insert(file, path);
    watch_dir(&mut s, dir)
}

#[tauri::command]
fn unwatch_file(state: State<Shared>, path: String) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    let file = canon(&to_path(&path));
    if s.files.remove(&file).is_none() {
        return Ok(());
    }
    if let Some(dir) = file.parent().map(Path::to_path_buf) {
        unwatch_dir(&mut s, &dir);
    }
    Ok(())
}

/// Tells the UI ("folder-changed") when boards appear in or leave a folder.
#[tauri::command]
fn watch_folder(app: AppHandle, state: State<Shared>, path: String) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    ensure_watcher(&app, &mut s)?;
    let dir = canon(&to_path(&path));
    if s.folders.contains_key(&dir) {
        return Ok(());
    }
    s.folders.insert(dir.clone(), path);
    watch_dir(&mut s, dir)
}

#[tauri::command]
fn unwatch_folder(state: State<Shared>, path: String) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    let dir = canon(&to_path(&path));
    if s.folders.remove(&dir).is_some() {
        unwatch_dir(&mut s, &dir);
    }
    Ok(())
}

/// iOS and the sandboxed Mac App Store build: files picked outside the app
/// (iCloud Drive, other apps' folders, anywhere on a Mac) can only be read and
/// written after asking for security-scoped access. A bookmark is kept for
/// each one so it can be reopened after a relaunch.
#[cfg(any(target_os = "ios", all(target_os = "macos", feature = "app-store")))]
mod scoped {
    #[cfg(target_os = "ios")]
    use objc2::rc::Retained;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSData, NSString, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions, NSURL};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Mutex, OnceLock};

    static STORE: OnceLock<PathBuf> = OnceLock::new();
    static OPEN: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);

    pub fn init(data_dir: PathBuf) {
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = STORE.set(data_dir.join("bookmarks.json"));
    }

    fn load() -> HashMap<String, Vec<u8>> {
        STORE
            .get()
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn store(key: &str, data: Vec<u8>) {
        let Some(f) = STORE.get() else { return };
        let mut all = load();
        all.insert(key.to_string(), data);
        if let Ok(json) = serde_json::to_vec(&all) {
            let _ = std::fs::write(f, json);
        }
    }

    fn path_of(url: &NSURL) -> Option<PathBuf> {
        url.path().map(|p| PathBuf::from(p.to_string()))
    }

    #[cfg(target_os = "ios")]
    const CREATE: NSURLBookmarkCreationOptions = NSURLBookmarkCreationOptions::empty();
    #[cfg(target_os = "macos")]
    const CREATE: NSURLBookmarkCreationOptions = NSURLBookmarkCreationOptions::WithSecurityScope;

    fn bookmark(url: &NSURL) -> Option<Vec<u8>> {
        url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            CREATE,
            None,
            None,
        )
        .ok()
        .map(|d| d.to_vec())
    }

    /// Mac App Store build. Files the user picked, dropped on the window or
    /// opened from Finder are accessible for the rest of this run: keep a
    /// bookmark for them. Files from an earlier run (tabs reopened at launch)
    /// are reached through that bookmark. Returns the path to use, or None
    /// when there is no access (yet), e.g. a board not written yet.
    #[cfg(target_os = "macos")]
    pub fn access_path(path: &std::path::Path) -> Option<PathBuf> {
        let key = path.to_string_lossy().into_owned();
        let mut open = OPEN.lock().ok()?;
        let open = open.get_or_insert_with(HashMap::new);
        if let Some(path) = open.get(&key) {
            return Some(path.clone());
        }
        let url = NSURL::fileURLWithPath(&NSString::from_str(&key));
        // A bookmark can only be made while the file is accessible.
        if let Some(b) = bookmark(&url) {
            store(&key, b);
            open.insert(key, path.to_path_buf());
            return Some(path.to_path_buf());
        }
        let stored = load();
        if let Some(b) = stored.get(&key) {
            let rp = resolve(&key, b).unwrap_or_else(|| path.to_path_buf());
            open.insert(key, rp.clone());
            return Some(rp);
        }
        // A board inside a board folder picked in an earlier run: open the
        // folder's access, then the file is reachable too.
        let parent = path.ancestors().skip(1).find_map(|a| {
            let k = a.to_string_lossy().into_owned();
            stored.get(&k).map(|b| (k, b.clone()))
        })?;
        let rp = resolve(&parent.0, &parent.1)?;
        open.insert(parent.0, rp);
        if let Some(b) = bookmark(&url) {
            store(&key, b);
        }
        open.insert(key, path.to_path_buf());
        Some(path.to_path_buf())
    }

    /// Opens access through a saved bookmark; returns the (maybe moved) path.
    /// Access stays open for the rest of the run (the URL is not stopped).
    #[cfg(target_os = "macos")]
    fn resolve(key: &str, data: &[u8]) -> Option<PathBuf> {
        let data = NSData::with_bytes(data);
        let mut stale = Bool::NO;
        let resolved = unsafe {
            NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                &data,
                NSURLBookmarkResolutionOptions::WithSecurityScope
                    | NSURLBookmarkResolutionOptions::WithoutUI,
                None,
                &mut stale,
            )
        }
        .ok()?;
        if !unsafe { resolved.startAccessingSecurityScopedResource() } {
            return None;
        }
        if stale.as_bool() {
            if let Some(b) = bookmark(&resolved) {
                store(key, b);
            }
        }
        path_of(&resolved)
    }

    /// Starts access for a file:// URL and returns the path to use for it.
    /// Returns None for anything that does not need it.
    #[cfg(target_os = "ios")]
    pub fn access(p: &str) -> Option<PathBuf> {
        if !p.starts_with("file://") {
            return None;
        }
        let mut open = OPEN.lock().ok()?;
        let open = open.get_or_insert_with(HashMap::new);
        if let Some(path) = open.get(p) {
            return Some(path.clone());
        }
        // Inside the app's own container no permission is needed.
        let url: Retained<NSURL> = NSURL::URLWithString(&NSString::from_str(p))?;
        let mut path = path_of(&url)?;
        let home = std::env::var("HOME").unwrap_or_default();
        if !home.is_empty() && path.starts_with(&home) {
            open.insert(p.to_string(), path.clone());
            return Some(path);
        }

        // Granted in this run (just picked, or handed over by the Files app)?
        let mut ok = unsafe { url.startAccessingSecurityScopedResource() };
        if ok {
            if let Some(b) = bookmark(&url) {
                store(p, b);
            }
        } else if let Some(data) = load().get(p) {
            // Picked in an earlier run: resolve the saved bookmark.
            let data = NSData::with_bytes(data);
            let mut stale = Bool::NO;
            if let Ok(resolved) = unsafe {
                NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                    &data,
                    NSURLBookmarkResolutionOptions::empty(),
                    None,
                    &mut stale,
                )
            } {
                ok = unsafe { resolved.startAccessingSecurityScopedResource() };
                if ok {
                    if let Some(rp) = path_of(&resolved) {
                        path = rp;
                    }
                    if stale.as_bool() {
                        if let Some(b) = bookmark(&resolved) {
                            store(p, b);
                        }
                    }
                }
            }
        }
        // Access stays open for the rest of the run (the URL is not stopped).
        if ok {
            open.insert(p.to_string(), path.clone());
        }
        Some(path)
    }
}

/// Creates a new board and returns its path: in `folder` (a board folder)
/// when given, otherwise in the app's Documents folder (shown in the Files
/// app as "On My iPhone › Project MD").
#[tauri::command]
fn create_board(app: AppHandle, name: String, folder: Option<String>) -> Result<String, String> {
    let dir = match folder {
        Some(f) => to_path(&f),
        None => app.path().document_dir().map_err(|e| e.to_string())?,
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let base = folders::clean_name(&name, "Board");
    let taken = |p: &Path| p.exists() || folders::placeholder(p).is_some_and(|s| s.exists());
    let mut path = dir.join(format!("{base}.md"));
    let mut n = 2;
    while taken(&path) {
        path = dir.join(format!("{base} {n}.md"));
        n += 1;
    }
    std::fs::write(&path, "## To do\n\n## Doing\n\n## Done\n").map_err(|e| e.to_string())?;
    // Mac App Store: keep access to the new file (inside a picked folder).
    #[cfg(all(target_os = "macos", feature = "app-store"))]
    to_path(&path.to_string_lossy());
    Ok(path.to_string_lossy().into_owned())
}

/// The app's Documents folder on phones. Its absolute path can change when the
/// app is updated or reinstalled, so saved paths inside an older copy of it are
/// mapped onto the current one.
#[cfg(mobile)]
static DOC_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(mobile)]
fn relocate(p: PathBuf) -> PathBuf {
    if p.exists() {
        return p;
    }
    let Some(doc) = DOC_DIR.get() else { return p };
    let s = p.to_string_lossy();
    match s.find("/Documents/") {
        Some(i) => {
            let moved = doc.join(&s[i + "/Documents/".len()..]);
            if moved.exists() { moved } else { p }
        }
        None => p,
    }
}

/// iPhone / iPad: "Choose existing folder…". Shows the Files folder picker and
/// returns the folder's file:// URL (None when cancelled). Elsewhere the UI
/// uses the dialog plugin's folder picker instead.
#[tauri::command]
async fn pick_folder(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    #[cfg(target_os = "ios")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        window
            .with_webview(move |w| folder_picker::present(w.view_controller(), tx))
            .map_err(|e| e.to_string())?;
        let url = tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten())
            .await
            .map_err(|e| e.to_string())?;
        // Open the folder's access now and keep a bookmark for later launches.
        if let Some(u) = &url {
            to_path(u);
        }
        Ok(url)
    }
    #[cfg(not(target_os = "ios"))]
    {
        let _ = window;
        Err("not available here".into())
    }
}

/// Native menu bar. Items send their id to the UI, which runs the action.
#[cfg(desktop)]
fn build_menu(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
    let item = |id: &str, label: &str, accel: Option<&str>| {
        let mut b = MenuItemBuilder::with_id(id, label);
        if let Some(a) = accel {
            b = b.accelerator(a);
        }
        b.build(app)
    };

    let app_menu = SubmenuBuilder::new(app, "Project MD").about(None);
    // The App Store version is updated by the App Store.
    #[cfg(not(feature = "app-store"))]
    let app_menu = app_menu
        .item(&item("check-updates", "Check for Updates…", None)?)
        .separator();
    #[cfg(feature = "app-store")]
    let app_menu = app_menu.separator();
    let app_menu = app_menu
        .item(&item("settings", "Settings…", Some("CmdOrCtrl+,"))?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;
    let file = SubmenuBuilder::new(app, "File")
        .item(&item("new", "New Board…", Some("CmdOrCtrl+N"))?)
        .item(&item("open", "Open…", Some("CmdOrCtrl+O"))?)
        .item(&item("folders", "Board Folders…", Some("CmdOrCtrl+Shift+O"))?)
        .separator()
        .item(&item("close-tab", "Close Tab", Some("CmdOrCtrl+W"))?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .item(&item("undo", "Undo", Some("CmdOrCtrl+Z"))?)
        .item(&item("redo", "Redo", Some("CmdOrCtrl+Shift+Z"))?)
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .separator()
        .item(&item("find", "Find", Some("CmdOrCtrl+F"))?)
        .build()?;
    let card = SubmenuBuilder::new(app, "Card")
        .item(&item("urgency-1", "Urgency !", Some("Ctrl+1"))?)
        .item(&item("urgency-2", "Urgency !!", Some("Ctrl+2"))?)
        .item(&item("urgency-3", "Urgency !!!", Some("Ctrl+3"))?)
        .item(&item("urgency-0", "No Urgency", Some("Ctrl+0"))?)
        .separator()
        .item(&item("sort-urgency", "Sort List by Urgency", None)?)
        .item(&item("clear-filter", "Clear Filter", None)?)
        .build()?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&item("zoom-in", "Zoom In", Some("CmdOrCtrl+="))?)
        .item(&item("zoom-out", "Zoom Out", Some("CmdOrCtrl+-"))?)
        .item(&item("zoom-reset", "Actual Size", Some("CmdOrCtrl+0"))?)
        .separator()
        .fullscreen()
        .build()?;
    let window = SubmenuBuilder::new(app, "Window").minimize().maximize().build()?;

    let menu = MenuBuilder::new(app)
        .items(&[&app_menu, &file, &edit, &card, &view, &window])
        .build()?;
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        let _ = app.emit("menu", event.id().as_ref());
    });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());
    // Remember the window's size and position between launches.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_window_state::Builder::default().build());
    // Taptic feedback while dragging cards on iPhone/iPad.
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_haptics::init());
    builder
        .manage(Shared::default())
        .manage(PendingOpens::default())
        .setup(|app| {
            let args: Vec<String> = std::env::args()
                .skip(1)
                .filter(|a| !a.starts_with('-'))
                .collect();
            request_open(app.handle(), args);
            #[cfg(any(target_os = "ios", all(target_os = "macos", feature = "app-store")))]
            if let Ok(d) = app.path().app_data_dir() {
                scoped::init(d);
            }
            #[cfg(mobile)]
            if let Ok(d) = app.path().document_dir() {
                let _ = std::fs::create_dir_all(&d);
                let _ = DOC_DIR.set(d);
            }
            #[cfg(desktop)]
            build_menu(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            read_file,
            write_file,
            watch_file,
            unwatch_file,
            take_pending_opens,
            create_board,
            app_store_build,
            watch_folder,
            unwatch_folder,
            folders::folder_roots,
            folders::list_folders,
            folders::create_folder,
            folders::list_boards,
            folders::rename_item,
            folders::delete_board,
            pick_folder
        ])
        .build(tauri::generate_context!())
        .expect("error while building Project MD")
        .run(|_app, _event| {
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            if let tauri::RunEvent::Opened { urls } = _event {
                // iOS: keep the URL so security-scoped access can be requested.
                #[cfg(target_os = "ios")]
                let paths = urls
                    .into_iter()
                    .filter(|u| u.scheme() == "file")
                    .map(|u| u.to_string())
                    .collect();
                #[cfg(not(target_os = "ios"))]
                let paths = urls
                    .into_iter()
                    .filter_map(|u| u.to_file_path().ok())
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                request_open(_app, paths);
            }
        });
}
