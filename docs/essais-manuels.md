# Essais manuels

À faire avec le PC et un téléphone sur le même Wi-Fi. Cocher au fur et à mesure ; noter ce qui cloche (et le contenu de `deckette.log`).

## Windows (PC de William)

### Démarrage et connexion

- [ ] Premier lancement de `deckette.exe` : l'invite du pare-feu apparaît ; cocher **Réseaux privés**. La fenêtre sombre s'ouvre, l'adresse Wi-Fi (`http://192.168.x.x:4650`) est en grand en haut, avant toute adresse WSL/Hyper-V (marquée « virtuelle » dans l'onglet Connexion).
- [ ] Scanner le QR (onglet Connexion) avec le téléphone : la page de code s'ouvre.
- [ ] Taper le code affiché : la grille s'affiche, sans zoom ni défilement horizontal (iPhone Safari **et** Android Chrome si possible).
- [ ] Taper 5 fois un mauvais code (autre appareil ou navigation privée) : le 6ᵉ essai affiche « Trop d'essais. Réessaie dans 60 s ».
- [ ] Verrou global (script ou plusieurs appareils, 50 mauvais codes) : bandeau rouge dans l'éditeur, notification Windows, infobulle « connexions bloquées » ; le téléphone déjà connecté marche encore ; un nouveau téléphone reçoit « Connexions bloquées… » même avec le nouveau code ; quitter et relancer Deckette : toujours bloqué ; « Nouveau code » lève le verrou.
- [ ] « Nouveau code » : le téléphone repasse sur l'écran du code (sans recharger), l'ancien code ne marche plus.
- [ ] Liste des appareils : le téléphone y est (« iPhone · Safari »…) ; « Déconnecter » le renvoie à l'écran du code.
- [ ] Ajouter la page à l'écran d'accueil : elle s'ouvre en plein écran, en portrait, avec l'icône Deckette.

### Port

- [ ] Lancer un autre programme sur 4650 (ex. `python -m http.server 4650`), puis Deckette : il écoute sur 4651 et l'affiche.
- [ ] Réglages > Port 4700 > Appliquer : la page répond sur `:4700`, plus sur l'ancien port ; le téléphone (ancienne adresse) affiche le bandeau.

### Grille et volume

- [ ] Appui sur un bouton : flash vert, action en moins de 150 ms (ressenti immédiat).
- [ ] Bouton dont l'action échoue (ex. Commande `exit 1`) : flash rouge + « code de sortie 1 » sous la grille.
- [ ] Balayer à gauche/droite change de page ; les onglets du bas aussi.
- [ ] Changer le volume au clavier du PC : le curseur du téléphone bouge en moins d'1 s ; couper le son au PC : le bouton muet passe au rouge.
- [ ] Bouger le curseur du téléphone : le volume du PC suit ; bouton muet : bascule.
- [ ] Quitter Deckette (zone de notification > Quitter) : bandeau « Déconnecté, reconnexion… » ; le relancer : la page se reconnecte seule.
- [ ] iPhone : passer sur une autre appli 1 min puis revenir : reconnexion immédiate, volume à jour.

### Actions (chacune depuis le téléphone, puis bouton « Tester » de l'éditeur)

- [ ] Volume + / − / régler à 30 % / muet.
- [ ] Lecture/pause, suivant, précédent (avec Spotify ou YouTube ouvert).
- [ ] Lancer une appli avec arguments (ex. `notepad.exe` + un chemin de fichier).
- [ ] Ouvrir un fichier, un dossier, une URL.
- [ ] Raccourci `Win+D`, `Ctrl+Shift+Esc` ; taper un texte avec accents (« Bonne journée ! ») dans le Bloc-notes.
- [ ] Commande `echo ok > %TEMP%\deckette-test.txt` : le fichier apparaît, aucune fenêtre noire ne s'ouvre.
- [ ] Fenêtres : réduire, agrandir, fermer la fenêtre active ; premier plan par nom (`notepad`) ; afficher le bureau.
- [ ] Verrouiller : la session se verrouille.
- [ ] Page : le bouton change la page du téléphone.
- [ ] Dictée depuis **iPhone** puis **Android** : Bloc-notes au premier plan sur le PC ; appui sur le bouton Dictée → le panneau s'ouvre et le clavier apparaît tout de suite ; 🎤, dire « Bonne journée ! », Envoyer → le texte s'écrit (accents compris), flash vert, panneau fermé.
- [ ] Dictée avec l'option « Entrée après l'envoi » cochée : le curseur passe à la ligne suivante ; décochée : pas de retour à la ligne. Un texte sur deux lignes donne deux lignes.
- [ ] Dictée de plus de 2 000 caractères (coller un long texte) : le champ s'arrête à 2 000 ; un envoi trafiqué de plus de 2 000 est refusé (flash rouge).
- [ ] Annuler : rien n'est tapé, le texte est oublié (rouvrir le panneau : champ vide).

### Éditeur

- [ ] Créer une page, deux boutons (icône cherchée, couleur), les glisser-déposer (case vide, puis échange), réordonner les pages (flèches).
- [ ] Le téléphone se met à jour seul après chaque modification.
- [ ] Exporter, supprimer les boutons et pages créés, Importer le fichier : tout revient à l'identique ; `config.json.bak` existe.
- [ ] Importer un fichier invalide (ex. un `.json` quelconque) : message « Import refusé : … », rien n'a changé.
- [ ] Importer un fichier avec une Commande, un Lancer ou un Ouvrir : une fenêtre liste ces actions ; « Annuler » ne change rien, « Importer » applique.
- [ ] Réduire la grille sous un bouton : message, rien ne bouge.

### Zone de notification, démarrage, instance unique

- [ ] Fermer la fenêtre : elle disparaît, le téléphone répond toujours.
- [ ] Relancer `deckette.exe` : la fenêtre existante revient (pas de 2ᵉ icône).
- [ ] Zone de notification : Ouvrir l'éditeur, Copier l'adresse (coller ailleurs pour vérifier), Quitter.
- [ ] Redémarrer le PC : Deckette démarre caché dans la zone de notification (« Démarrer avec le système » coché par défaut) ; le décocher : plus de démarrage.
- [ ] Exe dans un dossier avec espaces (ex. `C:\Mes Outils\Deckette\deckette.exe`) : la valeur `HKCU\…\Run\Deckette` vaut `"C:\Mes Outils\Deckette\deckette.exe" --minimized` (regedit) et le démarrage avec Windows marche.
- [ ] Mise à jour signée (après deux releases) : la mise à jour s'installe ; une release sans `deckette.exe.minisig` ou avec une signature fausse est refusée (ligne « signature » dans `deckette.log`), l'exe n'est pas remplacé.
- [ ] Réglages : version 0.1.0 affichée ; « Vérifier maintenant » répond sans erreur (avant la 1ʳᵉ release : message d'erreur HTTP 404 attendu).

### Mode démo et capture

- [ ] `deckette.exe --demo` : 3 pages (Médias, Applis, Bureau), adresse `http://192.168.1.42:4650`, code 12345 ; un appui sur le téléphone (`http://<ip réelle>:4650`) fait un flash vert sans rien exécuter ; `%APPDATA%\deckette` n'est pas modifié.
- [ ] `deckette.exe --screenshot editeur.png` : le PNG montre l'éditeur, puis l'appli quitte.

## macOS (non testé par l'agent : à faire sur un Mac)

- [ ] Ouverture du `.dmg` non signé : clic droit > Ouvrir fonctionne (sinon `xattr -d com.apple.quarantine`).
- [ ] Invite « Autoriser les connexions entrantes » : accepter ; le téléphone se connecte.
- [ ] Volume : le curseur suit le volume (sondage 1 s) ; le régler depuis le téléphone marche. Sur une sortie HDMI sans volume : message « volume illisible ».
- [ ] Clavier, médias, texte : la première fois, message demandant l'autorisation **Accessibilité** ; après l'avoir donnée, les touches marchent.
- [ ] Fenêtres (osascript / System Events) : réduire, agrandir (bouton zoom), fermer, premier plan par nom (`Safari`), « afficher le bureau » (masque les autres applis). macOS peut demander l'autorisation d'automatiser System Events.
- [ ] Lancer `/Applications/Safari.app` (via `open -a`), ouvrir une URL, un dossier.
- [ ] Verrouiller (`pmset displaysleepnow`) : l'écran s'éteint et le mot de passe est demandé au réveil (selon le réglage « Exiger le mot de passe »).
- [ ] Démarrage avec le système : `~/Library/LaunchAgents/fr.williamloree.deckette.plist` créé (supprimé quand on décoche) ; tester avec l'appli dans un dossier au nom contenant un espace et un `&`. Icône dans la barre des menus.
- [ ] Notification « nouvelle version » (après une 2ᵉ release) et lien vers la page de release.

## Linux (non testé par l'agent : à faire sur une machine X11, puis Wayland)

- [ ] `.AppImage` et `.deb` s'installent et se lancent ; icône dans la zone de notification (dépend du bureau).
- [ ] Volume avec PipeWire (`wpctl`) puis PulseAudio (`pactl`) : lecture, réglage, muet, suivi 1 s.
- [ ] X11 : clavier, médias, texte (enigo) ; fenêtres avec `wmctrl` et `xdotool` installés ; sans eux, les actions Fenêtres sont grisées avec « installe wmctrl/xdotool ».
- [ ] Wayland (`XDG_SESSION_TYPE=wayland`) : clavier, texte, médias et fenêtres grisés « non disponible sur ce système (Wayland) » ; un appui depuis le téléphone donne un flash rouge avec cette raison.
- [ ] Ouvrir (`xdg-open`), verrouiller (`loginctl lock-session`), commande `sh -c`.
- [ ] `ufw allow 4650/tcp` si le téléphone n'arrive pas.
- [ ] `secret.json` est en droits `600`, le dossier `~/.config/deckette` en `700`.
- [ ] Démarrage avec le système : `~/.config/autostart/deckette.desktop` (pour l'AppImage, `Exec` pointe vers le fichier `.AppImage`, chemin avec espace correctement entre guillemets).
