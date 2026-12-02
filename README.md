# Deckette (README provisoire)

Ton téléphone devient un pupitre de boutons pour ton PC : son, applis, raccourcis, fenêtres, sur le Wi-Fi, sans appli à installer.

> README provisoire écrit par A.Dev pour les premiers essais. A.Github le remplace par le README complet.

## Installer et lancer

| Système | Livrable | Lancer |
| --- | --- | --- |
| Windows 10/11 | `deckette.exe` (portable) | double-clic ; accepter l'invite du pare-feu en cochant **Réseaux privés** |
| macOS 12+ | `.dmg` non signé | glisser dans Applications, puis clic droit > Ouvrir (ou `xattr -d com.apple.quarantine /Applications/Deckette.app`) |
| Linux (X11) | `.AppImage` ou `.deb` | `chmod +x Deckette*.AppImage && ./Deckette*.AppImage` ; si ufw est actif : `sudo ufw allow 4650/tcp` |

Depuis les sources (Node 22+, pnpm 10, Rust stable ; sous Linux les paquets `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxkbcommon-dev`) :

```sh
pnpm install
pnpm build                 # la page du téléphone est servie depuis dist/
pnpm tauri dev             # éditeur en mode développement
pnpm tauri build --no-bundle   # Windows : src-tauri/target/release/deckette.exe
pnpm tauri build               # macOS / Linux : .dmg, .AppImage, .deb dans src-tauri/target/release/bundle/
```

Fermer la fenêtre la cache dans la zone de notification : le serveur continue. Pour quitter : icône de la zone de notification > Quitter.

## Se connecter depuis le téléphone

1. Le PC et le téléphone sont sur le **même Wi-Fi**.
2. En haut de l'éditeur : l'adresse à taper (ex. `http://192.168.1.20:4650`) et le **code à 5 chiffres**. L'onglet **Connexion** montre toutes les adresses, un QR code à scanner et les appareils connectés.
3. Sur le téléphone, ouvrir l'adresse, taper le code : le téléphone reste connecté 30 jours.
4. Ajouter à l'écran d'accueil : Safari > Partager > « Sur l'écran d'accueil » ; Chrome Android > menu > « Ajouter à l'écran d'accueil ».

Port 4650 par défaut ; s'il est pris, Deckette prend le suivant libre (jusqu'à 4660) et l'affiche. Port modifiable dans **Réglages**.

## Actions

Son (volume, muet, lecture/pause, suivant, précédent), Lancer/ouvrir (appli avec arguments, fichier, dossier, URL), Clavier (raccourci, taper un texte), **Dictée**, Commande, Fenêtres, Verrouiller, Aller à une page. Une action indisponible sur le système est grisée avec la raison.

**Dictée** : sur le téléphone, le bouton ouvre une zone de texte avec le clavier ; touche 🎤 sur le clavier (dictée iOS ou Android), puis Envoyer : le texte est tapé dans la fenêtre active du PC (Entrée en plus si l'option est cochée dans l'éditeur). 2 000 caractères au plus ; le texte n'est ni conservé ni journalisé.

## Mode démo

```sh
deckette --demo                                  # 3 pages fictives, rien n'est exécuté ni écrit, code non demandé
deckette --screenshot editeur.png                # démo, capture la fenêtre, quitte (Windows)
deckette --screenshot connexion.png --view connexion
```

Pendant `--demo`, la page du téléphone est sur `http://localhost:4650/remote.html?demo=1` (capture portrait 390×844).

## Où lire les erreurs

- Fichier `deckette.log` dans le dossier de config : `%APPDATA%\deckette\` (Windows), `~/Library/Application Support/deckette/` (macOS), `~/.config/deckette/` (Linux).
- Dans ce dossier aussi : `config.json` (pages et réglages), `secret.json` (code d'accès en clair, affiché par l'éditeur, fichier réservé à l'utilisateur ; sessions hachées), `config.json.bak` (avant le dernier import).
- Sur le téléphone : la raison d'un échec s'affiche sous la grille (flash rouge).

## Sécurité

Le téléphone n'envoie qu'un identifiant de bouton ; l'action vient de la config du PC. Le code à 5 chiffres est protégé par une limite d'essais (5 erreurs par appareil : blocage 1 min, puis 2, 4… jusqu'à 1 h ; 50 erreurs en une heure tous appareils confondus : code changé et nouvelles connexions bloquées jusqu'à « Nouveau code », même après un redémarrage ; les téléphones déjà connectés continuent). Les mises à jour automatiques (Windows) ne s'installent que si leur signature ed25519 est valide (voir [docs/signature.md](docs/signature.md)). Importer une config qui lance ou ouvre quelque chose demande une confirmation. Le trafic est en **HTTP non chiffré sur le réseau local** : quelqu'un sur le même Wi-Fi qui écoute peut voir le code ou le cookie. Usage domestique.

## Tests

```sh
pnpm lint && pnpm typecheck && pnpm test
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo test volume_roundtrip -- --ignored   # Windows : aller-retour réel sur le volume
```

Checklist d'essais manuels : [docs/essais-manuels.md](docs/essais-manuels.md).
