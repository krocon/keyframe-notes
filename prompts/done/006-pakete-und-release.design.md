# Design 006: Pakete und Release

> **Status:** freigegeben durch Marcs Auftrag vom 01.12.2026 („selbständig fertig machen“) · **Auftrag:**
> [006-pakete-und-release.md](006-pakete-und-release.md) · **Branch:** `feat/pakete`
> Vorbild: Files and Folders, Design 017 (`prompts/done/017-release-distribution.design.md`).

## Entscheidungen

| | Frage | Entscheidung |
|---|---|---|
| E1 | Version | **0.2.0** – seit 0.1.0 kamen Whisper, lokale Dateien, Bearbeiten und die Bildsprache dazu. Weiter `0.x`: Windows und Linux sind nie gelaufen, die Abnahme im echten Fenster steht aus |
| E2 | Icon | Ein Stapel Slides über einer Zeitleiste mit drei Keyframes (◆), auf dem Blau-Violett-Verlauf der Akzentfarbe; Form eines macOS-Icons (abgerundetes Quadrat 824 px mit Rand). Gezeichnet von einem Skript mit ImageMagick (`src-tauri/icons/source/make-icon.sh`) – die Quelle ist damit Text im Repo; `pnpm tauri icon` macht daraus alle Größen. Ein erster Entwurf, den Marc ersetzen kann |
| E3 | Notices | `scripts/notices.mjs` aus Files and Folders (ohne neue Werkzeuge: `cargo metadata`, `pnpm licenses list --prod`, feste Texte unter `scripts/notices/`). Neu: Eine `THIRD-PARTY-NOTICES`-Datei **eines Pakets** zählt als Lizenzdatei – `editlicious-editor` liefert so die Lizenzen dessen, was in seiner WebAssembly-Engine steckt. `notices:check` läuft in `pnpm check` |
| E4 | Bundle | Ziele `app`, `dmg`, `nsis`, `msi`, `deb`, `rpm`, `appimage`. macOS ab 12.0, `hardenedRuntime`; Windows: NSIS für den Nutzer (ohne Admin), WebView2 per Bootstrapper, fester WiX-Upgrade-Code (UUIDv5 aus der Bundle-Id); Linux: Abschnitt `video`, AppImage ohne GStreamer. Die Notices als Ressource |
| E5 | Workflows | **Vorlagen** unter `docs/ci/` – nichts unter `.github/workflows/`. Ein aktiver Workflow läuft auf Marcs Konto und der Release-Workflow legt Entwürfe an; das schaltet er selbst ein |
| E6 | Updater, Signierung | Später. Dokumentiert in `docs/release.md`; ohne Zertifikate sind die Pakete unsigniert |
| E7 | Release | Vorbereitet, nicht ausgeführt: Version gesetzt, Notizen erzeugbar, Paket lokal gebaut. **Kein Tag, kein GitHub-Release** – das ist Marcs Schritt |
| E8 | Phasen | Skripte + Tests, Icon + Bundle, echter Build auf dem Mac, Doku – zusammen |

## Verträge

### Skripte (`package.json`)

| Skript | Was |
|---|---|
| `notices`, `notices:check` | `THIRD-PARTY-NOTICES.txt` schreiben bzw. prüfen |
| `release:notes` | Markdown aus den Commits seit dem letzten Tag |
| `tauri:build:mac` | `tauri build --bundles app,dmg` |
| `icon` | `make-icon.sh` + `tauri icon` |
| `check` | wie bisher, dazu `notices:check` |

### Bundle (`src-tauri/tauri.conf.json`)

```json
"targets": ["app", "dmg", "nsis", "msi", "deb", "rpm", "appimage"],
"resources": { "../THIRD-PARTY-NOTICES.txt": "THIRD-PARTY-NOTICES.txt" },
"macOS":   { "minimumSystemVersion": "12.0", "hardenedRuntime": true, "signingIdentity": null, "dmg": { … } },
"windows": { "webviewInstallMode": { "type": "downloadBootstrapper" },
             "wix": { "language": "en-US", "upgradeCode": "<UUIDv5(io.github.krocon.keyframenotes)>" },
             "nsis": { "installMode": "currentUser", "languages": ["English", "German"] } },
"linux":   { "deb": { "section": "video" }, "rpm": { "release": "1" }, "appimage": { "bundleMediaFramework": false } }
```

## Tests

- `scripts/notices.test.mjs`, `scripts/release-notes.test.mjs` (aus Files and Folders, mit dem neuen Fall).
- `pnpm check` mit `notices:check`.
- Echt auf dem Mac: `pnpm tauri:build:mac`; `.app` startet (Prozess läuft, Fenstertitel); `Info.plist`:
  Version, Bundle-Id, Mindestversion; `Contents/Resources/THIRD-PARTY-NOTICES.txt` vorhanden; `icon.icns` neu.

## Fortschritt

- [x] Skripte, Icon, Bundle: `scripts/notices.mjs` und `scripts/release-notes.mjs` (aus Files and Folders, angepasst)
      mit 9 neuen Skript-Tests (18 gesamt); `THIRD-PARTY-NOTICES.txt` (462 Crates, 10 npm-Pakete, Font Awesome;
      rund 30 000 Zeilen); `make-icon.sh` + `pnpm icon`; Bundle-Ziele und Einstellungen je System; Version 0.2.0.
- [x] Build auf dem Mac (`pnpm tauri:build:mac`, 01.12.2026, Apple Silicon, mit dem Stand nach dem Review 005):
      `Keyframe Notes.app` (18,6 MiB) und `Keyframe Notes_0.2.0_aarch64.dmg` (6,6 MiB, UDZO).
      Nachgesehen: `Info.plist` nennt 0.2.0, `io.github.krocon.keyframenotes`, Mindestversion 12.0 und `icon.icns`;
      `Contents/Resources/THIRD-PARTY-NOTICES.txt` liegt im Paket; Signatur ad hoc (kein Zertifikat). Die App aus
      dem Paket gestartet: Prozess läuft, Fenster „Keyframe Notes“ 1080 × 721 (über die Fensterliste des Systems),
      danach beendet. **Nicht gesehen:** der Inhalt des Fensters (kein Bildschirmzugriff), das Öffnen des `.dmg` im
      Finder, Gatekeeper auf einem fremden Rechner. **Nicht gebaut:** Windows und Linux.
- [x] Doku (`README` „Installation“, `docs/release.md`, `docs/ci/README.md`, `docs/architecture.md` A16,
      `CLAUDE.md`, `TODO.md`), `pnpm check` grün mit `notices:check`. Kein eigenes Review: keine neue Logik in der
      App – Skripte mit Tests, Konfiguration, Doku; die Skripte sind in Files and Folders im Einsatz.
- [x] Tag `v0.2.0` (annotiert, auf `b12c80d`) auf Marcs Ja vom 01.12.2026 angelegt und gepusht. Kein Workflow ist
      aktiv, also baut der Tag nichts.
- [x] Release mit der GitHub-CI gebaut (Marcs Auftrag vom 01.12.2026): `release.yml` eingeschaltet, mit der
      Eingabe `ref` (welcher Tag gebaut wird). Lauf [46724905539](https://github.com/krocon/keyframe-notes/actions/runs/46724905539) für `v0.2.0`: `check`, Windows, Linux und
      macOS (universal) grün – der Code hinter `cfg(windows)` und für Linux übersetzt beim ersten Versuch.
      Entwurf „Keyframe Notes v0.2.0“ (Vorabversion) mit sieben Dateien: `.dmg` 13,6 MB und `.app.tar.gz` (universal),
      `-setup.exe` 5,2 MB, `.msi` 6,9 MB, `.deb` 7,7 MB, `.rpm` 7,7 MB, `.AppImage` 85,7 MB. Notizen aus
      `scripts/release-notes.mjs` in den Entwurf geschrieben. **Nicht geprüft:** ob die Windows- und Linux-Pakete
      starten.
- [ ] **Entwurf veröffentlichen: Marcs Schritt.**
