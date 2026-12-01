# Release und Pakete

> Stand: Prompt 006 (Design: `prompts/done/006-pakete-und-release.design.md`). **Tags, GitHub-Releases, Signierung
> und Veröffentlichung nur mit Marcs ausdrücklicher Freigabe.** Vorbild: Files and Folders (`docs/release.md`).
> Lizenz: **MIT** (`LICENSE`, `license` in `Cargo.toml`/`package.json`, `bundle.license` in `tauri.conf.json`).

## Version – eine Quelle

| Datei | Version |
|---|---|
| `package.json` | **Quelle** (`"version"`) |
| `src-tauri/tauri.conf.json` | `"version": "../package.json"` – Tauri liest sie dort (App, Pakete) |
| `src-tauri/Cargo.toml`, `Cargo.lock` | Kopie, gesetzt von `scripts/version.mjs` |

```bash
pnpm version:set 0.3.0      # schreibt package.json, Cargo.toml, Cargo.lock (kein Commit, kein Tag)
pnpm version:check          # Teil von `pnpm check`; der Rust-Test `about::tests` prüft dasselbe
```

Sichtbar ist die Version als Tooltip des Knopfs „Einstellungen“ und im Manifest jedes Ordners (`app`).

## Ablauf eines Releases (Checkliste)

1. `main` ist grün (`pnpm check`; mit eingeschalteter CI: auf allen drei Systemen).
2. `pnpm version:set X.Y.Z`, `pnpm notices` (die Notices nennen keine eigene Version, aber neue Abhängigkeiten),
   `pnpm check`, Commit `chore: release X.Y.Z`.
3. Release-Notizen: `pnpm release:notes` (Conventional Commits seit dem letzten Tag, gruppiert: Breaking, Features,
   Fixes, Performance, Doku; `chore`/`test`/`ci` ausgeblendet).
4. Pakete bauen – lokal (`pnpm tauri:build:mac`) oder, mit eingeschaltetem Workflow, per Tag `vX.Y.Z` bzw.
   Actions → Release → Run workflow. Der Workflow legt einen **Entwurf** an.
5. Paket auf je einem Rechner pro System installieren und starten (s. „Prüfen“), Notizen einfügen, Entwurf
   veröffentlichen.

## Pakete je System (`tauri.conf.json` → `bundle`)

| System | Pakete | Einstellungen |
|---|---|---|
| macOS | `.app`, `.dmg` | `minimumSystemVersion` **12.0**, `hardenedRuntime`, Kategorie `Productivity`, DMG-Fenster 660 × 400. Lokal für die eigene Architektur; der Workflow baut universal (Apple Silicon + Intel) |
| Windows | `.msi` (WiX), `-setup.exe` (NSIS) | NSIS `installMode: currentUser` (keine Admin-Rechte), Englisch/Deutsch; WebView2 per Bootstrapper; feste WiX-`upgradeCode` (Updates ersetzen die alte Version) |
| Linux | `.deb`, `.rpm`, `.AppImage` | Abhängigkeiten (`libwebkit2gtk-4.1-0`, `libgtk-3-0`) ergänzt Tauri; Abschnitt `video`; AppImage ohne GStreamer |

Jedes Paket enthält `THIRD-PARTY-NOTICES.txt` (`bundle.resources`). **Nicht** enthalten sind yt-dlp, ffmpeg, eine
JavaScript-Laufzeit und whisper.cpp – die App findet sie auf dem Rechner des Nutzers (`docs/architecture.md` A2).

Gestartet und angesehen ist bisher nur das macOS-Paket (Design 006, „Fortschritt“). Windows und Linux baut der
Release-Workflow (0.2.0: `.msi`, `-setup.exe`, `.deb`, `.rpm`, `.AppImage` – alle grün); installiert und gestartet
hat sie noch niemand.

## Lizenzen der Bestandteile

```bash
pnpm notices                # schreibt THIRD-PARTY-NOTICES.txt
pnpm notices:check          # Teil von `pnpm check`: scheitert, wenn die Datei nicht mehr stimmt
```

`scripts/notices.mjs` liest die Crates aus `cargo metadata` (normale Abhängigkeiten, alle Zielsysteme – eine
Obergrenze), die npm-Pakete aus `pnpm licenses list --prod` und feste Texte aus `scripts/notices/` (Font Awesome).
Gleiche Lizenztexte stehen einmal, mit allen Bestandteilen, die sie nutzen. Der Editor (`editlicious-editor`)
bringt eine eigene `THIRD-PARTY-NOTICES.txt` für seine Engine mit – sie wird übernommen.

## Signierung und Notarisierung (vorbereitet, nicht eingerichtet)

Ohne Secrets baut `release.yml` **unsignierte** Pakete. Folgen für Nutzer: README „Installation“.

| System | Was es braucht | Secrets für `release.yml` |
|---|---|---|
| macOS | Apple Developer Program, Zertifikat **Developer ID Application**, Notarisierung | `APPLE_CERTIFICATE` (+ `_PASSWORD`), `APPLE_SIGNING_IDENTITY`, dazu entweder `APPLE_ID`/`APPLE_PASSWORD`/`APPLE_TEAM_ID` oder `APPLE_API_ISSUER`/`APPLE_API_KEY`/`APPLE_API_PRIVATE_KEY` |
| Windows | Code-Signing-Zertifikat (`.pfx`) | `WINDOWS_CERTIFICATE` (base64), `WINDOWS_CERTIFICATE_PASSWORD` |
| Linux | nichts nötig | – |

Schritt für Schritt (für beide Apps gleich): Files and Folders, `docs/macos-signing.md`.

Ein unsigniertes Paket hat auf dem Mac eine Nebenwirkung für **diese** App: Der Schlüsselbund bindet den Zugriff auf
den API-Schlüssel an die Signatur. Nach jedem neuen Build fragt macOS erneut, ob „Keyframe Notes“ auf den Eintrag
zugreifen darf.

## Updater (bewertet, nicht eingeschaltet)

`tauri-plugin-updater` bräuchte ein Schlüsselpaar (`pnpm tauri signer generate`), `plugins.updater.pubkey`,
`bundle.createUpdaterArtifacts`, die `latest.json` aus dem Workflow und die Fähigkeit `updater:default`. Sinnvoll
erst mit signierten und notarisierten Paketen; bis dahin lädt man neue Versionen von der Release-Seite.

## Prüfen

- macOS: `.dmg` öffnen, App nach „Programme“ ziehen, mit Rechtsklick → „Öffnen“ starten. Werkzeugstatus zeigt
  yt-dlp und ffmpeg (gefunden über die Standardorte – eine App aus dem Finder hat nur einen kleinen `PATH`).
  Ein Video durchlaufen lassen. `THIRD-PARTY-NOTICES.txt` liegt in `Keyframe Notes.app/Contents/Resources/`.
- Windows: `-setup.exe` ohne Admin-Rechte installieren, starten; WebView2 wird bei Bedarf nachgeladen.
- Linux: `.deb` mit `apt install ./…deb`, `.AppImage` ausführbar machen und starten.
