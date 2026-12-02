import type { Connection } from "./api";

const FIREWALL: Record<string, string> = {
  windows:
    "Windows : au premier lancement, accepte l'invite du pare-feu en cochant « Réseaux privés ». Sinon : Pare-feu Windows Defender > Autoriser une application > Deckette > Privé.",
  macos: "macOS : accepte « Autoriser les connexions entrantes » à la première ouverture (Réglages Système > Réseau > Coupe-feu > Options).",
  linux: "Linux : si ufw est actif, autorise le port : sudo ufw allow <port>/tcp",
};

function copy(text: string) {
  void navigator.clipboard.writeText(text);
}

export function ConnectionView(props: {
  conn: Connection;
  os: string;
  onNewCode: () => void;
  onRevoke: (id: string) => void;
}) {
  const { conn } = props;
  return (
    <div className="grid grid-cols-[auto_1fr] gap-8 overflow-y-auto p-6">
      <div className="flex flex-col items-center gap-3">
        <img src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(conn.qr)}`} alt={`QR code de ${conn.urls[0]}`} className="h-56 w-56 rounded-xl bg-white p-2" />
        <p className="text-sm text-slate-400">Scanne avec l'appareil photo du téléphone</p>
      </div>
      <div className="flex flex-col gap-6">
        <section>
          <h2 className="mb-2 text-lg font-semibold">Adresses à taper sur le téléphone</h2>
          <ul className="flex flex-col gap-2">
            {conn.urls.map((u, i) => {
              const a = conn.addresses[i];
              return (
                <li key={u} className={`flex items-center gap-3 rounded-lg p-2 ${a?.virtual ? "bg-slate-900 text-slate-400" : "bg-slate-800"}`}>
                  <span className={`font-mono ${i === 0 ? "text-xl text-emerald-400" : ""}`}>{u}</span>
                  <span className="text-sm text-slate-400">{a?.interface}</span>
                  {a?.virtual && <span className="rounded bg-slate-700 px-2 text-xs">virtuelle</span>}
                  <button onClick={() => copy(u)} className="ml-auto rounded bg-slate-700 px-2 py-1 text-sm hover:bg-slate-600">
                    Copier
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
        <section>
          <h2 className="mb-2 text-lg font-semibold">Code d'accès</h2>
          <div className="flex items-center gap-4">
            <span className="font-mono text-4xl tracking-[0.3em]">{conn.code}</span>
            <button onClick={props.onNewCode} className="rounded-lg bg-slate-800 px-3 py-2 hover:bg-slate-700">
              Nouveau code
            </button>
          </div>
          <p className="mt-1 text-sm text-slate-400">« Nouveau code » déconnecte tous les téléphones.</p>
        </section>
        <section>
          <h2 className="mb-2 text-lg font-semibold">Appareils connectés</h2>
          {conn.devices.length === 0 && <p className="text-slate-400">Aucun pour l'instant.</p>}
          <ul className="flex flex-col gap-2">
            {conn.devices.map((d) => (
              <li key={d.id} className="flex items-center gap-3 rounded-lg bg-slate-800 p-2">
                <span>{d.device}</span>
                <span className="text-sm text-slate-400">dernière activité {new Date(d.lastSeen * 1000).toLocaleString("fr-FR")}</span>
                <button onClick={() => props.onRevoke(d.id)} className="ml-auto rounded bg-slate-700 px-2 py-1 text-sm text-red-300 hover:bg-slate-600">
                  Déconnecter
                </button>
              </li>
            ))}
          </ul>
        </section>
        <section className="rounded-lg border border-slate-800 p-3 text-sm text-slate-300">
          <h2 className="mb-1 font-semibold">Le téléphone n'arrive pas ? Vérifie le pare-feu</h2>
          <p>{(FIREWALL[props.os] ?? FIREWALL.linux).replace("<port>", String(conn.port))}</p>
          <p className="mt-1 text-slate-400">Le téléphone et le PC doivent être sur le même Wi-Fi. Une adresse « virtuelle » (WSL, VPN, Docker) ne marche en général pas depuis le téléphone.</p>
        </section>
      </div>
    </div>
  );
}
