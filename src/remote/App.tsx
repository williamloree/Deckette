import { useCallback, useEffect, useRef, useState } from "react";
import { Volume2, VolumeX, WifiOff } from "lucide-react";
import { Face, Grid } from "../shared/Grid";
import { backoff, swipe } from "../shared/cells";
import type { Page, PhoneButton, Volume } from "../shared/types";

type Flash = { id: string; ok: boolean };

async function post(url: string, body?: unknown): Promise<Response> {
  return fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
}

function Login({ onDone }: { onDone: () => void }) {
  const [code, setCode] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      const r = await post("/api/login", { code });
      if (r.ok) return onDone();
      setError(((await r.json()) as { error?: string }).error ?? "Erreur");
      setCode("");
    } catch {
      setError("PC injoignable");
    } finally {
      setBusy(false);
    }
  }
  return (
    <form onSubmit={submit} className="mx-auto flex h-full max-w-xs flex-col justify-center gap-4 p-6">
      <h1 className="text-center text-2xl font-semibold">Deckette</h1>
      <label className="text-center text-slate-300" htmlFor="code">
        Code d'accès affiché sur le PC
      </label>
      <input
        id="code"
        inputMode="numeric"
        autoComplete="one-time-code"
        pattern="[0-9]{5}"
        maxLength={5}
        value={code}
        onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))}
        className="rounded-xl bg-slate-800 p-4 text-center text-3xl tracking-[0.5em] outline-none focus:ring-2 focus:ring-emerald-500"
        autoFocus
      />
      <button
        disabled={busy || code.length !== 5}
        className="rounded-xl bg-emerald-600 p-4 text-lg font-semibold disabled:opacity-40"
      >
        Se connecter
      </button>
      <p role="alert" className="min-h-6 text-center text-red-400">
        {error}
      </p>
    </form>
  );
}

export function App() {
  const [pages, setPages] = useState<Page<PhoneButton>[] | null>(null);
  const [needLogin, setNeedLogin] = useState(false);
  const [index, setIndex] = useState(0);
  const [volume, setVolume] = useState<Volume | null>(null);
  const [online, setOnline] = useState(true);
  const [flash, setFlash] = useState<Flash | null>(null);
  const [message, setMessage] = useState("");
  const dragging = useRef(false);
  const touchX = useRef<number | null>(null);
  const [failures, setFailures] = useState(0);
  const [dictating, setDictating] = useState<PhoneButton | null>(null);
  const [dictText, setDictText] = useState("");
  const dictRef = useRef<HTMLTextAreaElement>(null);

  const load = useCallback(async () => {
    try {
      const r = await fetch("/api/state");
      if (r.status === 401) return setNeedLogin(true);
      const s = (await r.json()) as { pages: Page<PhoneButton>[]; volume: Volume | null };
      setNeedLogin(false);
      setOnline(true);
      setPages(s.pages);
      if (s.volume) setVolume(s.volume);
      setIndex((i) => Math.min(i, s.pages.length - 1));
    } catch {
      setOnline(false);
      setFailures((n) => n + 1);
    }
  }, []);

  // First load, then a new try every 2 s while the PC cannot be reached.
  useEffect(() => {
    const t = window.setTimeout(() => void load(), failures === 0 ? 0 : 2000);
    return () => window.clearTimeout(t);
  }, [failures, load]);

  const connected = !needLogin && pages !== null;

  // Live volume, config changes and logout; reconnects on its own.
  useEffect(() => {
    if (!connected) return;
    let ws: WebSocket | null = null;
    let attempt = 0;
    let timer: number | undefined;
    let stopped = false;
    const connect = () => {
      if (stopped || ws) return;
      ws = new WebSocket(`ws://${location.host}/ws`);
      ws.onopen = () => {
        if (attempt > 0) void load();
        attempt = 0;
        setOnline(true);
      };
      ws.onmessage = (e) => {
        const m = JSON.parse(e.data as string) as { type: string; level?: number; muted?: boolean };
        if (m.type === "volume" && !dragging.current) setVolume({ level: m.level ?? 0, muted: !!m.muted });
        if (m.type === "config") void load();
        if (m.type === "logout") setNeedLogin(true);
      };
      ws.onclose = () => {
        ws = null;
        if (stopped) return;
        setOnline(false);
        timer = window.setTimeout(connect, backoff(attempt++));
      };
    };
    // iOS drops the socket in the background: reconnect as soon as we are visible again.
    const onVisible = () => {
      if (document.visibilityState === "visible" && !ws) {
        window.clearTimeout(timer);
        attempt = 1;
        connect();
      }
    };
    connect();
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      stopped = true;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisible);
      ws?.close();
    };
  }, [connected, load]);

  async function press(b: PhoneButton) {
    if (b.page && pages) {
      const i = pages.findIndex((p) => p.id === b.page);
      if (i >= 0) setIndex(i);
    }
    if (b.dictation) {
      setDictText("");
      setDictating(b);
      // iOS opens the keyboard only for a focus made inside the tap itself.
      dictRef.current?.focus();
      return;
    }
    await send(b.id, `/api/press/${encodeURIComponent(b.id)}`);
  }

  /** Runs a button on the PC and flashes it green or red. */
  async function send(id: string, url: string, body?: unknown) {
    try {
      const r = await post(url, body);
      if (r.status === 401) return setNeedLogin(true);
      const res = (await r.json()) as { ok?: boolean; error?: string };
      setFlash({ id, ok: !!res.ok });
      setMessage(res.ok ? "" : (res.error ?? "Échec"));
    } catch {
      setFlash({ id, ok: false });
      setMessage("PC injoignable");
    }
    window.setTimeout(() => setFlash((f) => (f?.id === id ? null : f)), 600);
  }

  function closeDictation() {
    dictRef.current?.blur();
    setDictating(null);
    setDictText("");
  }

  function sendDictation() {
    if (!dictating) return;
    const { id } = dictating;
    const text = dictText;
    closeDictation();
    void send(id, `/api/dictate/${encodeURIComponent(id)}`, { text });
  }

  async function sendVolume(v: Partial<Volume>) {
    try {
      const res = (await (await post("/api/volume", v)).json()) as { ok?: boolean; error?: string };
      if (!res.ok) setMessage(res.error ?? "Volume indisponible");
    } catch {
      setMessage("PC injoignable");
    }
  }

  if (needLogin) return <Login onDone={() => void load()} />;
  if (!pages) {
    return <p className="p-8 text-center text-slate-400">{online ? "Chargement…" : "PC injoignable, nouvel essai…"}</p>;
  }
  const page = pages[index];

  return (
    <>
    <div
      className="flex h-full touch-manipulation select-none flex-col gap-3 overflow-hidden p-3"
      style={{
        paddingTop: "max(0.75rem, env(safe-area-inset-top))",
        paddingBottom: "max(0.75rem, env(safe-area-inset-bottom))",
      }}
    >
      {!online && (
        <div role="status" className="flex items-center justify-center gap-2 rounded-xl bg-amber-600 p-2 text-sm font-medium">
          <WifiOff className="h-4 w-4" /> Déconnecté, reconnexion…
        </div>
      )}
      {volume && (
        <div className="flex items-center gap-3 rounded-2xl bg-slate-900 p-3">
          <button
            aria-label={volume.muted ? "Réactiver le son" : "Couper le son"}
            onClick={() => {
              setVolume({ ...volume, muted: !volume.muted });
              void sendVolume({ muted: !volume.muted });
            }}
            className={`rounded-xl p-2 ${volume.muted ? "bg-red-600" : "bg-slate-800"}`}
          >
            {volume.muted ? <VolumeX className="h-6 w-6" /> : <Volume2 className="h-6 w-6" />}
          </button>
          <input
            type="range"
            min={0}
            max={100}
            value={volume.level}
            aria-label="Volume"
            onPointerDown={() => (dragging.current = true)}
            onPointerUp={() => (dragging.current = false)}
            onPointerCancel={() => (dragging.current = false)}
            onChange={(e) => {
              const level = Number(e.target.value);
              setVolume({ ...volume, level });
              void sendVolume({ level });
            }}
            className="h-2 flex-1 accent-emerald-500"
          />
          <span className="w-10 text-right tabular-nums">{volume.level}</span>
        </div>
      )}
      <div
        className="min-h-0 flex-1"
        onTouchStart={(e) => (touchX.current = e.touches[0].clientX)}
        onTouchEnd={(e) => {
          const start = touchX.current;
          touchX.current = null;
          if (start !== null) setIndex((i) => swipe(i, pages.length, e.changedTouches[0].clientX - start));
        }}
      >
        <Grid
          rows={page.rows}
          cols={page.cols}
          buttons={page.buttons}
          className="h-full"
          renderCell={(_r: number, _c: number, b: PhoneButton | undefined) =>
            b ? (
              <button
                onClick={() => void press(b)}
                className={`h-full w-full rounded-2xl transition active:scale-95 ${
                  flash && flash.id === b.id ? (flash.ok ? "ring-4 ring-emerald-400" : "ring-4 ring-red-500") : ""
                }`}
              >
                <Face b={b} />
              </button>
            ) : (
              <div className="h-full w-full rounded-2xl bg-slate-900/40" />
            )
          }
        />
      </div>
      <p role="alert" className="min-h-5 text-center text-sm text-red-400">
        {message}
      </p>
      {pages.length > 1 && (
        <nav className="flex gap-2 overflow-x-auto">
          {pages.map((p, i) => (
            <button
              key={p.id}
              onClick={() => setIndex(i)}
              className={`flex-1 whitespace-nowrap rounded-xl px-3 py-2 text-sm ${i === index ? "bg-emerald-600" : "bg-slate-800"}`}
            >
              {p.name}
            </button>
          ))}
        </nav>
      )}
    </div>
    {/* Always mounted (only hidden), so the tap can focus the field and open the keyboard. */}
    <div
      aria-hidden={!dictating}
      className={`fixed inset-0 z-10 flex flex-col gap-3 bg-slate-950 p-4 transition-opacity ${dictating ? "opacity-100" : "pointer-events-none opacity-0"}`}
      style={{ paddingTop: "max(1rem, env(safe-area-inset-top))" }}
    >
      <h2 className="text-lg font-semibold">{dictating?.label ?? "Dictée"}</h2>
      <textarea
        ref={dictRef}
        value={dictText}
        maxLength={2000}
        tabIndex={dictating ? 0 : -1}
        onChange={(e) => setDictText(e.target.value)}
        placeholder="Touche 🎤 sur ton clavier pour dicter"
        className="min-h-0 flex-1 rounded-xl bg-slate-800 p-3 text-base outline-none focus:ring-2 focus:ring-emerald-500"
      />
      <p className="text-sm text-slate-400">Touche 🎤 sur ton clavier pour dicter, puis Envoyer : le texte est tapé sur le PC.</p>
      <div className="flex gap-3">
        <button onClick={closeDictation} tabIndex={dictating ? 0 : -1} className="flex-1 rounded-xl bg-slate-800 p-4 text-lg">
          Annuler
        </button>
        <button
          onClick={sendDictation}
          disabled={!dictText.trim()}
          tabIndex={dictating ? 0 : -1}
          className="flex-1 rounded-xl bg-emerald-600 p-4 text-lg font-semibold disabled:opacity-40"
        >
          Envoyer
        </button>
      </div>
    </div>
    </>
  );
}
