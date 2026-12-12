// Board folders: a folder of boards the user picks once, like an Obsidian
// vault. New boards are saved there, and the board menus list everything in
// it. A folder in iCloud ("iCloud Drive › Project MD") is on the iPhone and
// the Mac. Which folder is open is per device, in localStorage.
import { createFolder, folderRoots, isIOS, listFolders, pickFolder, renameItem, type FolderEntry } from "./backend";
import { closeSettings } from "./settings";
import { actionSheet, askText, onLongPress } from "./sheet";

const KEY = "projectmd.folders";

interface Stored {
  /** The open board folder. */
  current: string | null;
  /** Folders opened with "Choose existing folder…" (outside iCloud / this device). */
  extra: string[];
  /** The folder screen was shown once (first launch). */
  seen: boolean;
  /** Folders removed from the list (still on disk; choosing them again brings them back). */
  hidden: string[];
}

let state: Stored = { current: null, extra: [], seen: false, hidden: [] };
try {
  state = { ...state, ...JSON.parse(localStorage.getItem(KEY) || "{}") };
} catch {
  /* defaults */
}
function store() {
  try {
    localStorage.setItem(KEY, JSON.stringify(state));
  } catch {
    /* kept for this session only */
  }
}

interface Hooks {
  /** A folder was chosen: show its boards. */
  choose: (path: string) => void;
  /** The page may be closed without choosing (there is something to go back to). */
  canClose: () => boolean;
  /** A folder was renamed: boards open from it have new paths. */
  renamed: (from: string, to: string) => void;
  /** The open folder was removed from the list. */
  cleared: () => void;
}
let hooks: Hooks = { choose: () => {}, canClose: () => true, renamed: () => {}, cleared: () => {} };
export function initFolders(h: Hooks) {
  hooks = h;
}

export const currentFolder = () => state.current;
/** The open folder's name, for labels. */
export function currentFolderName(): string {
  const p = state.current;
  if (!p) return "";
  const last = p.replace(/[/\\]+$/, "").split(/[/\\]/).pop() || p;
  // iPhone: folders chosen in Files are file:// URLs ("My%20boards").
  if (!p.startsWith("file://")) return last;
  try {
    return decodeURIComponent(last);
  } catch {
    return last;
  }
}
/** First launch: the folder screen has never been shown. */
export const firstRun = () => !state.seen && !state.current;

const deviceName = isIOS ? (/iPad/.test(navigator.userAgent) || navigator.maxTouchPoints > 1 && /Macintosh/.test(navigator.userAgent) ? "iPad" : "iPhone") : "Mac";

// ---------------------------------------------------------------- page

const $ = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s)!;
const page = $("#folders-page");
const title = $("#folders-title");
const back = $<HTMLButtonElement>("#folders-back");
const done = $<HTMLButtonElement>("#folders-done");
const listView = $("#folders-list");
const rows = $("#folder-rows");
const rowsSection = $("#folder-rows-section");
const newView = $<HTMLFormElement>("#folders-new");
const nameInput = $<HTMLInputElement>("#folder-name");
const locIcloud = $<HTMLButtonElement>("#loc-icloud");
const locIcloudSub = $("#loc-icloud-sub");
const locLocal = $<HTMLButtonElement>("#loc-local");
const openBtn = $<HTMLButtonElement>("#folder-open");
const settingsName = $("#settings-folder-name");

$("#loc-local-name").textContent = `On this ${deviceName}`;

export const foldersOpen = () => !page.hidden;

export function openFolders(view: "list" | "new" = "list") {
  closeSettings();
  page.hidden = false;
  window.addEventListener("keydown", onKey, true);
  show(view);
}

export function closeFolders() {
  if (!hooks.canClose()) return;
  page.hidden = true;
  window.removeEventListener("keydown", onKey, true);
  if (!state.seen) {
    state.seen = true;
    store();
  }
}

function show(view: "list" | "new") {
  listView.hidden = view !== "list";
  newView.hidden = view !== "new";
  back.hidden = view !== "new";
  title.textContent = view === "new" ? "New Folder" : "Board Folders";
  done.hidden = view === "new" || !hooks.canClose();
  if (view === "list") paintList();
  else paintNew();
}

function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    if (!newView.hidden) show("list");
    else closeFolders();
  } else if (!(e.metaKey || e.ctrlKey)) {
    e.stopPropagation(); // board shortcuts don't run behind the page
  }
}

back.addEventListener("click", () => show("list"));
done.addEventListener("click", closeFolders);
$("#folder-create").addEventListener("click", () => show("new"));
$("#settings-folder").addEventListener("click", () => openFolders());

function choose(path: string) {
  state.hidden = state.hidden.filter((p) => p !== path);
  state.current = path;
  state.seen = true;
  store();
  paintSettings();
  page.hidden = true;
  window.removeEventListener("keydown", onKey, true);
  hooks.choose(path);
}

// ---------------------------------------------------------------- list

const ICONS: Record<FolderEntry["kind"], string> = {
  icloud: '<path d="M7 18h10a4 4 0 0 0 .6-7.95A6 6 0 0 0 6.1 9.6 4.2 4.2 0 0 0 7 18z" />',
  local: isIOS
    ? '<rect x="7" y="3" width="10" height="18" rx="2.2" /><path d="M10.5 18h3" />'
    : '<rect x="4" y="5" width="16" height="11" rx="1.5" /><path d="M2.5 19h19" />',
  other: '<path d="M3 6.5h6l2 2h10v10H3z" />',
};
const KIND_LABEL: Record<FolderEntry["kind"], string> = { icloud: "iCloud", local: `On this ${deviceName}`, other: "Folder" };

let listing = 0;
async function paintList() {
  const n = ++listing;
  let folders: FolderEntry[] = [];
  try {
    folders = await listFolders(state.extra);
  } catch (e) {
    console.error("listing folders failed", e);
  }
  if (n !== listing) return;
  folders = folders.filter((f) => !state.hidden.includes(f.path));
  const order = { icloud: 0, local: 1, other: 2 };
  folders.sort((a, b) => order[a.kind] - order[b.kind] || a.name.localeCompare(b.name));
  rows.replaceChildren(
    ...folders.map((f) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "set-row fold-row" + (f.path === state.current ? " on" : "");
      const icon = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      icon.setAttribute("viewBox", "0 0 24 24");
      icon.setAttribute("class", "fold-icon");
      icon.innerHTML = ICONS[f.kind]; // fixed markup, no file content
      const text = document.createElement("span");
      text.className = "fold-row-text";
      const name = document.createElement("span");
      name.textContent = f.name;
      const sub = document.createElement("span");
      sub.className = "fold-sub";
      sub.textContent = `${KIND_LABEL[f.kind]} · ${f.boards} ${f.boards === 1 ? "board" : "boards"}`;
      text.append(name, sub);
      const end = document.createElement("span");
      end.className = "fold-chev";
      end.textContent = f.path === state.current ? "✓" : "›";
      b.append(icon, text, end);
      b.addEventListener("click", () => choose(f.path));
      onLongPress(b, () => folderActions(f));
      return b;
    }),
  );
  rowsSection.hidden = !folders.length;
  done.hidden = !newView.hidden || !hooks.canClose();
}

// Long press (right-click on a Mac) on a folder: rename it, or take it off the list.
function folderActions(f: FolderEntry) {
  const actions = [];
  // A folder chosen in Files on iPhone can't be renamed from here (no access to its parent).
  if (!(isIOS && f.kind === "other")) actions.push({ label: "Rename", asks: true, run: () => renameFolder(f) });
  actions.push({ label: "Remove from Board Folders", run: () => removeFolder(f) });
  actionSheet(f.name, actions);
}

async function renameFolder(f: FolderEntry) {
  const name = await askText({ title: "Rename folder", value: f.name, ok: "Rename" });
  if (!name || name === f.name) return;
  let to: string;
  try {
    to = await renameItem(f.path, name);
  } catch (e) {
    window.alert(`Could not rename the folder: ${e}`);
    return;
  }
  state.extra = state.extra.map((p) => (p === f.path ? to : p));
  const wasCurrent = state.current === f.path;
  if (wasCurrent) state.current = to;
  store();
  paintSettings();
  hooks.renamed(f.path, to);
  paintList();
}

/** Only takes the folder off this list; its boards stay where they are. */
function removeFolder(f: FolderEntry) {
  state.extra = state.extra.filter((p) => p !== f.path);
  if (f.kind !== "other" && !state.hidden.includes(f.path)) state.hidden.push(f.path);
  const wasCurrent = state.current === f.path;
  if (wasCurrent) state.current = null;
  store();
  paintSettings();
  if (wasCurrent) hooks.cleared();
  paintList();
}

openBtn.addEventListener("click", async () => {
  let res: string | null = null;
  try {
    res = await pickFolder();
  } catch (e) {
    console.error("folder picker failed", e);
  }
  if (!res) return;
  if (!state.extra.includes(res)) state.extra.push(res);
  store();
  choose(res);
});

// ---------------------------------------------------------------- new folder

let icloudRoot: string | null = null;
let useIcloud = true;

function paintLoc() {
  locIcloud.classList.toggle("on", useIcloud);
  locLocal.classList.toggle("on", !useIcloud);
  locIcloud.setAttribute("aria-checked", String(useIcloud));
  locLocal.setAttribute("aria-checked", String(!useIcloud));
}

async function paintNew() {
  nameInput.value = "";
  try {
    icloudRoot = (await folderRoots()).icloud;
  } catch {
    icloudRoot = null;
  }
  locIcloud.disabled = !icloudRoot;
  locIcloudSub.textContent = icloudRoot
    ? "Syncs between your iPhone and Mac."
    : isIOS
      ? "Turn on iCloud Drive in the Settings app to use this."
      : "Set it up on your iPhone first, or use Choose existing folder… and pick a folder in iCloud Drive.";
  useIcloud = !!icloudRoot;
  paintLoc();
  if (!isIOS) nameInput.focus();
}

locIcloud.addEventListener("click", () => {
  useIcloud = true;
  paintLoc();
});
locLocal.addEventListener("click", () => {
  useIcloud = false;
  paintLoc();
});

newView.addEventListener("submit", async (e) => {
  e.preventDefault();
  const name = nameInput.value.trim() || "My boards";
  try {
    choose(await createFolder(name, useIcloud && !!icloudRoot));
  } catch (err) {
    window.alert(`Could not create the folder: ${err}`);
  }
});

// ---------------------------------------------------------------- settings row

function paintSettings() {
  settingsName.textContent = currentFolderName() || "None";
}
paintSettings();
