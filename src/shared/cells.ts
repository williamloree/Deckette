import type { Cell, Page } from "./types";

export function buttonAt<B extends Cell>(buttons: B[], row: number, col: number): B | undefined {
  return buttons.find((b) => b.row === row && b.col === col);
}

/** Moves a button to a cell; a button already there takes the old place. */
export function moveButton<B extends Cell>(page: Page<B>, id: string, row: number, col: number): Page<B> {
  const from = page.buttons.find((b) => b.id === id);
  if (!from) return page;
  return {
    ...page,
    buttons: page.buttons.map((b) => {
      if (b.id === id) return { ...b, row, col };
      if (b.row === row && b.col === col) return { ...b, row: from.row, col: from.col };
      return b;
    }),
  };
}

/** New grid size, or an error if a button would fall outside. */
export function resizePage<B extends Cell>(page: Page<B>, rows: number, cols: number): Page<B> | string {
  if (rows < 1 || cols < 1 || rows > 10 || cols > 10) return "Grille de 1 à 10 lignes et colonnes";
  if (page.buttons.some((b) => b.row >= rows || b.col >= cols)) {
    return "Des boutons seraient hors de la grille : déplace-les d'abord";
  }
  return { ...page, rows, cols };
}

export function newId(): string {
  const b = new Uint8Array(8);
  crypto.getRandomValues(b);
  return Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
}

/** Page index after a horizontal swipe of dx pixels (threshold 50 px), clamped. */
export function swipe(index: number, count: number, dx: number): number {
  if (Math.abs(dx) < 50) return index;
  return Math.min(count - 1, Math.max(0, index + (dx < 0 ? 1 : -1)));
}

/** Reconnection delay: 0.5 s, 1 s, 2 s, then 4 s at most. */
export function backoff(attempt: number): number {
  return Math.min(4000, 500 * 2 ** attempt);
}
