import { invoke } from "@tauri-apps/api/core";
import type { Action, Page } from "../shared/types";

export interface Config {
  version: number;
  port: number;
  pages: Page[];
  settings: { autostart: boolean; autoUpdate: boolean };
}

export interface AppInfo {
  demo: boolean;
  view: string;
  version: string;
  os: string;
  update: string | null;
}

export interface Connection {
  port: number;
  addresses: { ip: string; interface: string; virtual: boolean }[];
  urls: string[];
  qr: string;
  code: string;
  codeRegenerated: boolean;
  devices: { id: string; device: string; lastSeen: number }[];
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getConfig: () => invoke<Config>("get_config"),
  savePages: (pages: Page[]) => invoke<void>("save_pages", { pages }),
  connection: () => invoke<Connection>("connection"),
  newCode: () => invoke<void>("new_code"),
  revokeDevice: (id: string) => invoke<void>("revoke_device", { id }),
  setPort: (port: number) => invoke<number>("set_port", { port }),
  setAutostart: (on: boolean) => invoke<void>("set_autostart", { on }),
  setAutoUpdate: (on: boolean) => invoke<void>("set_auto_update", { on }),
  checkUpdate: () => invoke<string>("check_update"),
  openRelease: () => invoke<void>("open_release"),
  testAction: (action: Action) => invoke<void>("test_action", { action }),
  availability: () => invoke<Record<string, string>>("availability"),
  exportConfig: () => invoke<boolean>("export_config"),
  importConfig: () => invoke<Config | null>("import_config"),
  ready: () => invoke<void>("ready"),
};

/** Key of `availability()` for an action. */
export function availabilityKey(a: Action): string {
  return a.type === "window" ? `window.${a.op}` : a.type;
}
