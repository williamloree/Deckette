export type VolumeOp = "up" | "down" | "set" | "mute";
export type MediaKey = "playPause" | "next" | "previous";
export type WindowOp = "minimize" | "maximize" | "close" | "focus" | "showDesktop";

export type Action =
  | { type: "volume"; op: VolumeOp; value: number }
  | { type: "media"; key: MediaKey }
  | { type: "launch"; path: string; args: string[] }
  | { type: "open"; target: string }
  | { type: "keys"; combo: string }
  | { type: "text"; text: string }
  | { type: "dictation"; enter: boolean }
  | { type: "command"; command: string }
  | { type: "window"; op: WindowOp; process: string }
  | { type: "lock" }
  | { type: "page"; page: string };

export interface Cell {
  id: string;
  row: number;
  col: number;
  label: string;
  icon: string;
  color: string;
}

export interface Button extends Cell {
  action: Action;
}

export interface Page<B extends Cell = Button> {
  id: string;
  name: string;
  rows: number;
  cols: number;
  buttons: B[];
}

/** What the phone receives: no action details. */
export interface PhoneButton extends Cell {
  page?: string;
  dictation?: boolean;
}

export interface Volume {
  level: number;
  muted: boolean;
}
