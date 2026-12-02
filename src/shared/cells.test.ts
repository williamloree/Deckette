import { describe, expect, it } from "vitest";
import { backoff, buttonAt, moveButton, newId, resizePage, swipe } from "./cells";
import type { Page, PhoneButton } from "./types";

const page: Page<PhoneButton> = {
  id: "p",
  name: "P",
  rows: 2,
  cols: 2,
  buttons: [
    { id: "a", row: 0, col: 0, label: "A", icon: "Play", color: "#000000" },
    { id: "b", row: 1, col: 1, label: "B", icon: "Play", color: "#000000" },
  ],
};

describe("grid", () => {
  it("moves to an empty cell", () => {
    const p = moveButton(page, "a", 0, 1);
    expect(buttonAt(p.buttons, 0, 1)?.id).toBe("a");
    expect(buttonAt(p.buttons, 0, 0)).toBeUndefined();
  });
  it("swaps with an occupied cell", () => {
    const p = moveButton(page, "a", 1, 1);
    expect(buttonAt(p.buttons, 1, 1)?.id).toBe("a");
    expect(buttonAt(p.buttons, 0, 0)?.id).toBe("b");
  });
  it("refuses to shrink over buttons", () => {
    expect(typeof resizePage(page, 1, 2)).toBe("string");
    expect(resizePage(page, 3, 4)).toMatchObject({ rows: 3, cols: 4 });
    expect(typeof resizePage(page, 11, 2)).toBe("string");
  });
  it("swipes within bounds", () => {
    expect(swipe(0, 3, -80)).toBe(1);
    expect(swipe(0, 3, 80)).toBe(0);
    expect(swipe(2, 3, -80)).toBe(2);
    expect(swipe(1, 3, 20)).toBe(1);
  });
  it("backs off up to 4 s", () => {
    expect([0, 1, 2, 3, 10].map(backoff)).toEqual([500, 1000, 2000, 4000, 4000]);
  });
  it("makes ids the config accepts", () => {
    expect(newId()).toMatch(/^[0-9a-f]{16}$/);
  });
});
