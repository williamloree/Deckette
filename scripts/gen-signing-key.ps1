# Generates the update-signing key pair (minisign format, ed25519) OUTSIDE the repo.
# Private key: %USERPROFILE%\.deckette-signing\deckette.key (never commit, never print).
# Public key:  %USERPROFILE%\.deckette-signing\deckette.pub -> its last line goes into
#              src-tauri/src/updater.rs (PUBLIC_KEY).
# Needs rsign2: cargo install rsign2 --locked --version 0.6.7
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:USERPROFILE '.deckette-signing'
$key = Join-Path $dir 'deckette.key'
$pub = Join-Path $dir 'deckette.pub'
if (Test-Path $key) { throw "$key already exists: not overwriting it." }
New-Item -ItemType Directory -Force $dir | Out-Null
# Passwordless so the release workflow can sign unattended; the GitHub secret protects it.
& rsign generate -W -c 'deckette update signing key' -p $pub -s $key
if ($LASTEXITCODE -ne 0) { throw 'rsign generate failed' }
# Owner-only access on the private key.
icacls $key /inheritance:r /grant:r "${env:USERNAME}:(R,W)" | Out-Null
Write-Host "Public key : $pub"
Write-Host "Private key: $key (goes into the GitHub secret DECKETTE_SIGNING_KEY, see docs/signature.md)"
