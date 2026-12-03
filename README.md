<p align="center"><img src="assets/logo.svg" width="96" height="96" alt=""></p>

<h1 align="center">Deckette</h1>

<p align="center">Ton téléphone devient un pupitre de boutons pour ton PC : son, applis, raccourcis, fenêtres, sur le Wi-Fi, sans appli à installer.</p>

<p align="center">
  <img alt="Rust et Tauri" src="https://img.shields.io/badge/Rust-Tauri%202-b7410e?logo=rust&logoColor=white">
  <img alt="Plateformes" src="https://img.shields.io/badge/plateformes-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-0078d4">
  <a href="https://github.com/williamloree/deckette/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/williamloree/deckette?label=release"></a>
  <a href="https://github.com/williamloree/deckette/actions/workflows/release.yml"><img alt="Build" src="https://github.com/williamloree/deckette/actions/workflows/release.yml/badge.svg"></a>
  <img alt="Mémoire" src="https://img.shields.io/badge/m%C3%A9moire-~27%20Mo-5fa04e">
  <img alt="Licence MIT" src="https://img.shields.io/badge/licence-MIT-lightgrey">
</p>

<p align="center">Fait par William Loree.</p>

![L'éditeur de bureau en mode démo : trois pages à gauche (Médias, Applis, Bureau), une grille de 3×3 boutons colorés au centre (Précédent, Lecture, Suivant, Vol –, Muet, Vol +, Volume 30 %, Applis) et, à droite, le panneau du bouton « Lecture » avec libellé, couleur, icône et action.](assets/screenshots/editeur.png)

Deckette met un serveur web minuscule sur ton PC. Tu ouvres son adresse dans le navigateur du téléphone, tu tapes un code à 5 chiffres, et tu as une grille de boutons : volume en direct, lecture/pause, lancer une appli, un raccourci clavier, une commande, une fenêtre au premier plan, verrouiller le PC, dicter un texte. Tu composes la grille dans un éditeur sombre sur le PC.

Le téléphone n'envoie jamais qu'un identifiant de bouton : l'action vient de la config du PC. Pas de compte, pas de cloud, rien à installer sur le téléphone. Un seul exécutable de 6 Mo sous Windows, en Rust.

> **À savoir avant de l'installer.** Windows est la seule plateforme que l'auteur a pu essayer. macOS et Linux sont compilés et testés (tests unitaires) par la CI, mais pas encore essayés sur de vraies machines. Les essais manuels sur téléphone (iPhone, Android) ne sont pas encore faits non plus : la liste est dans [docs/essais-manuels.md](docs/essais-manuels.md). Voir [Limites connues](#limites-connues).

## Installer

Télécharge le fichier de ton système depuis la [dernière release](https://github.com/williamloree/deckette/releases/latest). Chaque fichier a son `.sha256` à côté.

### Windows 10 et 11

1. Télécharge `deckette.exe` et range-le où tu veux (par exemple `%LOCALAPPDATA%\Programs\Deckette\`).
2. Lance-le. Windows affiche l'invite du pare-feu : coche **Réseaux privés** (sans ça, le téléphone n'arrive pas à se connecter).

Au premier lancement, Deckette s'inscrit pour démarrer avec Windows (décochable dans **Réglages**) et se met à jour tout seul.

### macOS 12 ou plus

1. Télécharge le `.dmg`, ouvre-le et glisse Deckette dans Applications. Le `.dmg` est construit pour les Mac à puce Apple (Intel : compile depuis les sources).
2. Le `.dmg` n'est **pas signé** : macOS bloque le premier lancement (Gatekeeper). Fais un clic droit sur Deckette > **Ouvrir** > **Ouvrir**, ou retire la quarantaine :

   ```sh
   xattr -d com.apple.quarantine /Applications/Deckette.app
   ```
3. Accepte l'invite « Autoriser les connexions entrantes ». La première fois que tu utilises un raccourci clavier ou un texte, macOS demande la permission **Accessibilité** : donne-la dans Réglages Système > Confidentialité et sécurité.

### Linux (X11)

AppImage :

```sh
chmod +x Deckette_*.AppImage
./Deckette_*.AppImage
```

Paquet Debian ou Ubuntu : `sudo apt install ./Deckette_*.deb`. Pour les actions « Fenêtres » : `sudo apt install wmctrl xdotool`. Pour le volume : PipeWire (`wpctl`) ou PulseAudio (`pactl`). Si le pare-feu `ufw` est actif : `sudo ufw allow 4650/tcp`.

### Modes de lancement

| Commande | Effet |
| --- | --- |
| `deckette` | Normal : la fenêtre s'ouvre, le serveur démarre |
| `deckette --demo` | 3 pages fictives, rien n'est exécuté, rien n'est lu ni écrit, code non demandé |
| `deckette --demo --screenshot fichier.png [--view connexion\|reglages]` | Mode démo, enregistre une capture de la fenêtre puis quitte (Windows) |
| `deckette --minimized` | Démarre dans la zone de notification (utilisé par le démarrage avec le système) |

Fermer la fenêtre la cache dans la zone de notification : le serveur continue. Pour quitter : icône de la zone de notification > **Quitter**. Une seule instance tourne à la fois : relancer l'exe ramène la fenêtre existante.

## Se connecter depuis le téléphone

![La page Connexion de l'éditeur : un QR code à gauche, l'adresse http://192.168.1.42:4650 à taper sur le téléphone, le code d'accès 12345 avec le bouton « Nouveau code », la liste des appareils connectés et l'aide pare-feu.](assets/screenshots/connexion.png)

1. Le PC et le téléphone sont sur le **même Wi-Fi**.
2. Dans Deckette, la page **Connexion** donne l'adresse à taper (par exemple `http://192.168.1.20:4650`), un QR code et le **code à 5 chiffres**. L'adresse du Wi-Fi est en premier ; les adresses WSL, Hyper-V, Docker ou VPN sont listées après, marquées « virtuelle ».
3. Sur le téléphone, scanne le QR code (ou tape l'adresse) puis tape le code. Le téléphone reste connecté 30 jours.
4. Ajoute la page à l'écran d'accueil pour l'avoir en plein écran : Safari > Partager > **Sur l'écran d'accueil** ; Chrome Android > menu > **Ajouter à l'écran d'accueil**.

![La grille sur un téléphone en portrait : curseur de volume et bouton muet en haut, neuf boutons colorés (Précédent, Lecture, Suivant, Vol –, Muet, Vol +, Volume 30 %, Applis) et les onglets de pages Médias, Applis, Bureau en bas.](assets/screenshots/telephone.png)

Un appui qui réussit fait un flash vert ; un échec fait un flash rouge avec la raison. Balaye à gauche ou à droite pour changer de page. Si la connexion tombe, un bandeau « Déconnecté, reconnexion… » s'affiche et la page se reconnecte toute seule.

### Port

Le port par défaut est **4650**. S'il est pris, Deckette prend le suivant libre (jusqu'à 4660) et affiche celui qui est réellement utilisé. Tu peux le changer dans **Réglages** : le serveur redémarre sans relancer l'appli.

### Le téléphone n'arrive pas ?

C'est presque toujours le pare-feu.

| Système | À faire |
| --- | --- |
| Windows | À l'invite du premier lancement, cocher **Réseaux privés**. Sinon : Pare-feu Windows Defender > Autoriser une application > Deckette > Privé |
| macOS | Accepter l'invite « Autoriser les connexions entrantes » (ou la rouvrir dans Réglages Système > Réseau > Pare-feu) |
| Linux | `sudo ufw allow 4650/tcp` (ou le port affiché) |

Une adresse « virtuelle » (WSL, VPN, Docker) ne marche en général pas depuis le téléphone.

## Ce que tu vois

| Élément | Où | Rôle |
| --- | --- | --- |
| Pages (liste de gauche) | Éditeur, onglet **Pupitre** | Ajouter, renommer, réordonner, supprimer ; taille de la grille (lignes × colonnes) |
| Grille | Éditeur | Cliquer une case pour la modifier, glisser un bouton pour le déplacer |
| Panneau de droite | Éditeur | Libellé, icône (recherche dans Lucide), couleur, type d'action et ses paramètres, bouton **Tester** qui exécute l'action sur le PC |
| Connexion | Éditeur | Adresses, QR code, code d'accès, **Nouveau code**, appareils connectés avec **Déconnecter** |
| Réglages | Éditeur | Port, démarrage avec le système, mise à jour automatique, version |
| Exporter / Importer | Éditeur | Config dans un fichier `.json` ; l'import est validé avant de remplacer, l'ancienne config est sauvegardée en `config.json.bak`, et une confirmation est demandée si le fichier contient des actions qui exécutent quelque chose |
| Curseur et muet | Téléphone | Suivent le volume du PC en direct et le règlent |
| Zone de notification | PC | Ouvrir l'éditeur, Copier l'adresse, Quitter |

## Actions disponibles par système

Une action indisponible sur ton système est grisée dans l'éditeur avec la raison (« non disponible sur ce système »). Si un téléphone l'appelle quand même, le bouton fait un flash rouge avec cette raison.

| Action | Windows | macOS | Linux (X11) | Linux (Wayland) |
| --- | --- | --- | --- | --- |
| Volume (+, –, régler à N %, muet), suivi en direct | Core Audio | `osascript`, suivi par sondage 1 s | `wpctl` (PipeWire) sinon `pactl` (PulseAudio), suivi par sondage 1 s | idem X11 |
| Médias (lecture/pause, suivant, précédent) | oui | oui (permission Accessibilité) | oui | non |
| Clavier (combinaison), taper un texte, dictée | oui | oui (permission Accessibilité) | oui | non |
| Lancer / ouvrir (appli avec arguments, fichier, dossier, URL) | oui | `open` | `xdg-open` | oui |
| Commande shell (sans attendre la fin, 30 s maximum, code de sortie ≠ 0 = échec) | `cmd /C`, fenêtre cachée | `sh -c` | `sh -c` | oui |
| Fenêtres : réduire, agrandir, fermer, premier plan par nom de processus, afficher le bureau | oui | `osascript` (System Events) | oui si `wmctrl` et `xdotool` sont installés | non |
| Verrouiller | `LockWorkStation` | `pmset displaysleepnow` (éteint l'écran ; verrouille si macOS exige le mot de passe au réveil) | `loginctl lock-session` | oui |
| Aller à une page | oui (côté téléphone) | oui | oui | oui |

Les commandes sont lancées avec tes droits, jamais en administrateur.

## Dictée

Un bouton **Dictée** ouvre sur le téléphone une zone de texte avec le clavier. Touche le micro du clavier (la dictée d'iOS ou d'Android), puis **Envoyer** : le texte est tapé dans la fenêtre active du PC, comme si tu l'avais écrit au clavier. Un retour à la ligne devient Entrée ; l'option « Appuyer sur Entrée après l'envoi » en ajoute une à la fin.

- 2 000 caractères au plus.
- Le texte est tapé tel quel : il n'est jamais interprété comme une combinaison de touches ni comme une commande.
- Il n'est ni conservé ni écrit dans les journaux.
- Même disponibilité que « taper un texte » (donc pas sous Wayland).

## Mises à jour

- **Windows** : 1 minute après le lancement, puis toutes les 6 h, Deckette regarde la dernière release de ce dépôt. S'il y a une version plus récente, il télécharge `deckette.exe`, vérifie son **SHA-256** puis sa **signature ed25519** (`deckette.exe.minisig`, format minisign, clé publique intégrée au programme), remplace l'exe et redémarre. Une signature absente ou fausse est refusée : l'exe en place n'est pas touché. Désactivable dans **Réglages**. Détails : [docs/signature.md](docs/signature.md).
- **macOS et Linux** : pas de remplacement automatique. Deckette te prévient qu'une nouvelle version est sortie, avec le lien vers la release.

Pour publier une version : augmenter `version` dans `src-tauri/Cargo.toml` et pousser sur `main`. La CI construit les trois systèmes, signe l'exe Windows et crée la release `vX.Y.Z` avec les fichiers et leurs SHA-256. Il faut avoir créé une fois le secret `DECKETTE_SIGNING_KEY` (voir [docs/signature.md](docs/signature.md)) ; sans lui, la publication échoue plutôt que de sortir sans signature.

## Comment ça marche

| Fichier | Rôle |
| --- | --- |
| `src-tauri/src/lib.rs`, `main.rs` | Démarrage, zone de notification, instance unique, mode démo et captures, mise à jour planifiée |
| `src-tauri/src/server.rs` | Serveur axum : page du téléphone (assets embarqués), connexion, appui, dictée, volume, WebSocket ; choix du port |
| `src-tauri/src/auth.rs` | Code à 5 chiffres, sessions hachées, limite d'essais, verrou global |
| `src-tauri/src/net.rs` | Adresses IPv4 du PC, tri réel / virtuel, QR code |
| `src-tauri/src/config.rs` | Lecture, écriture atomique et validation de `config.json`, export / import |
| `src-tauri/src/actions/` | Modèle d'action, disponibilité par système, exécution ; un fichier par système (`windows.rs`, `macos.rs`, `linux.rs`) |
| `src-tauri/src/autostart.rs` | Démarrage avec le système (registre `Run`, LaunchAgent, fichier `.desktop`) |
| `src-tauri/src/updater.rs` | Mise à jour (SHA-256, signature, remplacement) sous Windows ; simple avertissement ailleurs |
| `src/editor/` | Éditeur de bureau (React, Tailwind) |
| `src/remote/` | Page du téléphone (PWA : manifeste, icônes, méta iOS) |
| `src/shared/` | Types de la config, composant de grille partagé |

- Un seul build Vite, deux entrées : `editor.html` (fenêtre Tauri) et `remote.html` (servie par le serveur depuis les assets embarqués).
- Le téléphone envoie `POST /api/press/<id>` ; le serveur retrouve l'action dans sa config. Aucune route n'accepte une action ou une commande venant du réseau.
- Tes données sont dans le dossier de config du système : `%APPDATA%\deckette\` (Windows), `~/Library/Application Support/deckette/` (macOS), `~/.config/deckette/` (Linux). Dedans : `config.json` (pages, boutons, réglages), `secret.json` (code d'accès, sessions hachées, état du verrou) et `deckette.log` (les erreurs).

## Ce que ça coûte

| Mesure | Valeur |
| --- | --- |
| Taille de `deckette.exe` (Windows) | 6,0 Mo (6 042 112 octets) |
| `.dmg`, `.AppImage`, `.deb` | pas encore mesurés (premier build par la CI) |
| Mémoire au repos, processus Deckette (working set) | 27 Mo |
| Mémoire des 6 processus WebView2 quand la fenêtre est ouverte (privée) | 194 Mo ; fenêtre fermée dans la zone de notification, le serveur seul reste |
| CPU au repos | 0 % sur 30 s |
| Délai d'un appui, serveur en local | 0,14 ms (médiane de 50 appuis) |

Conditions : Windows 11, PC à 16 cœurs logiques, exe de la version 0.1.0 en `--demo`, valeurs mesurées une fois et non moyennées sur plusieurs machines. Le délai ne contient ni le Wi-Fi ni l'exécution réelle de l'action : en démo rien n'est exécuté, et la mesure est faite en boucle locale sur une connexion réutilisée (le tout premier appui prend ~200 ms, le temps d'ouvrir la connexion). Commandes :

```powershell
Get-Item src-tauri\target\release\deckette.exe | Select-Object Length
$p = Start-Process src-tauri\target\release\deckette.exe -ArgumentList '--demo' -PassThru
# 30 s plus tard : (Get-Process -Id $p.Id).WorkingSet64 ; CPU = écart de TotalProcessorTime / 30 s / nombre de cœurs
curl.exe -X POST -H "Origin: http://localhost:4650" -w "%{time_total}\n" http://localhost:4650/api/press/<id-d-un-bouton>
```

## Sécurité

- **Ce qui est lu, écrit, contacté.** Lu et écrit : le dossier de config de Deckette (voir plus haut). Contacté : `api.github.com` et `github.com`, uniquement pour chercher les mises à jour. Rien d'autre ne sort du PC.
- **Le téléphone ne peut déclencher que des boutons qui existent**, par identifiant. Créer ou modifier un bouton ne se fait que dans l'éditeur du PC.
- **Code d'accès à 5 chiffres** (simple à taper), protégé par une limite d'essais : 5 erreurs par appareil bloquent 1 minute, puis le double à chaque série (1 h au plus). Au bout de 50 erreurs en une heure, tous appareils confondus, le code est changé et les nouvelles connexions sont refusées jusqu'à ce que tu cliques **Nouveau code** ; ce verrou survit à un redémarrage, les téléphones déjà connectés continuent de marcher. Une alerte s'affiche dans l'éditeur et une notification système part. Comparaison du code en temps constant.
- **Sessions** : cookie `HttpOnly`, `SameSite=Strict`, 30 jours, jeton de 256 bits stocké haché. L'API et le WebSocket exigent la session et vérifient l'en-tête `Origin`.
- **Dictée** : seul texte libre accepté, sur une seule route et pour un bouton de type dictée ; 2 000 caractères, caractères de contrôle retirés (sauf retour à la ligne).
- **Fichiers** : `secret.json` est créé en `0600` et le dossier en `0700` sous macOS et Linux ; écriture atomique (fichier temporaire, `fsync`, renommage).
- **Import** : le fichier est validé (schéma, tailles, nombre de pages et de boutons), et une confirmation est demandée s'il contient des actions qui lancent, ouvrent ou exécutent quelque chose.
- **Mises à jour Windows** : SHA-256 et signature ed25519 vérifiés avant tout remplacement.
- **Commandes** : définies dans l'éditeur du PC, exécutées avec tes droits, jamais en administrateur.
- **Application** : permissions Tauri réduites au nécessaire, CSP stricte dans l'éditeur et sur la page du téléphone (sans script externe).
- **Droits demandés** : démarrage avec le système (registre `Run`, LaunchAgent ou `~/.config/autostart`) ; permission Accessibilité sur macOS pour le clavier.

Une revue de sécurité a été faite avant la 0.1.0 : aucun problème critique ; les trois problèmes importants (verrou global permanent, verrou persistant, mises à jour signées) et les mineurs sont corrigés.

Les limites, dites franchement :

- **HTTP non chiffré sur le réseau local.** Quelqu'un qui écoute ton Wi-Fi peut lire le code ou le cookie. À réserver à un réseau de confiance (maison).
- **Le code est stocké en clair** dans `secret.json` (l'éditeur doit pouvoir te l'afficher) ; seuls les jetons de session sont hachés.

## Compiler

Node 22 ou plus, pnpm 10, Rust stable. Sous Linux : `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxkbcommon-dev libxdo-dev`.

```sh
pnpm install
pnpm tauri dev                  # éditeur en développement
pnpm tauri build --no-bundle    # Windows : src-tauri/target/release/deckette.exe
pnpm tauri build --bundles dmg  # macOS : .dmg dans src-tauri/target/release/bundle/dmg/
pnpm tauri build --bundles appimage,deb   # Linux

pnpm lint && pnpm typecheck && pnpm test
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## Limites connues

- **Pas encore essayé sur un téléphone par l'auteur** : la CI et les tests couvrent le code, mais l'affichage sur iPhone Safari et Android Chrome, la dictée et l'ajout à l'écran d'accueil attendent leurs essais manuels ([docs/essais-manuels.md](docs/essais-manuels.md)).
- **macOS et Linux jamais essayés sur de vraies machines** : ils sont compilés et testés par la CI, c'est tout.
- **Wayland** : clavier, texte, dictée, médias et fenêtres sont indisponibles (limite de Wayland, pas de Deckette).
- **`.dmg` non signé** : Gatekeeper bloque le premier lancement, voir le contournement plus haut. Build pour Mac à puce Apple seulement.
- **Pas d'IPv6** : seules les adresses IPv4 sont proposées.
- **HTTP non chiffré** sur le réseau local et code stocké en clair (voir Sécurité).
- **Windows** : mettre une fenêtre au premier plan est parfois refusé par le système ; la notification du verrou global s'affiche sous un nom générique.
- **Captures par `--screenshot`** : Windows seulement.

## Licence

MIT, voir [LICENSE](LICENSE).
