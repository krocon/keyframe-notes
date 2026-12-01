# Prompt 006: Pakete und Release

> **Slug:** `pakete` · **Branch:** `feat/pakete` · **Braucht:** 001 · **Umfang:** M
> Zuerst `prompts/000-arbeitsweise.md` und `CLAUDE.md` lesen. Auftrag von Marc (01.12.2026): „mache die prompts
> selbständig fertig bis einschliesslich prompt 006, merge immer alles in den main“ – der Haltepunkt nach Phase 1
> entfällt, das Design-Dokument wird trotzdem geschrieben.
> Vorlage: Files and Folders, `prompts/done/017-release-distribution.md` (+ Design), `scripts/notices.mjs`,
> `scripts/release-notes.mjs`, `docs/ci/`, `docs/release.md`.

---

## Auftrag

Keyframe Notes lässt sich bisher nur aus dem Quelltext starten. Dieser Prompt macht daraus **Pakete je
Betriebssystem** und einen wiederholbaren **Weg zum Release**:

1. **Pakete:** Bundle-Konfiguration für macOS (`.app`, `.dmg`), Windows (`-setup.exe`, `.msi`) und Linux (`.deb`,
   `.rpm`, `.AppImage`). Auf Marcs Mac wird das macOS-Paket wirklich gebaut und angesehen.
2. **App-Icon:** ein eigenes Icon statt des Platzhalters, erzeugt aus einer Quelle im Repo.
3. **`THIRD-PARTY-NOTICES.txt`:** die Lizenztexte von allem, was im Paket steckt (Crates, npm-Pakete, Font
   Awesome) – erzeugt, geprüft (`pnpm check`) und als Ressource im Paket.
4. **CI-Vorlagen:** Workflows für Prüfen (drei Betriebssysteme) und Release (Entwurf mit Paketen) als **Vorlagen**
   unter `docs/ci/` – Marc übernimmt sie selbst.
5. **Release:** Version, Release-Notizen aus den Commits, Checkliste (`docs/release.md`), Hinweise für unsignierte
   Pakete im README. **Kein Tag, kein GitHub-Release ohne Marcs ausdrückliches Ja.**

## Ausgangslage

- `tauri.conf.json`: Bundle aktiv, Ziele `app` und `dmg`, Icons aus einem Platzhalter
  (`src-tauri/icons/source/app-icon.png`). Version 0.1.0 aus `package.json` (`scripts/version.mjs`).
- Externe Programme (yt-dlp, ffmpeg, whisper-cli) werden **nie gebündelt** (`docs/architecture.md` A2) – das gilt
  auch für die Pakete.
- Signieren und Notarisieren: keine Zertifikate vorhanden. Die Pakete sind unsigniert.

## Regeln

- Nichts wird veröffentlicht, getaggt oder hochgeladen. Der Release ist am Ende **vorbereitet**.
- Die Vorlagen unter `docs/ci/` laufen nicht von selbst; `.github/workflows/` bleibt leer.
- Neue Skripte kommen mit Tests (`node --test`) und ohne neue Abhängigkeiten aus.
- Lizenztexte werden nicht abgetippt, sondern aus den Paketen gelesen; was kein Paket ist (Font Awesome), liegt als
  feste Datei unter `scripts/notices/`.

## Entscheidungsfragen (im Design beantworten)

1. Welche Version bekommt der Stand nach 002–005?
2. Wie sieht das Icon aus, und woraus wird es erzeugt?
3. Wie entsteht `THIRD-PARTY-NOTICES.txt` – und was ist mit den Dateien des Editors (`editlicious/`)?
4. Welche Bundle-Ziele und Einstellungen je System (WebView2, Upgrade-Code, Mindestversion)?
5. Aktive Workflows oder Vorlagen?
6. Updater und Signierung – jetzt oder später?

## Tests

- `node --test`: Notices (Abhängigkeitsgraph, Gruppierung, `--check`), Release-Notizen (Gruppen nach Conventional
  Commits).
- `pnpm check` enthält `notices:check`.
- Echt: `pnpm tauri build --bundles app,dmg` auf dem Mac; `.app` startet; `Info.plist` nennt die Version; die
  Notices liegen im Paket; das Icon ist das neue.

## Akzeptanzkriterien

1. `pnpm tauri build --bundles app,dmg` erzeugt `.app` und `.dmg` mit eigenem Icon und der Version aus
   `package.json`.
2. `THIRD-PARTY-NOTICES.txt` ist aktuell (`pnpm notices:check`) und im Paket.
3. `docs/ci/ci.yml` und `docs/ci/release.yml` liegen vor und sind erklärt; `docs/release.md` nennt die Schritte.
4. README erklärt Installation und den Umgang mit unsignierten Paketen.
5. `pnpm check` grün. Nichts ist getaggt oder veröffentlicht.

## Nicht in diesem Prompt

- Signieren, Notarisieren, Updater, Paketquellen (Homebrew, winget, Flathub).
- Pakete für Windows und Linux wirklich bauen (geht nur dort bzw. in der CI).
