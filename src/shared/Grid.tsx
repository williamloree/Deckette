import type { ReactNode } from "react";
import type { Cell } from "./types";
import { buttonAt } from "./cells";
import { Icon } from "./Icon";

/** The button grid, shared by the editor and the phone. */
export function Grid<B extends Cell>(props: {
  rows: number;
  cols: number;
  buttons: B[];
  renderCell: (row: number, col: number, button: B | undefined) => ReactNode;
  className?: string;
}) {
  const cells = [];
  for (let r = 0; r < props.rows; r++) {
    for (let c = 0; c < props.cols; c++) {
      cells.push(<div key={`${r}-${c}`} className="min-h-0 min-w-0">{props.renderCell(r, c, buttonAt(props.buttons, r, c))}</div>);
    }
  }
  return (
    <div
      className={`grid gap-2 ${props.className ?? ""}`}
      style={{
        gridTemplateColumns: `repeat(${props.cols}, minmax(0, 1fr))`,
        gridTemplateRows: `repeat(${props.rows}, minmax(0, 1fr))`,
      }}
    >
      {cells}
    </div>
  );
}

/** Icon + label on the button's colour. */
export function Face({ b, small }: { b: Cell; small?: boolean }) {
  return (
    <span
      className="flex h-full w-full flex-col items-center justify-center gap-1 overflow-hidden rounded-2xl p-1 text-white shadow-inner"
      style={{ backgroundColor: b.color }}
    >
      <Icon name={b.icon} className={small ? "h-6 w-6" : "h-9 w-9"} />
      <span className={`w-full truncate text-center font-medium ${small ? "text-xs" : "text-sm"}`}>{b.label}</span>
    </span>
  );
}
