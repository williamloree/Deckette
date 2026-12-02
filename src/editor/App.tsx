import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ArrowDown, ArrowUp, Copy, Plus, Trash2 } from "lucide-react";
import { Face, Grid } from "../shared/Grid";
import { moveButton, resizePage } from "../shared/cells";
import type { Button, Page } from "../shared/types";
import { api, type AppInfo, type Config, type Connection } from "./api";
import { ButtonPanel } from "./ButtonPanel";
import { ConnectionView } from "./ConnectionView";
import { addPage, deletePage, movePage, newButton, removeButton, setButton, updatePage } from "./pages";

type Tab = "pupitre" | "connexion" | "reglages";

const message = (e: unknown) => (typeof e === "string" ? e : String(e));

export function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [config, setConfig] = useState<Config | null>(null);
  const [conn, setConn] = useState<Connection | null>(null);
  const [unavailable, setUnavailable] = useState<Record<string, string>>({});
  const [tab, setTab] = useState<Tab>("pupitre");
  const [pageId, setPageId] = useState("");
  const [buttonId, setButtonId] = useState<string | null>(null);
  const [notice, setNotice] = useState<{ ok: boolean; text: string } | null>(null);
  const [saveError, setSaveError] = useState("");
  const saveTimer = useRef<number | undefined>(undefined);

  const refreshConn = useCallback(() => {
    api.connection().then(setConn, (e) => setNotice({ ok: false, text: message(e) }));
  }, []);

  useEffect(() => {
    void (async () => {
      const [i, c, a] = await Promise.all([api.appInfo(), api.getConfig(), api.availability()]);
      setInfo(i);
      setConfig(c);
      setUnavailable(a);
      setPageId(c.pages[0].id);
      if (i.view === "connexion" || i.view === "reglages") setTab(i.view);
      if (i.demo) setButtonId(c.pages[0].buttons[1]?.id ?? null);
      setConn(await api.connection());
      requestAnimationFrame(() => void api.ready());
    })().catch((e) => setNotice({ ok: false, text: message(e) }));
    const offs = [
      listen("sessions-changed", refreshConn),
      listen<string>("update-available", (e) => setInfo((i) => (i ? { ...i, update: e.payload } : i))),
    ];
    return () => offs.forEach((p) => void p.then((off) => off()));
  }, [refreshConn]);

  useEffect(() => {
    if (!notice) return;
    const t = window.setTimeout(() => setNotice(null), 4000);
    return () => window.clearTimeout(t);
  }, [notice]);

  function changePages(pages: Page[]) {
    setConfig((c) => (c ? { ...c, pages } : c));
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      api.savePages(pages).then(
        () => setSaveError(""),
        (e) => setSaveError(message(e)),
      );
    }, 300);
  }

  if (!config || !info) {
    return <p className="p-8 text-slate-400">{notice?.text ?? "Chargement…"}</p>;
  }
  const pages = config.pages;
  const page = pages.find((p) => p.id === pageId) ?? pages[0];
  const selected = page.buttons.find((b) => b.id === buttonId);
  const setPage = (p: Page) => changePages(updatePage(pages, p));
  const tryResize = (rows: number, cols: number) => {
    const r = resizePage(page, rows, cols);
    if (typeof r === "string") setNotice({ ok: false, text: r });
    else setPage(r);
  };

  return (
    <div className="flex h-full flex-col">
      <header className="flex items-center gap-6 border-b border-slate-800 px-6 py-3">
        <h1 className="text-xl font-bold">Deckette</h1>
        {info.demo && <span className="rounded bg-amber-600 px-2 text-sm">démo</span>}
        {conn && (
          <>
            <div className="flex items-center gap-2">
              <span className="font-mono text-2xl text-emerald-400">{conn.urls[0]}</span>
              <button aria-label="Copier l'adresse" title="Copier" onClick={() => void navigator.clipboard.writeText(conn.urls[0])} className="rounded p-1 hover:bg-slate-800">
                <Copy className="h-5 w-5" />
              </button>
            </div>
            <div className="flex items-center gap-2">
              <span className="text-sm text-slate-400">Code</span>
              <span className="font-mono text-2xl tracking-[0.25em]">{conn.code}</span>
            </div>
          </>
        )}
        <nav className="ml-auto flex gap-1">
          {(
            [
              ["pupitre", "Pupitre"],
              ["connexion", "Connexion"],
              ["reglages", "Réglages"],
            ] as [Tab, string][]
          ).map(([t, name]) => (
            <button key={t} onClick={() => setTab(t)} className={`rounded-lg px-3 py-1.5 ${tab === t ? "bg-slate-700" : "hover:bg-slate-800"}`}>
              {name}
            </button>
          ))}
        </nav>
      </header>
      {conn?.locked && (
        <div className="bg-red-700 px-6 py-2 text-sm">
          Trop d'essais de code depuis le réseau : le code a été changé et les nouvelles connexions sont bloquées (les téléphones déjà connectés continuent). Seul « Nouveau code » (onglet Connexion) lève le blocage.
        </div>
      )}
      {info.update && (
        <div className="flex items-center gap-3 bg-emerald-800 px-6 py-2 text-sm">
          Nouvelle version {info.update} disponible.
          <button onClick={() => void api.openRelease()} className="underline">
            Télécharger
          </button>
        </div>
      )}

      {tab === "pupitre" && (
        <main className="flex min-h-0 flex-1">
          <aside className="flex w-60 shrink-0 flex-col gap-2 overflow-y-auto border-r border-slate-800 p-3">
            <h2 className="px-1 text-sm uppercase text-slate-400">Pages</h2>
            {pages.map((p, i) => (
              <div key={p.id} className={`group flex items-center gap-1 rounded-lg ${p.id === page.id ? "bg-slate-800" : "hover:bg-slate-900"}`}>
                <input
                  value={p.name}
                  maxLength={40}
                  aria-label="Nom de la page"
                  onFocus={() => {
                    setPageId(p.id);
                    setButtonId(null);
                  }}
                  onChange={(e) => changePages(updatePage(pages, { ...p, name: e.target.value }))}
                  className="min-w-0 flex-1 bg-transparent px-2 py-1.5 outline-none"
                />
                <button aria-label="Monter" onClick={() => changePages(movePage(pages, i, -1))} className="p-1 opacity-50 hover:opacity-100">
                  <ArrowUp className="h-4 w-4" />
                </button>
                <button aria-label="Descendre" onClick={() => changePages(movePage(pages, i, 1))} className="p-1 opacity-50 hover:opacity-100">
                  <ArrowDown className="h-4 w-4" />
                </button>
                <button
                  aria-label="Supprimer la page"
                  onClick={() => {
                    const r = deletePage(pages, p.id);
                    if (typeof r === "string") return setNotice({ ok: false, text: r });
                    changePages(r);
                    if (p.id === page.id) setPageId(r[0].id);
                  }}
                  className="p-1 text-red-400 opacity-50 hover:opacity-100"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            ))}
            <button
              onClick={() => {
                const next = addPage(pages);
                changePages(next);
                setPageId(next[next.length - 1].id);
                setButtonId(null);
              }}
              className="flex items-center gap-2 rounded-lg px-2 py-1.5 text-emerald-400 hover:bg-slate-900"
            >
              <Plus className="h-4 w-4" /> Ajouter une page
            </button>
            <div className="mt-4 flex items-center gap-2 px-1 text-sm text-slate-300">
              Grille
              <input type="number" min={1} max={10} value={page.rows} aria-label="Lignes" onChange={(e) => tryResize(Number(e.target.value), page.cols)} className="w-14 rounded bg-slate-800 px-2 py-1" />×
              <input type="number" min={1} max={10} value={page.cols} aria-label="Colonnes" onChange={(e) => tryResize(page.rows, Number(e.target.value))} className="w-14 rounded bg-slate-800 px-2 py-1" />
            </div>
            <div className="mt-auto flex flex-col gap-2 pt-4">
              <button
                onClick={() =>
                  api.exportConfig().then(
                    (ok) => ok && setNotice({ ok: true, text: "Config exportée" }),
                    (e) => setNotice({ ok: false, text: message(e) }),
                  )
                }
                className="rounded-lg bg-slate-800 py-2 hover:bg-slate-700"
              >
                Exporter…
              </button>
              <button
                onClick={() =>
                  api.importConfig().then(
                    (c) => {
                      if (!c) return;
                      setConfig(c);
                      setPageId(c.pages[0].id);
                      setButtonId(null);
                      setNotice({ ok: true, text: "Config importée (l'ancienne est gardée en config.json.bak)" });
                    },
                    (e) => setNotice({ ok: false, text: `Import refusé : ${message(e)}` }),
                  )
                }
                className="rounded-lg bg-slate-800 py-2 hover:bg-slate-700"
              >
                Importer…
              </button>
            </div>
          </aside>

          <section className="flex min-w-0 flex-1 flex-col gap-2 p-6">
            <p className="text-sm text-slate-400">Clique une case pour ajouter ou modifier un bouton ; glisse un bouton pour le déplacer.</p>
            {saveError && <p className="text-sm text-amber-400">Non enregistré : {saveError}</p>}
            <Grid
              rows={page.rows}
              cols={page.cols}
              buttons={page.buttons}
              className="mx-auto aspect-square max-h-full w-full max-w-2xl"
              renderCell={(row, col, b) => (
                <div
                  className={`h-full w-full rounded-2xl ${b && b.id === buttonId ? "ring-4 ring-white" : ""}`}
                  onDragOver={(e) => e.preventDefault()}
                  onDrop={(e) => {
                    e.preventDefault();
                    const id = e.dataTransfer.getData("text/plain");
                    if (id) setPage(moveButton(page, id, row, col));
                  }}
                >
                  {b ? (
                    <button draggable onDragStart={(e) => e.dataTransfer.setData("text/plain", b.id)} onClick={() => setButtonId(b.id)} className="h-full w-full cursor-grab">
                      <Face b={b} />
                    </button>
                  ) : (
                    <button
                      aria-label={`Ajouter un bouton ligne ${row + 1}, colonne ${col + 1}`}
                      onClick={() => {
                        const nb = newButton(row, col);
                        setPage(setButton(page, nb));
                        setButtonId(nb.id);
                      }}
                      className="flex h-full w-full items-center justify-center rounded-2xl border-2 border-dashed border-slate-800 text-slate-700 hover:border-slate-600 hover:text-slate-500"
                    >
                      <Plus className="h-8 w-8" />
                    </button>
                  )}
                </div>
              )}
            />
          </section>

          {selected && (
            <ButtonPanel
              key={selected.id}
              button={selected}
              pages={pages}
              unavailable={unavailable}
              onChange={(b: Button) => setPage(setButton(page, b))}
              onDelete={() => {
                setPage(removeButton(page, selected.id));
                setButtonId(null);
              }}
              onTest={() =>
                api.testAction(selected.action).then(
                  () => setNotice({ ok: true, text: "Action exécutée" }),
                  (e) => setNotice({ ok: false, text: message(e) }),
                )
              }
            />
          )}
        </main>
      )}

      {tab === "connexion" && conn && (
        <ConnectionView
          conn={conn}
          os={info.os}
          onNewCode={() => void api.newCode().then(refreshConn)}
          onRevoke={(id) => void api.revokeDevice(id).then(refreshConn)}
        />
      )}

      {tab === "reglages" && conn && (
        <Settings
          config={config}
          info={info}
          port={conn.port}
          onPort={(asked, actual) => {
            setConfig({ ...config, port: asked });
            refreshConn();
            setNotice({ ok: true, text: actual === asked ? `Serveur sur le port ${actual}` : `Port ${asked} pris : serveur sur ${actual}` });
          }}
          onSettings={(settings) => setConfig({ ...config, settings })}
          onNotice={setNotice}
        />
      )}

      {notice && (
        <div role="status" className={`fixed bottom-4 left-1/2 -translate-x-1/2 rounded-lg px-4 py-2 shadow-lg ${notice.ok ? "bg-emerald-700" : "bg-red-700"}`}>
          {notice.text}
        </div>
      )}
    </div>
  );
}

function Settings(props: {
  config: Config;
  info: AppInfo;
  port: number;
  onPort: (asked: number, actual: number) => void;
  onSettings: (s: Config["settings"]) => void;
  onNotice: (n: { ok: boolean; text: string }) => void;
}) {
  const [port, setPort] = useState(String(props.config.port));
  const { settings } = props.config;
  const fail = (e: unknown) => props.onNotice({ ok: false, text: message(e) });
  return (
    <div className="flex max-w-xl flex-col gap-6 p-6">
      <section className="flex flex-col gap-2">
        <h2 className="text-lg font-semibold">Port</h2>
        <div className="flex items-center gap-2">
          <input type="number" min={1024} max={65535} value={port} onChange={(e) => setPort(e.target.value)} className="w-32 rounded-lg bg-slate-800 px-3 py-2" />
          <button
            onClick={() => {
              const p = Number(port);
              api.setPort(p).then((actual) => props.onPort(p, actual), fail);
            }}
            className="rounded-lg bg-emerald-600 px-3 py-2"
          >
            Appliquer
          </button>
          <span className="text-sm text-slate-400">en service : {props.port}</span>
        </div>
        <p className="text-sm text-slate-400">Si le port est pris, Deckette essaie les 10 suivants. Le serveur redémarre sans relancer l'appli.</p>
      </section>
      <label className="flex items-center gap-3">
        <input
          type="checkbox"
          checked={settings.autostart}
          onChange={(e) => {
            const on = e.target.checked;
            api.setAutostart(on).then(() => props.onSettings({ ...settings, autostart: on }), fail);
          }}
          className="h-5 w-5 accent-emerald-500"
        />
        Démarrer avec le système (dans la zone de notification)
      </label>
      <label className="flex items-center gap-3">
        <input
          type="checkbox"
          checked={settings.autoUpdate}
          onChange={(e) => {
            const on = e.target.checked;
            api.setAutoUpdate(on).then(() => props.onSettings({ ...settings, autoUpdate: on }), fail);
          }}
          className="h-5 w-5 accent-emerald-500"
        />
        {props.info.os === "windows" ? "Mise à jour automatique" : "Prévenir quand une nouvelle version sort"}
      </label>
      <section className="flex items-center gap-3">
        <span>Version {props.info.version}</span>
        <button onClick={() => api.checkUpdate().then((t) => props.onNotice({ ok: true, text: t }), fail)} className="rounded-lg bg-slate-800 px-3 py-2 hover:bg-slate-700">
          Vérifier maintenant
        </button>
      </section>
    </div>
  );
}
