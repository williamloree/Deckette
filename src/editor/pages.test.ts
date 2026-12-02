import { describe, expect, it } from "vitest";
import { addPage, deletePage, joinArgs, movePage, newButton, removeButton, setButton, splitArgs } from "./pages";
import type { Page } from "../shared/types";

const base: Page[] = [{ id: "p1", name: "Page 1", rows: 3, cols: 3, buttons: [] }];

describe("pages", () => {
  it("adds, reorders and deletes", () => {
    const two = addPage(base);
    expect(two).toHaveLength(2);
    expect(two[1].name).toBe("Page 2");
    const swapped = movePage(two, 0, 1);
    expect(swapped[0].id).toBe(two[1].id);
    expect(movePage(two, 0, -1)).toBe(two);
    expect(deletePage(two, "p1")).toEqual([two[1]]);
    expect(typeof deletePage(base, "p1")).toBe("string");
  });

  it("refuses to delete a page a button leads to", () => {
    const two = addPage(base);
    const b = { ...newButton(0, 0), action: { type: "page" as const, page: two[1].id } };
    const pages = [setButton(two[0], b), two[1]];
    expect(typeof deletePage(pages, two[1].id)).toBe("string");
  });

  it("adds, edits and removes buttons", () => {
    const b = newButton(1, 2);
    let p = setButton(base[0], b);
    expect(p.buttons).toHaveLength(1);
    p = setButton(p, { ...b, label: "X" });
    expect(p.buttons[0].label).toBe("X");
    expect(removeButton(p, b.id).buttons).toHaveLength(0);
  });

  it("splits and joins arguments", () => {
    expect(splitArgs(`--a "b c" 'd' e`)).toEqual(["--a", "b c", "d", "e"]);
    expect(joinArgs(["--a", "b c"])).toBe(`--a "b c"`);
    expect(splitArgs(joinArgs(["x y", "z"]))).toEqual(["x y", "z"]);
  });
});
