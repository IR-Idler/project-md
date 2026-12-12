// Thin layer over the native side. In a plain browser (used only for quick UI
// testing with `npm run dev`) it falls back to an in-memory demo file.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const isNative = "__TAURI_INTERNALS__" in window;

/** iPhone / iPad (iPadOS reports itself as a Mac with touch). */
export const isIOS =
  isNative &&
  (/iPhone|iPad|iPod/.test(navigator.userAgent) ||
    (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1));

/**
 * Taptic feedback on iPhone/iPad (no-op elsewhere): "lift" when a card is
 * picked up, "tick" when its drop spot moves, "drop" when it lands.
 */
export function haptic(kind: "lift" | "tick" | "drop") {
  if (!isIOS) return;
  import("@tauri-apps/plugin-haptics")
    .then((h) =>
      kind === "tick" ? h.selectionFeedback() : h.impactFeedback(kind === "lift" ? "medium" : "light"),
    )
    .catch(() => {});
}

/** The Mac App Store build, which leaves updates to the App Store. */
export const isAppStoreBuild: Promise<boolean> = isNative
  ? invoke<boolean>("app_store_build").catch(() => false)
  : Promise.resolve(false);

/**
 * Makes a new board and returns its path: in `folder` (a board folder) when
 * given, otherwise (iOS) in the app's Documents folder.
 */
export function createBoard(name: string, folder?: string): Promise<string> {
  if (!isNative) {
    const dir = folder ?? "/demo";
    let path = `${dir}/${name}.md`;
    for (let n = 2; demo.has(path); n++) path = `${dir}/${name} ${n}.md`;
    demo.set(path, "## To do\n\n## Doing\n\n## Done\n");
    demoFolderChanged(dir);
    return Promise.resolve(path);
  }
  return invoke<string>("create_board", { name, folder: folder ?? null });
}

// ---------------------------------------------------------------- board folders

export type FolderKind = "icloud" | "local" | "other";
export interface FolderEntry {
  name: string;
  path: string;
  kind: FolderKind;
  boards: number;
}
export interface BoardEntry {
  name: string;
  path: string;
  /** Last change, ms since 1970. */
  modified: number;
  /** Still being downloaded from iCloud. */
  cloud: boolean;
}

/** Where new folders go: the app's iCloud Drive folder (null if not available) and this device. */
export function folderRoots(): Promise<{ icloud: string | null; local: string }> {
  if (!isNative) return Promise.resolve({ icloud: "/demo/iCloud", local: "/demo/Local" });
  return invoke("folder_roots");
}

/** Every board folder: in iCloud, on this device, plus `extra` folders opened elsewhere. */
export function listFolders(extra: string[]): Promise<FolderEntry[]> {
  if (!isNative) {
    const out: FolderEntry[] = [];
    const seen = new Set<string>();
    for (const dir of [...demoDirs, ...extra]) {
      if (seen.has(dir)) continue;
      seen.add(dir);
      const kind: FolderKind = dir.startsWith("/demo/iCloud/") ? "icloud" : dir.startsWith("/demo/Local/") ? "local" : "other";
      out.push({ name: dir.split("/").pop()!, path: dir, kind, boards: demoBoards(dir).length });
    }
    return Promise.resolve(out);
  }
  return invoke("list_folders", { extra });
}

/** Makes a board folder (or reuses one of that name) and returns its path. */
export function createFolder(name: string, icloud: boolean): Promise<string> {
  if (!isNative) {
    const dir = `/demo/${icloud ? "iCloud" : "Local"}/${name.replace(/[/\\:]/g, "-")}`;
    demoDirs.add(dir);
    return Promise.resolve(dir);
  }
  return invoke("create_folder", { name, icloud });
}

/**
 * "Choose existing folder…": the folder picker. Returns the folder (a path, or
 * on iPhone a file:// URL) or null when cancelled.
 */
export async function pickFolder(): Promise<string | null> {
  if (isIOS) return invoke<string | null>("pick_folder");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const res = await open({ directory: true, canCreateDirectories: true });
  return typeof res === "string" ? res : null;
}

/** The boards in a folder, sorted by name. */
export function listBoards(path: string): Promise<BoardEntry[]> {
  return isNative ? invoke("list_boards", { path }) : Promise.resolve(demoBoards(path));
}

/** Renames a board or board folder in place; returns the new path. */
export function renameItem(path: string, name: string): Promise<string> {
  if (isNative) return invoke<string>("rename_item", { path, name });
  const clean = name.replace(/[/\\:]/g, "-").trim();
  const dir = path.slice(0, path.lastIndexOf("/"));
  if (demoDirs.has(path)) {
    const to = `${dir}/${clean}`;
    demoDirs.delete(path);
    demoDirs.add(to);
    for (const [k, v] of [...demo]) if (k.startsWith(path + "/")) (demo.delete(k), demo.set(to + k.slice(path.length), v));
    return Promise.resolve(to);
  }
  const to = `${dir}/${clean}.md`;
  if (demo.has(to)) return Promise.reject(`“${clean}.md” already exists.`);
  demo.set(to, demo.get(path) ?? "");
  demo.delete(path);
  demoFolderChanged(dir);
  return Promise.resolve(to);
}

/** Deletes a board (to the Trash / Recently Deleted where possible). */
export function deleteBoard(path: string): Promise<void> {
  if (isNative) return invoke("delete_board", { path });
  demo.delete(path);
  demoFolderChanged(path.slice(0, path.lastIndexOf("/")));
  return Promise.resolve();
}

export function watchFolder(path: string): Promise<void> {
  return isNative ? invoke("watch_folder", { path }) : Promise.resolve();
}

export function unwatchFolder(path: string): Promise<void> {
  return isNative ? invoke("unwatch_folder", { path }) : Promise.resolve();
}

const folderListeners: ((path: string) => void)[] = [];
/** A board appeared in, or left, a watched folder. */
export function onFolderChanged(cb: (path: string) => void) {
  if (isNative) listen<string>("folder-changed", (e) => cb(e.payload));
  else folderListeners.push(cb);
}
function demoFolderChanged(dir: string) {
  for (const cb of folderListeners) cb(dir);
}

const demo = new Map<string, string>([
  [
    "/demo/hello.md",
    "## Doing !\n\n### Presentation vidéo 🟩\n\nLet's make it clear what the software does.\n\n### Presentation website 🟥\n\nSimple and to the point\n\n## To Do Later\n\n### Android builds 🟩\n\n### Windows builds 🟩\n\n### Mac builds 🟩\n\n## Done\n\n### Linux build\n\n### Nice ui\n",
  ],
]);

// A large board for checking scrolling in the browser.
demo.set(
  "/demo/big.md",
  Array.from({ length: 9 }, (_, i) =>
    `## List ${i + 1}\n\n` +
    Array.from({ length: 25 }, (_, j) => `### Card ${i + 1}.${j + 1}\n\nSome notes for this card.\nSecond line.\n\n`).join(""),
  ).join(""),
);

// Browser preview: demo board folders.
const demoDirs = new Set(["/demo/iCloud/Erik's boards", "/demo/Local/Scratch"]);
function demoBoards(dir: string): BoardEntry[] {
  return [...demo.keys()]
    .filter((p) => p.startsWith(dir + "/") && !p.slice(dir.length + 1).includes("/"))
    .map((p) => ({ name: p.slice(dir.length + 1).replace(/\.md$/, ""), path: p, modified: 0, cloud: false }))
    .sort((a, b) => a.name.localeCompare(b.name));
}
demo.set("/demo/iCloud/Erik's boards/Project MD.md", demo.get("/demo/hello.md")!);
demo.set("/demo/iCloud/Erik's boards/Groceries.md", "## Buy\n\n### Milk\n\n### Bread 🟨\n\n## Got\n");

export function readFile(path: string): Promise<string> {
  if (isNative) return invoke<string>("read_file", { path });
  const t = demo.get(path);
  return t == null ? Promise.reject("not found") : Promise.resolve(t);
}

export function writeFile(path: string, contents: string): Promise<void> {
  if (isNative) return invoke("write_file", { path, contents });
  demo.set(path, contents);
  return Promise.resolve();
}

export function watchFile(path: string): Promise<void> {
  return isNative ? invoke("watch_file", { path }) : Promise.resolve();
}

export function unwatchFile(path: string): Promise<void> {
  return isNative ? invoke("unwatch_file", { path }) : Promise.resolve();
}

export function onFileChanged(cb: (path: string) => void) {
  if (isNative) listen<string>("file-changed", (e) => cb(e.payload));
}

/** Files the OS asked us to open (Finder "Open With", command line). */
export function onOpenRequest(cb: (paths: string[]) => void) {
  if (!isNative) return;
  const take = () => invoke<string[]>("take_pending_opens").then((p) => p.length && cb(p));
  listen("open-files", take);
  take();
}

/** Native menu bar items (desktop). */
export function onMenu(cb: (id: string) => void) {
  if (isNative) listen<string>("menu", (e) => cb(e.payload));
}
