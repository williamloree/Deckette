import { useMemo, useState } from "react";
import { Icon, iconNames } from "../shared/Icon";
import type { Action, Button, Page } from "../shared/types";
import { availabilityKey } from "./api";
import { defaultAction, joinArgs, splitArgs } from "./pages";

const TYPES: [Action["type"], string][] = [
  ["volume", "Son : volume"],
  ["media", "Son : médias"],
  ["launch", "Lancer une appli"],
  ["open", "Ouvrir fichier, dossier, URL"],
  ["keys", "Clavier : raccourci"],
  ["text", "Clavier : taper un texte"],
  ["dictation", "Dictée depuis le téléphone"],
  ["command", "Commande"],
  ["window", "Fenêtres"],
  ["lock", "Verrouiller la session"],
  ["page", "Aller à une page"],
];

const COLORS = ["#22c55e", "#0ea5e9", "#6366f1", "#a855f7", "#ef4444", "#f97316", "#eab308", "#14b8a6", "#64748b", "#f43f5e"];

const field = "w-full rounded-lg bg-slate-800 px-3 py-2 outline-none focus:ring-2 focus:ring-emerald-500";

function Label({ text, children }: { text: string; children: React.ReactNode }) {
  return (
    <label className="flex flex-col gap-1 text-sm text-slate-300">
      {text}
      {children}
    </label>
  );
}

function ActionFields({ a, set, pages }: { a: Action; set: (a: Action) => void; pages: Page[] }) {
  switch (a.type) {
    case "volume":
      return (
        <>
          <Label text="Opération">
            <select className={field} value={a.op} onChange={(e) => set({ ...a, op: e.target.value as typeof a.op })}>
              <option value="up">Monter</option>
              <option value="down">Baisser</option>
              <option value="set">Régler à N %</option>
              <option value="mute">Muet (bascule)</option>
            </select>
          </Label>
          {a.op !== "mute" && (
            <Label text={a.op === "set" ? "Niveau (%)" : "Pas (%)"}>
              <input type="number" min={0} max={100} className={field} value={a.value} onChange={(e) => set({ ...a, value: Math.max(0, Math.min(100, Number(e.target.value))) })} />
            </Label>
          )}
        </>
      );
    case "media":
      return (
        <Label text="Touche">
          <select className={field} value={a.key} onChange={(e) => set({ ...a, key: e.target.value as typeof a.key })}>
            <option value="playPause">Lecture / pause</option>
            <option value="next">Suivant</option>
            <option value="previous">Précédent</option>
          </select>
        </Label>
      );
    case "launch":
      return (
        <>
          <Label text="Appli ou exécutable (chemin)">
            <input className={field} value={a.path} placeholder="C:\Program Files\obs-studio\bin\64bit\obs64.exe" onChange={(e) => set({ ...a, path: e.target.value })} />
          </Label>
          <Label text="Arguments">
            <input className={field} defaultValue={joinArgs(a.args)} placeholder='--minimize-to-tray "un fichier"' onChange={(e) => set({ ...a, args: splitArgs(e.target.value) })} />
          </Label>
        </>
      );
    case "open":
      return (
        <Label text="Fichier, dossier ou URL">
          <input className={field} value={a.target} placeholder="https://… ou C:\Users\…" onChange={(e) => set({ ...a, target: e.target.value })} />
        </Label>
      );
    case "keys":
      return (
        <Label text="Combinaison (ex. Ctrl+Shift+M, Win+D, Alt+F4)">
          <input className={field} value={a.combo} onChange={(e) => set({ ...a, combo: e.target.value })} />
        </Label>
      );
    case "text":
      return (
        <Label text="Texte à taper">
          <textarea className={field} rows={3} value={a.text} onChange={(e) => set({ ...a, text: e.target.value })} />
        </Label>
      );
    case "dictation":
      return (
        <>
          <p className="text-sm text-slate-400">
            Sur le téléphone, ce bouton ouvre une zone de texte : dicte avec le micro du clavier, puis Envoyer. Le texte est tapé dans la fenêtre active du PC (2 000 caractères au plus).
          </p>
          <label className="flex items-center gap-2 text-sm text-slate-300">
            <input type="checkbox" checked={a.enter} onChange={(e) => set({ ...a, enter: e.target.checked })} className="h-4 w-4 accent-emerald-500" />
            Appuyer sur Entrée après l'envoi
          </label>
        </>
      );
    case "command":
      return (
        <Label text="Commande (avec tes droits, 30 s au plus, code ≠ 0 = échec)">
          <textarea className={`${field} font-mono`} rows={3} value={a.command} onChange={(e) => set({ ...a, command: e.target.value })} />
        </Label>
      );
    case "window":
      return (
        <>
          <Label text="Opération">
            <select className={field} value={a.op} onChange={(e) => set({ ...a, op: e.target.value as typeof a.op })}>
              <option value="minimize">Réduire la fenêtre active</option>
              <option value="maximize">Agrandir la fenêtre active</option>
              <option value="close">Fermer la fenêtre active</option>
              <option value="focus">Mettre une appli au premier plan</option>
              <option value="showDesktop">Afficher le bureau</option>
            </select>
          </Label>
          {a.op === "focus" && (
            <Label text="Nom du processus (ex. firefox, discord.exe)">
              <input className={field} value={a.process} onChange={(e) => set({ ...a, process: e.target.value })} />
            </Label>
          )}
        </>
      );
    case "lock":
      return null;
    case "page":
      return (
        <Label text="Page">
          <select className={field} value={a.page} onChange={(e) => set({ ...a, page: e.target.value })}>
            {pages.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </Label>
      );
  }
}

export function ButtonPanel(props: {
  button: Button;
  pages: Page[];
  unavailable: Record<string, string>;
  onChange: (b: Button) => void;
  onDelete: () => void;
  onTest: () => void;
}) {
  const { button: b, onChange } = props;
  const [query, setQuery] = useState("");
  const icons = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (q ? iconNames.filter((n) => n.toLowerCase().includes(q)) : iconNames).slice(0, 48);
  }, [query]);
  const why = props.unavailable[availabilityKey(b.action)];

  return (
    <aside className="flex w-80 shrink-0 flex-col gap-4 overflow-y-auto border-l border-slate-800 p-4">
      <h2 className="text-lg font-semibold">Bouton</h2>
      <Label text="Libellé">
        <input className={field} maxLength={40} value={b.label} onChange={(e) => onChange({ ...b, label: e.target.value })} />
      </Label>
      <div className="flex flex-col gap-1 text-sm text-slate-300">
        Couleur
        <div className="flex flex-wrap items-center gap-2">
          {COLORS.map((c) => (
            <button key={c} aria-label={c} onClick={() => onChange({ ...b, color: c })} className={`h-7 w-7 rounded-full ${b.color === c ? "ring-2 ring-white" : ""}`} style={{ backgroundColor: c }} />
          ))}
          <input type="color" aria-label="Autre couleur" value={b.color} onChange={(e) => onChange({ ...b, color: e.target.value })} className="h-7 w-9 bg-transparent" />
        </div>
      </div>
      <div className="flex flex-col gap-2 text-sm text-slate-300">
        Icône
        <input className={field} placeholder="Rechercher (play, volume, mic…)" value={query} onChange={(e) => setQuery(e.target.value)} />
        <div className="grid grid-cols-8 gap-1">
          {icons.map((n) => (
            <button key={n} title={n} onClick={() => onChange({ ...b, icon: n })} className={`rounded p-1 hover:bg-slate-700 ${b.icon === n ? "bg-emerald-700" : ""}`}>
              <Icon name={n} className="h-5 w-5" />
            </button>
          ))}
        </div>
      </div>
      <Label text="Action">
        <select
          className={field}
          value={b.action.type}
          onChange={(e) => {
            const type = e.target.value as Action["type"];
            onChange({ ...b, ...(type === "dictation" ? { icon: "Mic" } : {}), action: defaultAction(type, props.pages[0].id) });
          }}
        >
          {TYPES.map(([t, name]) => (
            <option key={t} value={t} disabled={!!props.unavailable[t]}>
              {name}
              {props.unavailable[t] ? ` (${props.unavailable[t]})` : ""}
            </option>
          ))}
        </select>
      </Label>
      <ActionFields a={b.action} pages={props.pages} set={(action) => onChange({ ...b, action })} />
      {why && <p className="text-sm text-amber-400">{why}</p>}
      <div className="mt-auto flex gap-2">
        <button onClick={props.onTest} disabled={!!why} className="flex-1 rounded-lg bg-emerald-600 py-2 font-medium disabled:opacity-40">
          Tester
        </button>
        <button onClick={props.onDelete} className="rounded-lg bg-slate-800 px-3 py-2 text-red-400 hover:bg-slate-700">
          Supprimer
        </button>
      </div>
    </aside>
  );
}
