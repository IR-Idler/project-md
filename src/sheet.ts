// Small shared UI pieces: long press (right-click on a Mac), an action sheet
// and a prompt for a name. Labels are set with textContent only.
import { haptic, isIOS, isNative } from "./backend";

const LONG_MS = 500;

/**
 * Runs `fn` on a long press (touch, or holding the mouse) or a right-click.
 * The click that ends a long press is swallowed, so the item doesn't also open.
 */
export function onLongPress(target: HTMLElement, fn: () => void) {
  let timer = 0;
  let x = 0;
  let y = 0;
  let fired = false;
  const cancel = () => {
    clearTimeout(timer);
    timer = 0;
  };
  const fire = () => {
    cancel();
    if (fired) return;
    fired = true;
    haptic("lift");
    fn();
  };
  target.addEventListener("pointerdown", (e) => {
    // Long press is for touch; with a mouse it's a right-click.
    if (e.button !== 0 || e.pointerType === "mouse") return;
    fired = false;
    x = e.clientX;
    y = e.clientY;
    cancel();
    timer = window.setTimeout(fire, LONG_MS);
  });
  target.addEventListener("pointermove", (e) => {
    if (timer && Math.hypot(e.clientX - x, e.clientY - y) > 8) cancel(); // scrolling
  });
  for (const ev of ["pointerup", "pointercancel", "pointerleave"]) target.addEventListener(ev, cancel);
  target.addEventListener(
    "click",
    (e) => {
      if (!fired) return;
      fired = false;
      e.preventDefault();
      e.stopImmediatePropagation();
    },
    true,
  );
  // Right-click on a Mac; on iPhone a long press may also send this.
  target.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    fire();
  });
}

export interface SheetAction {
  label: string;
  /** Shown in red (deleting). */
  danger?: boolean;
  /** Opens a dialog first ("Rename…" in a Mac menu). */
  asks?: boolean;
  run: () => void;
}

/**
 * A list of actions for one item. Mac app: a native right-click menu at the
 * pointer. Elsewhere: a sheet with Cancel, sliding up from the bottom on a phone.
 */
export function actionSheet(title: string, actions: SheetAction[]) {
  if (isNative && !isIOS) {
    macMenu(actions).catch((e) => console.error("menu failed", e));
    return;
  }
  const back = document.createElement("div");
  back.className = "sheet-backdrop as-backdrop";
  const sheet = document.createElement("div");
  sheet.className = "sheet action-sheet";
  sheet.setAttribute("role", "menu");
  const head = document.createElement("div");
  head.className = "as-title";
  head.textContent = title;
  const group = document.createElement("div");
  group.className = "as-group";
  const close = () => {
    back.remove();
    window.removeEventListener("keydown", onKey, true);
  };
  for (const a of actions) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "as-btn" + (a.danger ? " danger" : "");
    b.textContent = a.label;
    b.addEventListener("click", () => {
      close();
      a.run();
    });
    group.append(b);
  }
  const cancel = document.createElement("button");
  cancel.type = "button";
  cancel.className = "as-btn as-cancel";
  cancel.textContent = "Cancel";
  cancel.addEventListener("click", close);
  sheet.append(head, group, cancel);
  back.append(sheet);
  back.addEventListener("pointerdown", (e) => {
    if (e.target === back) close();
  });
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  };
  window.addEventListener("keydown", onKey, true);
  document.body.append(back);
  if (!isIOS) group.querySelector("button")?.focus({ focusVisible: false } as FocusOptions);
}

/** Asks for a name. Resolves null on cancel. */
export function askText(opts: { title: string; value: string; ok: string; hint?: string; placeholder?: string }): Promise<string | null> {
  return new Promise((resolve) => {
    const back = document.createElement("div");
    back.className = "sheet-backdrop";
    const form = document.createElement("form");
    form.className = "sheet";
    const label = document.createElement("label");
    label.className = "sheet-label";
    label.textContent = opts.title;
    const input = document.createElement("input");
    input.className = "sheet-input";
    input.type = "text";
    input.value = opts.value;
    input.placeholder = opts.placeholder ?? "";
    input.spellcheck = false;
    input.autocapitalize = "words";
    input.setAttribute("enterkeyhint", "done");
    const hint = document.createElement("p");
    hint.className = "sheet-hint";
    hint.textContent = opts.hint ?? "";
    const row = document.createElement("div");
    row.className = "sheet-actions";
    const cancel = document.createElement("button");
    cancel.className = "btn";
    cancel.type = "button";
    cancel.textContent = "Cancel";
    const ok = document.createElement("button");
    ok.className = "btn primary";
    ok.type = "submit";
    ok.textContent = opts.ok;
    row.append(cancel, ok);
    form.append(label, input, hint, row);
    back.append(form);
    document.body.append(back);
    const done = (v: string | null) => {
      back.remove();
      resolve(v);
    };
    cancel.addEventListener("click", () => done(null));
    back.addEventListener("pointerdown", (e) => {
      if (e.target === back) done(null);
    });
    form.addEventListener("keydown", (e) => {
      e.stopPropagation(); // typing doesn't trigger board shortcuts
      if (e.key === "Escape") done(null);
    });
    form.addEventListener("submit", (e) => {
      e.preventDefault();
      done(input.value.trim() || null);
    });
    input.focus();
    input.select();
  });
}

async function macMenu(actions: SheetAction[]) {
  const { Menu, MenuItem, PredefinedMenuItem } = await import("@tauri-apps/api/menu");
  const items = [];
  for (const a of actions) {
    // Deleting sits apart, below a line.
    if (a.danger && items.length) items.push(await PredefinedMenuItem.new({ item: "Separator" }));
    items.push(await MenuItem.new({ text: a.label + (a.asks ? "…" : ""), action: () => a.run() }));
  }
  const menu = await Menu.new({ items });
  await menu.popup();
}
