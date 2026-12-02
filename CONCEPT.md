# Deckette – concept

> Écrit par A.Poc (`/projet`), validé par William le 2026-12-02. Source de vérité pour A.Dev et A.Github : ce qui n'est pas ici n'est pas à faire.

## Identité

| Champ | Valeur |
| --- | --- |
| Nom | `deckette` (affiché : Deckette) |
| Pitch | Ton téléphone devient un pupitre de boutons pour ton PC : son, applis, raccourcis, fenêtres, sur le Wi-Fi, sans appli à installer. |
| Type | `tauri` |
| Agent de dev | `dev-tauri` (**multiplateforme** ici : voir « Plateformes ») |
| Structure (MyLife) | freelance |
| Dossier | `D:\Projets\deckette` |
| Dépôt | `github.com/williamloree/deckette` (public, MIT) |
| Version de départ | 0.1.0 |
| Langue de l'interface | français |
| Plateforme | Windows 10/11, macOS (12+), Linux (X11 ; Wayland en mode dégradé) ; télécommande = navigateur du téléphone (iOS Safari, Android Chrome) |

## Pourquoi

- **Problème** : piloter son PC (volume, médias, lancer des applis, raccourcis, fenêtres) depuis le canapé ou à côté du clavier sans acheter un Stream Deck ni installer une appli mobile.
- **Pour qui** : public open source (streamers, devs, quiconque veut un pupitre) ; William en premier utilisateur. Chacun installe Deckette sur son PC et se connecte depuis son téléphone sur le même réseau.
- **Aujourd'hui sans l'outil** : Stream Deck (matériel payant), TouchPortal (appli mobile, version payante), ou rien.
- **Projets similaires** :
  - Macro Deck (C#/.NET, client web) : lourd, écosystème de plugins. Nous : un exe Rust de quelques Mo, rien à installer à côté.
  - TouchPortal : propriétaire, appli mobile obligatoire. Nous : une simple page web, gratuit, MIT.
  - TouchDeck (Node), webdeck (Python/Flask) : runtime à installer. Nous : binaire autonome avec installeur par OS.
  - OpenDeck (Rust) : cible le matériel Stream Deck. Nous : le téléphone directement.
  - MiniDeck, Deckify/RustStreamDeck : idée proche, jeunes. Nous : appairage par code + limite d'essais, éditeur de bureau soigné, état du volume en direct.

## Principes

- **Minimaliste** : seulement les ressources du PC. Aucun service extérieur contacté hors vérification de mise à jour (GitHub).
- **Le téléphone ne fait que cliquer** : il envoie un identifiant de bouton, jamais une action ni une commande. Le serveur retrouve l'action dans sa propre config. Toute création ou modification se fait dans l'éditeur du PC.

## MVP (version 0.1.0)

| # | Fonctionnalité | C'est fait quand… |
| --- | --- | --- |
| 1 | **Serveur LAN** : serveur HTTP + WebSocket embarqué (axum) sur `0.0.0.0:<port>`, port par défaut **4650** ; s'il est pris, essai de 4651…4660 et affichage du port réellement utilisé ; port modifiable dans l'éditeur (redémarrage du serveur sans relancer l'appli). | Lancé deux fois sur deux machines/ports occupés, l'appli écoute sur le port suivant libre et l'affiche ; changer le port dans l'éditeur rend la page joignable sur le nouveau port. |
| 2 | **Connexion affichée** : en tête de l'éditeur, en grand, l'adresse à taper (`http://192.168.x.x:4650`) pour **chaque** interface IPv4 privée active (Wi-Fi, Ethernet ; virtuelles type WSL/Hyper-V/Docker/VPN listées après, marquées « virtuelle ») ; bouton Copier ; QR code de l'adresse principale. | Sur un PC avec Wi-Fi + WSL, l'adresse Wi-Fi apparaît en premier ; scanner le QR ouvre la page sur le téléphone. |
| 3 | **Code d'accès à 5 chiffres** : généré au premier lancement (aléatoire cryptographique), affiché dans l'éditeur, bouton « Nouveau code » (déconnecte tous les téléphones). Le téléphone saisit le code une fois → jeton de session (cookie `HttpOnly`, `SameSite=Strict`, 30 jours) ; liste des appareils connectés dans l'éditeur (nom du navigateur, dernière activité) avec « Déconnecter ». **Limite d'essais** : 5 erreurs par IP → blocage 1 min, puis doublement à chaque nouvelle série (plafond 1 h) ; verrou global après 50 erreurs/heure toutes IP confondues : le code est régénéré, les nouvelles connexions sont refusées jusqu'à ce que l'utilisateur clique « Nouveau code » (pas de levée automatique, le verrou survit au redémarrage ; les téléphones déjà connectés continuent) ; alerte dans l'éditeur et notification système. | Mauvais code ×5 → 6ᵉ essai refusé avec « Réessaie dans 60 s » ; sans cookie valide, toute route d'action et le WebSocket répondent 401 ; « Nouveau code » invalide les sessions existantes. |
| 4 | **Grille sur le téléphone** : page web mobile (PWA ajoutable à l'écran d'accueil, plein écran, portrait), pages balayables/onglets, grille de la page (lignes × colonnes réglées dans l'éditeur), bouton = icône + libellé + couleur. Appui → flash vert (réussi) ou rouge + raison (échec). Bandeau « Déconnecté, reconnexion… » et reconnexion automatique. | Sur iPhone Safari et Android Chrome, la grille s'affiche sans zoom ni défilement horizontal ; un appui exécute l'action en < 150 ms sur le LAN ; couper le serveur affiche le bandeau, le relancer reconnecte seul. |
| 5 | **Volume en direct** : curseur de volume + bouton muet en haut de la grille, synchronisés en temps réel avec le volume système (WebSocket, poussé dès qu'il change sur le PC). | Changer le volume au clavier du PC fait bouger le curseur du téléphone en < 1 s ; bouger le curseur change le volume du PC. |
| 6 | **Actions** (chacune avec ses paramètres dans l'éditeur) : **Son/médias** (volume +/−/régler à N %, muet bascule, lecture/pause, suivant, précédent) · **Lancer/ouvrir** (appli/exécutable avec arguments, fichier, dossier, URL) · **Clavier** (combinaison de touches ex. `Ctrl+Shift+M`, `Win+D` ; taper un texte) · **Commande** (commande shell, sans attendre la fin, timeout 30 s, code de sortie ≠ 0 = échec) · **Fenêtres** (réduire/agrandir/fermer la fenêtre active, mettre au premier plan une appli par nom de processus, afficher le bureau) · **Session** (verrouiller) · **Page** (aller à la page X, côté téléphone). Action indisponible sur l'OS courant : grisée dans l'éditeur avec « non disponible sur ce système », et flash rouge avec la raison si elle est quand même appelée. | Chaque action a un test Rust de sa traduction en appel système (fonction pure qui produit la commande/les touches) ; sur Windows, chacune s'exécute pour de vrai depuis le téléphone. |
| 7 | **Éditeur de bureau** (fenêtre Tauri, sombre) : liste des pages (ajouter, renommer, réordonner, supprimer, taille de grille), grille cliquable : choisir une case → panneau de droite (libellé, icône Lucide avec recherche, couleur, type d'action + paramètres), glisser-déposer pour déplacer, bouton « Tester » qui exécute l'action localement ; zone Connexion (adresses, QR, code, appareils) ; Réglages (port, démarrage avec le système, mise à jour auto, version) ; **Exporter/Importer** la config (fichier `.json`, import validé avant remplacement, sauvegarde automatique de l'ancienne). | Créer une page, deux boutons, les déplacer, exporter, tout supprimer, réimporter → identique ; un import invalide est refusé avec un message, sans toucher la config. |
| 9 | **Dictée** : action `dictation` (option « Appuyer sur Entrée après l'envoi », icône micro, même disponibilité que « taper un texte »). Sur le téléphone, le bouton ouvre un panneau plein écran avec une zone de texte qui prend le focus dans le geste (clavier ouvert), le rappel « Touche 🎤 sur ton clavier pour dicter », Envoyer / Annuler. Le texte (dictée du clavier iOS/Android, la page restant en HTTP) part sur `POST /api/dictate/{id}` et est tapé dans la fenêtre active (enigo), `\n` = Entrée. Rien n'est conservé. | Dicter « Bonne journée ! » depuis iPhone et Android : le texte s'écrit dans le Bloc-notes, suivi d'Entrée si l'option est cochée ; plus de 2 000 caractères → refus. |
| 8 | **Zone de notification + démarrage avec le système** : icône (Ouvrir l'éditeur, Copier l'adresse, Quitter) ; fermer la fenêtre la cache, le serveur continue ; démarrage avec le système coché par défaut au premier lancement, décochable ; instance unique. | Fermer la fenêtre → la page du téléphone répond toujours ; relancer l'exe ramène la fenêtre existante. |

## Plus tard (pas dans le MVP)

- Action « requête HTTP » (GET/POST) pour lumières connectées, Home Assistant, autres appareils du réseau.
- Boutons bascule à état (muet, appli ouverte), titre du média en cours.
- Dossiers (un bouton ouvre une sous-grille), multi-actions/macros avec délais.
- Édition depuis le téléphone, HTTPS sur le LAN (certificat auto-signé), version anglaise, plugins.

## Hors périmètre

- Appli mobile native (App Store / Play Store) : le téléphone passe par le navigateur.
- Accès depuis Internet (hors réseau local), comptes, cloud.
- Serveur sur iOS/Android.

## Plateformes

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Livrable release | exe portable `deckette.exe` (+ SHA-256) | `.dmg` (non signé, contournement Gatekeeper expliqué au README) | `.AppImage` et `.deb` |
| Mise à jour | **auto** via `updater-windows.rs` (comme les autres projets) | **notification** « nouvelle version » + lien vers la release (pas de remplacement auto, pas de clé de signature) | idem macOS |
| Volume / muet / suivi | Core Audio (`IAudioEndpointVolume` + callback de notification) | `osascript` (`output volume`, `output muted`), suivi par sondage 1 s | `wpctl` (PipeWire) sinon `pactl` (PulseAudio), suivi par sondage 1 s |
| Touches médias / clavier / texte | `enigo` | `enigo` (demande la permission Accessibilité : message clair si refusée) | `enigo` (X11 ; Wayland : non disponible) |
| Fenêtres | Win32 (`GetForegroundWindow`, `ShowWindow`, `SetForegroundWindow` via énumération des processus) | `osascript` (System Events) | `wmctrl`/`xdotool` si présents (X11), sinon « non disponible » |
| Verrouiller | `LockWorkStation` | `pmset displaysleepnow` | `loginctl lock-session` |
| Lancer / ouvrir | `ShellExecuteW` / `opener` | `open` | `xdg-open` |
| Commande shell | `cmd /C` (fenêtre cachée) | `sh -c` | `sh -c` |

Ce qui ne peut pas être testé en vrai par l'agent (macOS, Linux) : compiler et passer les tests en CI sur les trois OS ; listé dans la checklist d'essais manuels.

## Technique

- **Stack** : Tauri 2, Rust (édition 2024, dernière stable), Vite + React + TypeScript + Tailwind, versions du jour.
- **Deux fronts, un seul build Vite** (deux entrées) : `editor.html` (fenêtre Tauri) et `remote.html` (téléphone, servi par axum depuis les assets embarqués). Composant de grille partagé.
- **Dépendances autorisées** : Rust : `tauri` + plugins `single-instance`, `autostart`, `dialog` (export/import), `opener` ; `axum` (+ `ws`), `tokio`, `serde`/`serde_json`, `rust-embed` (assets du téléphone), `enigo`, `qrcode` (SVG), `if-addrs`, `rand`, `windows` (cible Windows). Front : `react`, `tailwindcss`, `lucide-react`. Toute autre dépendance se justifie dans le commit.
- **Architecture** (proposition, l'agent peut ajuster) :

| Fichier | Rôle |
| --- | --- |
| `src-tauri/src/main.rs`, `lib.rs` | démarrage, plugins, zone de notification, `--demo`, `--screenshot` |
| `src-tauri/src/server.rs` | axum : assets du téléphone, `/api/login`, `/api/press/:id`, `/api/volume`, `/ws` ; choix du port |
| `src-tauri/src/auth.rs` | code à 5 chiffres, sessions, limite d'essais |
| `src-tauri/src/net.rs` | adresses IPv4 du PC, tri réel/virtuel, QR |
| `src-tauri/src/config.rs` | lecture/écriture/validation `config.json`, export/import |
| `src-tauri/src/actions/mod.rs` | modèle d'action, disponibilité par OS, exécution |
| `src-tauri/src/actions/{windows,macos,linux}.rs` | implémentations par OS (volume, fenêtres, verrou) |
| `src-tauri/src/updater.rs` | mise à jour (auto Windows, notification ailleurs) |
| `src/editor/` | éditeur de bureau |
| `src/remote/` | page du téléphone (PWA : manifest, icônes, méta iOS) |
| `src/shared/` | types du config, composant grille |

- **Données** : dossier de config de l'OS (`%APPDATA%\deckette\`, `~/Library/Application Support/deckette/`, `~/.config/deckette/`) : `config.json` (pages, boutons, port, réglages), `secret.json` (code d'accès en clair, affiché par l'éditeur, fichier réservé à l'utilisateur ; sessions hachées ; état du verrou global). Écriture atomique (fichier temporaire au nom unique, créé en 0600 sur Unix, `sync` puis renommage ; dossier en 0700). Sauvegarde `config.json.bak` avant import.
- **Format** `config.json` : `{ "version": 1, "port": 4650, "pages": [{ "id", "name", "rows", "cols", "buttons": [{ "id", "row", "col", "label", "icon", "color", "action": { "type": "...", ... } }] }], "settings": { "autostart", "autoUpdate" } }`. `id` aléatoires.
- **Réseau** : écoute `0.0.0.0:<port>` sur le LAN ; sortie : `api.github.com` et `github.com` (mise à jour) uniquement.
- **Configuration** : aucune variable d'environnement ; tout dans l'éditeur.
- **Pare-feu** : au premier lancement Windows affiche l'invite du pare-feu ; le README explique de cocher « Réseaux privés ». Le README couvre aussi `ufw allow 4650/tcp` (Linux) et l'invite macOS.

## Mode démo

`deckette --demo` : 3 pages fictives (Médias, Applis, Bureau) avec icônes et couleurs ; les appuis simulent un succès (rien n'est exécuté, volume simulé) ; code d'accès non demandé ; la config réelle n'est ni lue ni écrite ; adresse affichée `http://192.168.1.42:4650` fictive.

## README prévu

- **Captures** (via `--screenshot` en démo, et `remote.html?demo=1` en cadre portrait 390×844 rendu une fois) : `editeur.png` (éditeur avec grille et panneau d'action), `telephone.png` (grille sur téléphone avec curseur de volume), `connexion.png` (zone adresse + QR + code).
- **Mesures** : taille du livrable par OS, mémoire au repos (Windows), latence appui → action sur le LAN.
- **Sections propres** : « Se connecter depuis le téléphone » (adresse, port, code, pare-feu, ajouter à l'écran d'accueil), « Actions disponibles par système » (tableau ci-dessus), « Sécurité » (ce que protège le code, HTTP sur le LAN).

## Sécurité

- **Entrées non fiables** : tout ce qui vient du téléphone (code, id de bouton, valeur de volume bornée 0-100) ; fichier importé (validé : schéma, tailles, nombre de pages/boutons plafonné).
- **Le téléphone ne peut déclencher que des boutons existants** par id ; aucune route n'accepte une action ou une commande.
- **Dictée : seul texte libre accepté**, uniquement sur `POST /api/dictate/{id}` pour un bouton de type `dictation` (même protection que `/api/press` : session, Origin, Host) ; 2 000 caractères au plus (corps limité à 16 Ko sur cette route, 4 Ko ailleurs), caractères de contrôle retirés sauf `\n` ; tapé comme du texte, jamais interprété (ni combinaison de touches ni commande) et jamais journalisé.
- **Code d'accès** : 5 chiffres (choix produit : simple à taper), compensé par la limite d'essais du MVP n°3 ; comparaison à temps constant ; jetons de session 256 bits, stockés hachés.
- **WebSocket et API** : cookie de session exigé, vérification de l'en-tête `Origin` (même hôte), CSRF couvert par `SameSite=Strict` + Origin.
- **HTTP non chiffré sur le LAN** : quelqu'un sur le même Wi-Fi qui écoute le trafic peut voir le code ou le cookie. Assumé et écrit dans le README (usage domestique) ; HTTPS en « plus tard ».
- **Commandes shell** : définies uniquement dans l'éditeur du PC ; exécutées avec les droits de l'utilisateur, jamais en admin.
- **Tauri** : capabilities au plus juste, CSP stricte ; la page du téléphone a sa propre CSP (servie par axum, sans script externe).
- Droits : démarrage avec le système (registre `Run` / LaunchAgent / `.desktop`), permission Accessibilité sur macOS.

## Risques et inconnues

| Risque | Parade |
| --- | --- |
| Pare-feu bloque le port, l'utilisateur ne comprend pas | Section README + message dans l'éditeur « Le téléphone n'arrive pas ? Vérifie le pare-feu » avec la marche à suivre par OS |
| Mauvaise IP affichée (VPN, WSL, Docker) | Tri réel/virtuel, toutes listées, la principale = celle de la route par défaut |
| macOS/Linux non testables en local | CI sur les 3 OS (build + tests), implémentations isolées par fichier, checklist manuelle |
| Wayland : clavier et fenêtres impossibles | Actions marquées indisponibles avec la raison |
| `.dmg` non signé bloqué par Gatekeeper | Instructions README (clic droit → Ouvrir / `xattr -d com.apple.quarantine`) |
| Brute force du code à 5 chiffres | Limite par IP + plafond global + régénération auto |
| iOS Safari : PWA plein écran, WebSocket coupé en arrière-plan | Méta `apple-mobile-web-app-capable`, reconnexion à `visibilitychange` |

## Critères de « fini » pour la 0.1.0

- [ ] Toutes les lignes du MVP passent leur critère (Windows en vrai ; macOS/Linux : build + tests verts en CI).
- [ ] Build, tests, lint verts en local et en CI (matrice Windows/macOS/Linux).
- [ ] Mode démo OK.
- [ ] Revue sécurité passée.
- [ ] README, captures, mesures, workflows, première release publiée avec les livrables des 3 OS.
