# CI- und Release-Workflows (Vorlagen)

Die Workflows liegen hier als **Vorlagen** (Design 006). Wer sie einschaltet, entscheidet Marc – ein Workflow läuft
auf seinem GitHub-Konto. Vorbild: Files and Folders (`docs/ci/`, Design 017).

**Stand 01.12.2026:** `release.yml` ist auf Marcs Auftrag eingeschaltet (`.github/workflows/release.yml`, gleicher
Inhalt wie die Vorlage – beide zusammen ändern). `ci.yml` ist weiter nur Vorlage.

| Vorlage | Ziel im Repo | Zweck |
|---|---|---|
| [`ci.yml`](ci.yml) | `.github/workflows/ci.yml` | Frontend (Versionen, Skript-Tests, Format, Lint, Tests, Build) auf Linux + Rust (fmt, clippy, Tests) auf **ubuntu, macOS, Windows** – bei jedem Push auf `main` und jedem Pull Request |
| [`release.yml`](release.yml) | `.github/workflows/release.yml` | Pakete je OS mit `tauri-apps/tauri-action`, als **Entwurf** eines GitHub-Releases; von Hand oder per Tag `v*` |

## Übernehmen

```bash
mkdir -p .github/workflows
cp docs/ci/ci.yml .github/workflows/ci.yml
cp docs/ci/release.yml .github/workflows/release.yml
git add .github/workflows && git commit -m "ci: checks on three systems, release workflow (from docs/ci)"
git push
```

Danach in GitHub:

1. **Actions → CI** abwarten. Beim ersten Lauf ist mit **Fehlern unter Windows und Linux** zu rechnen: Der Code
   hinter `cfg` (Prozessgruppen bzw. Job Objects, Schlüsselbund je System, `explorer`/`xdg-open`, Klonen von
   Dateien) wurde nur auf dem Mac gebaut. Viele Tests laufen nur unter Unix (Fake-Programme sind Shell-Skripte).
2. **Actions → Release → Run workflow** (Branch `main`, „draft“ angehakt; `ref` = der Tag, der gebaut werden soll,
   z. B. `v0.2.0` – leer baut den Branch). Von der Kommandozeile:
   `gh workflow run release.yml --ref main -f ref=v0.2.0 -f draft=true`. Ergebnis: ein Release-**Entwurf** mit
   `.dmg`/`.app.tar.gz` (macOS universal), `.msi` + `-setup.exe` (Windows), `.deb`, `.rpm`, `.AppImage` (Linux).
   Nichts ist veröffentlicht, bis der Entwurf von Hand freigegeben wird.
3. Ohne Signatur-Secrets sind die Pakete **unsigniert** (Hinweise für Nutzer: README „Installation“). Secrets und
   Ablauf: [`../release.md`](../release.md).

## Was die Vorlagen bewusst nicht tun

- keine Tags, keine automatische Veröffentlichung (Entwurf; ein Tag-Build prüft nur, dass Tag = Version in
  `package.json`)
- keinen Updater
- keine Release-Builds in der normalen CI (zu langsam; Pakete baut nur `release.yml`)
- yt-dlp, ffmpeg und whisper.cpp werden weder installiert noch gebündelt

## Lokal nachstellen

```bash
pnpm version:check          # package.json ↔ tauri.conf.json ↔ Cargo.toml/Cargo.lock
pnpm scripts:test           # Tests der Skripte unter scripts/
pnpm check                  # alles, was die CI prüft (und `notices:check`)
pnpm tauri:build:mac        # .app und .dmg für diesen Mac
```
