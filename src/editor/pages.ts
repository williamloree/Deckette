import { newId } from "../shared/cells";
import type { Action, Button, Page } from "../shared/types";

export function addPage(pages: Page[]): Page[] {
  return [...pages, { id: newId(), name: `Page ${pages.length + 1}`, rows: 3, cols: 3, buttons: [] }];
}

export function movePage(pages: Page[], index: number, delta: number): Page[] {
  const to = index + delta;
  if (to < 0 || to >= pages.length) return pages;
  const next = [...pages];
  [next[index], next[to]] = [next[to], next[index]];
  return next;
}

/** Pages without this one, or why it cannot go. */
export function deletePage(pages: Page[], id: string): Page[] | string {
  if (pages.length === 1) return "Il faut garder au moins une page";
  const used = pages.some((p) => p.id !== id && p.buttons.some((b) => b.action.type === "page" && b.action.page === id));
  if (used) return "Un bouton mène à cette page : change-le d'abord";
  return pages.filter((p) => p.id !== id);
}

export function updatePage(pages: Page[], page: Page): Page[] {
  return pages.map((p) => (p.id === page.id ? page : p));
}

export function setButton(page: Page, button: Button): Page {
  const exists = page.buttons.some((b) => b.id === button.id);
  return { ...page, buttons: exists ? page.buttons.map((b) => (b.id === button.id ? button : b)) : [...page.buttons, button] };
}

export function removeButton(page: Page, id: string): Page {
  return { ...page, buttons: page.buttons.filter((b) => b.id !== id) };
}

export function newButton(row: number, col: number): Button {
  return { id: newId(), row, col, label: "Nouveau", icon: "Play", color: "#22c55e", action: { type: "media", key: "playPause" } };
}

export function defaultAction(type: Action["type"], firstPage: string): Action {
  switch (type) {
    case "volume":
      return { type, op: "up", value: 5 };
    case "media":
      return { type, key: "playPause" };
    case "launch":
      return { type, path: "", args: [] };
    case "open":
      return { type, target: "" };
    case "keys":
      return { type, combo: "Ctrl+Shift+M" };
    case "text":
      return { type, text: "" };
    case "dictation":
      return { type, enter: false };
    case "command":
      return { type, command: "" };
    case "window":
      return { type, op: "minimize", process: "" };
    case "lock":
      return { type };
    case "page":
      return { type, page: firstPage };
  }
}

/** "a b 'c d'" -> ["a", "b", "c d"]: arguments as typed in one field. */
export function splitArgs(s: string): string[] {
  const out: string[] = [];
  const re = /"([^"]*)"|'([^']*)'|(\S+)/g;
  for (const m of s.matchAll(re)) out.push(m[1] ?? m[2] ?? m[3]);
  return out;
}

export function joinArgs(args: string[]): string {
  return args.map((a) => (/\s/.test(a) || a === "" ? `"${a}"` : a)).join(" ");
}
