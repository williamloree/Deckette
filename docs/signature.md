# Signature des mises à jour

Sous Windows, Deckette se met à jour tout seul. Il n'installe un nouvel exe que si sa **signature ed25519** (format minisign) est valide pour la clé publique intégrée au binaire (`PUBLIC_KEY` dans `src-tauri/src/updater.rs`, identifiant `C475B374EBA8CC62`). Une signature absente ou fausse est refusée, écrite dans `deckette.log`, et l'exe en place n'est pas touché. Sous macOS et Linux, Deckette ne fait que prévenir qu'une version est sortie : rien n'est installé, donc rien à vérifier.

## La paire de clés

- Générée par `scripts/gen-signing-key.ps1` (outil `rsign2` : `cargo install rsign2 --locked --version 0.6.7`), **hors du dépôt** :
  - clé privée : `%USERPROFILE%\.deckette-signing\deckette.key` (sans mot de passe, accès réservé à l'utilisateur) ;
  - clé publique : `%USERPROFILE%\.deckette-signing\deckette.pub`.
- Ne jamais commiter la clé privée (`.gitignore` couvre `.deckette-signing/` et `*.key`). La sauvegarder ailleurs (gestionnaire de mots de passe) : si elle est perdue, il faudra publier une version avec une nouvelle clé publique, que les installations existantes ne pourront pas recevoir automatiquement.
- Changer de clé : relancer le script après avoir déplacé l'ancienne, remplacer `PUBLIC_KEY`, mettre à jour le secret GitHub.

## Secret GitHub (à faire une fois par William)

Nom attendu : **`DECKETTE_SIGNING_KEY`** (contenu complet du fichier `deckette.key`).

```powershell
gh secret set DECKETTE_SIGNING_KEY --repo williamloree/deckette < "$env:USERPROFILE\.deckette-signing\deckette.key"
```

## Dans le workflow de release (Windows, à écrire par A.Github)

Après `pnpm tauri build --no-bundle` et le calcul du SHA-256, signer l'exe et publier `deckette.exe.minisig` avec `deckette.exe` et `deckette.exe.sha256` :

```yaml
- name: Signature (minisign)
  shell: pwsh
  env:
    DECKETTE_SIGNING_KEY: ${{ secrets.DECKETTE_SIGNING_KEY }}
  run: |
    cargo install rsign2 --locked --version 0.6.7
    $key = Join-Path $env:RUNNER_TEMP 'deckette.key'
    [IO.File]::WriteAllText($key, $env:DECKETTE_SIGNING_KEY)
    rsign sign -W -s $key -x deckette.exe.minisig deckette.exe
    Remove-Item $key
    rsign verify -P RWRizKjrdLN1xJ+r4S2DbCrWDMN+QqHKpsRaT/phA13Zmr2CUmgVGtDM -x deckette.exe.minisig deckette.exe
```

Contrôle local d'un exe signé avec la clé intégrée :

```sh
cd src-tauri
DECKETTE_EXE=../deckette.exe cargo test signed_file -- --ignored   # lit deckette.exe.minisig à côté
```
