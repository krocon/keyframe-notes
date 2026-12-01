# CLAUDE.md – Keyframe Notes

> Leitfaden für Claude (und Menschen) zur Arbeit an **Keyframe Notes**: einer Desktop-App, die aus YouTube-Videos
> je Video einen Ordner mit normalen Dateien macht – Video, Slides (Standbilder), Sprechtext, Zusammenfassung und
> ein Prompt für ein neues Video in derselben Art.
> Autor: Marc Kronberg · Repo: https://github.com/krocon/keyframe-notes · MIT
>
> Stack: Tauri 2 + Angular 22 (zoneless, Signals, OnPush, Standalone) + Rust (Edition 2024). Tabellen sind
> **GuiExpert Tables**, mehrzeilige Text- und Editierfelder **editlicious-editor**. Schwesterprojekt und Vorlage:
> Files and Folders (`/Users/marckronberg/WebstormProjects/files-and-folders-tauri`, gleicher Autor, MIT).

---

## 1. Stand

- **Prompt 001, Phase 1a (Gerüst) ist fertig:** Fenster mit Titel, Version und dem Status der externen Werkzeuge
  (yt-dlp, ffmpeg, JavaScript-Laufzeit: gefunden?, Version, Pfad, durchsuchte Ordner). `pnpm check` ist grün.
- **Phase 1b (Design-Dokument)** liegt auf dem Branch `feat/durchstich` (Messungen am Testvideo, Verträge):
  `prompts/001-projekt-und-durchstich.design.md`. Vor Phase 2 braucht es Marcs Freigabe.
- Noch nicht gebaut: Liste der Videos, Pipeline, Einstellungen, KI-Stufen – alles Inhalt von Prompt 001 ab Phase 2.
- Weiterentwicklung über **Feature-Prompts** in `prompts/` (Index und Reihenfolge: `prompts/README.md`, gemeinsame
  Regeln: `prompts/000-arbeitsweise.md`). Offene Punkte: `TODO.md`.

## 2. Befehle (Root, pnpm 10 über `packageManager`, Node ≥ 22.22.3, Rust stable ≥ 1.93)

| Zweck | Befehl |
|---|---|
| Install | `pnpm install` |
| App starten (Dev) | `pnpm tauri dev` (Angular-Dev-Server auf Port **1421** + Fenster) |
| Nur Frontend im Browser | `pnpm start` (kein Backend → Hinweis „desktop backend is not available“) |
| Frontend-Tests | `pnpm test` (Vitest + jsdom, über `ng test`), `pnpm test:watch` |
| Lint / Format | `pnpm lint`, `pnpm format`, `pnpm format:check` |
| Frontend-Build | `pnpm build` |
| Rust | `pnpm rust:fmt`, `pnpm rust:lint` (clippy `-D warnings`), `pnpm rust:test` |
| Skript-Tests | `pnpm scripts:test` (`node --test`: Version, Architekturregeln) |
| Version | `pnpm version:check`, `pnpm version:set X.Y.Z` (Quelle `package.json`) |
| Alles prüfen | `pnpm check` |
| Debug-Build | `pnpm tauri build --debug --no-bundle` |

Nicht ausführbare Checks im Abschlussbericht mit Grund nennen. Port 1421, damit Files and Folders (1420) daneben
laufen kann.

**Externe Programme** (werden nur gefunden, nie geladen, installiert oder aktualisiert): `yt-dlp`, `ffmpeg`,
`deno` (oder `node`) – auf Marcs Mac unter `/opt/homebrew/bin`. Probeläufe mit echten Videos schreiben nach
`.work/` (gitignored), nie ins Repo.

## 3. Layout

```
src/                         Angular 22 (zoneless, Signals, OnPush, Standalone)
  app/app.ts                 Fenster: Titelzeile + (vorerst) Werkzeugstatus
  app/core/error/            AppError { code, message, path }, toAppError, describeAppError/errorText, Texte
  app/core/about/            AboutApi (get_app_info), DTO
  app/core/tools/            ToolsApi (tool_status), DTOs, ToolsStore (Root: Bericht, `ready`, veraltete Antworten)
  app/core/i18n/             Laufzeit-i18n: translatable() (Proxy auf das Sprach-Signal); Kataloge je Feature
                             `*-texts.ts` (en) + `*-texts.de.ts`, Vollständigkeit: catalogs.spec.ts
  app/features/tool-status/  Anzeige der Werkzeuge (was fehlt, wo gesucht wurde, „Erneut suchen“)
  assets/font-awesome-4.5.0/ Font Awesome 4.5.0 (Fonts + CSS)
  testing/                   Fake{About,Tools}Api (nie im Produktivcode importieren)
  styles.css                 Design-Tokens hell/dunkel, `.btn`, `.sr-only`
src-tauri/                   Rust (Tauri 2)
  src/lib.rs                 Module, Builder, Registrierung der Commands
  src/commands.rs            dünne Command-Schicht (`blocking`, Test `command_rules`)
  src/error.rs               AppError { code, message, path } (serde snake_case)
  src/about.rs               Daten zur App (Version aus tauri.conf.json → package.json)
  src/tools/mod.rs           yt-dlp/ffmpeg/deno suchen, `--version` mit Zeitlimit, Bericht mit durchsuchten Ordnern
  src/tools/env.rs           `PATH` für die Suche: Standardorte (path_helper, Homebrew, ~/.local/bin …) > App-PATH
  src/platform/process.rs    Kindprozess in eigener Gruppe (setsid/killpg, Windows Job Object)
  capabilities/default.json  nur core:default
  icons/source/app-icon.png  Platzhalter-Icon (echtes Icon: Prompt 006)
scripts/                     version.mjs (eine Version), architecture.test.mjs (Regeln aus §4 am Quelltext)
docs/                        architecture.md (Entscheidungen, Herkunft übernommener Bausteine, Abhängigkeiten, CSP)
prompts/                     Feature-Prompts (000 Arbeitsweise, 001 Durchstich, README = Index)
skills/                      fremde Skill-Datei – nicht verändern
```

## 4. Architekturregeln (verbindlich)

- **Frontend spricht mit Rust nur über typisierte Fassaden** (`*Api` in `app/core/`). Komponenten und Stores rufen
  nie `invoke()`; Tests ersetzen die Fassade (`src/testing/Fake*Api`). `scripts/architecture.test.mjs` prüft das.
- **DTO-Vertrag:** Rust und TypeScript von Hand synchron (Kommentar „keep in sync“ an beiden Seiten); jede Änderung
  auf beiden Seiten + Test. Fehler immer als `AppError { code: snake_case, message, path }`; neue Codes in
  `error.rs`, `app-error.ts` und in beiden Textkatalogen.
- **Pfade sind opake Strings aus Rust.** Kein Split/Join im Frontend. Das Frontend nennt Artefakte **per Art**
  (`summary`, `transcript`, `slide` + Nummer), nie per Pfad. Rust setzt den Pfad aus TARGET + Targetname + festem
  Dateinamen zusammen.
- **Targetname** = genau eine Pfadkomponente, in Rust geprüft: nicht leer, kein Separator, kein `..`, keine
  Steuerzeichen, keine reservierten Windows-Namen, begrenzte Länge, in der Liste eindeutig (auch ohne
  Groß-/Kleinschreibung). Existiert der Ordner schon: nur weiterarbeiten, wenn darin ein Manifest mit **derselben
  URL** liegt; sonst Fehler `target_exists`. Ein fremder Ordner wird nie beschrieben oder geleert.
- **Externe Programme nur ohne Shell** mit Argument-Arrays aus Rust (jeder Wert als `--opt=wert`, genau eine
  geprüfte URL nach `--`). Das Frontend schickt nie ein Programm, einen Programmpfad oder ein Argument; es gibt kein
  freies Optionsfeld. yt-dlp und ffmpeg werden gefunden, **nie geladen, installiert oder aktualisiert**, und sie
  suchen keinen Helfer per bloßem Namen (`--ffmpeg-location`, `--no-js-runtimes` + die gefundene Laufzeit, `PATH`
  des Kindprozesses nur mit absoluten Ordnern).
- **Alles aus dem Netz ist feindlich:** Titel, Untertitel, Ausgaben von yt-dlp und ffmpeg, Antworten der KI. Jede
  Größe vor der Allokation begrenzen, nichts davon loggen, im UI nur als Text (Interpolation/`textContent`), nie
  `innerHTML`. Der Sprechtext steht in KI-Anfragen zwischen Zufallsmarken als Daten.
- **Netz nur auf Zutun des Nutzers:** „Namen vorschlagen“, „Start“. Vor der ersten Anfrage an einen KI-Anbieter
  zeigt ein Dialog, was wohin geschickt wird, und fragt einmal. Der Werkzeugstatus startet nur lokale Programme mit
  `--version`.
- **Schlüssel** nur im Schlüsselbund des OS, nie in Dateien, Events, Logs oder im Frontend nach dem Senden.
- **Lange Arbeit ist ein Job** mit Fortschritt über einen `tauri::ipc::Channel`, Abbruch-Token und Beenden der
  Prozessgruppe. **Commands sind nie synchron** (`async fn`, Test `commands::command_rules`); blockierende I/O in
  `spawn_blocking` (`commands::blocking`) oder eigenen Threads.
- **Jede Stufe der Pipeline** schreibt in eine Temp-Datei und benennt um; nach einem Abbruch gibt es keine halben
  Enddateien, ein neuer Start überspringt, was laut Manifest fertig ist.
- **Veraltete Antworten verwerfen** (Request-Sequenz wie in `ToolsStore.refresh`).
- **Sicherheit:** keine Tauri-Plugins mit breitem Dateisystem- oder Shell-Zugriff; jede Fähigkeit als schmaler,
  validierter Command. Bilder kommen über ein eigenes URI-Schema mit Tokens. CSP strikt; Ausnahmen stehen begründet
  in `docs/architecture.md`.
- **Texte** nur aus Katalogen (`*-texts.ts` + `*-texts.de.ts`, Englisch = Quelle), jeder Katalog in
  `catalogs.spec.ts`. Texte nie beim Laden eines Moduls in Konstanten kopieren. Fehler im UI über
  `errorText()`/`describeAppError()`, nicht über Rusts `message` allein.
- **Icons:** Font Awesome 4.5.0 (`src/assets/font-awesome-4.5.0/`).
- **Styling:** CSS mit nativem Nesting und Tokens aus `src/styles.css` (neue Tokens dort für hell **und** dunkel);
  kein SCSS, keine UI-Frameworks.
- **Neue Abhängigkeiten** (npm oder crates) nur mit Begründung in der Tabelle „Abhängigkeiten“ in
  `docs/architecture.md`.
- **Plattformcode** hinter `cfg` bzw. im Modul `platform/` mit gleicher Signatur je OS. Abgenommen wird vorerst nur
  macOS; der Code bleibt für Windows und Linux sauber.
- **Code aus Files and Folders** darf übernommen werden (kopieren und anpassen, nicht als Abhängigkeit); die
  Herkunft steht in `docs/architecture.md` und im Kopfkommentar der Datei.

## 5. Bibliotheken

### GuiExpert Table (jede Tabelle und jedes Raster – keine `<table>` von Hand)

- `@guiexpert/table` 1.1.119 + `@guiexpert/angular-table` 22.1.119, signal-native `TableSignalComponent`
  (`guiexpert-table-signal`, API per `[(tableApi)]="api"` mit `api = signal<TableApi | undefined>(undefined)`,
  verdrahtet in einem `effect()`).
- **Quelle jeder API-Aussage:** das Mono-Repo, lokal `/Users/marckronberg/WebstormProjects/video/2026/guiexpert-table/mono`,
  sonst https://github.com/guiexperttable/mono. Namen nicht raten. Vorbilder in Files and Folders:
  `src/app/features/jobs/job-table.ts`, `features/browser/file-list/table-bridge.ts`, `rename-editor.ts`.
- Fakten: Host braucht eine feste Höhe; neues `tableModel`/`tableOptions` = Neuaufbau (Zeilen mit `setRows` +
  `repaintHard()` tauschen); Renderer ohne Angular (`CellRendererIf`), Daten nie in `innerHTML`; Farben über
  `--ge-table-*` nur in `styles/ge-table-theme.css`; Table-API nur über eine Bridge-Klasse ansprechen. In jsdom
  rendert die Table kaum – Logik in Stores/Adaptern testen, Verhalten im echten Fenster prüfen.
- Lücken in der Table nicht hier umgehen: im Mono-Repo lösen oder dort als TODO vorschlagen und hier mit
  `// TODO(guiexpert): …` markieren.

### editlicious-editor (jedes mehrzeilige Text- oder Editierfeld)

- npm `editlicious-editor` 1.3.0 (MIT, Web Component `<editlicious-editor>`), Quelle lokal
  `/Users/marckronberg/WebstormProjects/editlicious/packages/editlicious-editor` (README dort lesen).
- Nur über die dünne Wrapper-Komponente `shared/text-view/` (einzige Stelle mit `CUSTOM_ELEMENTS_SCHEMA`); sie
  setzt Wert, Sprache, `readonly` und `scheme` aus den Tokens. Einzeilige Felder bleiben normale `<input>`.
- Engine-Dateien und CSP-Ausnahme (`'wasm-unsafe-eval'`, `worker-src 'self'`): Design 001 und
  `docs/architecture.md`.

## 6. Tests & Verifikation

- **Rust:** Unit-Tests neben dem Code (`#[cfg(test)]`), Dateisystem mit `tempfile`, externe Programme als
  Fake-Skripte (nur Unix). Reine Module ohne Tauri.
- **Angular:** Vitest (`*.spec.ts` neben dem Code), Stores mit `Fake*Api`, Komponenten für ihre Zustände (leer,
  läuft, fehlt, fertig, Fehler).
- **Ende-zu-Ende:** echte App (`pnpm tauri dev`), echtes Video; Screenshots im Bericht beschreiben.
- **Jeder Bugfix bekommt zuerst einen roten Test.**

## 7. Git & Zusammenarbeit

- Pro Prompt ein Branch `feat/<slug>` von `main`. Commits nach jeder grünen Phase (Conventional Commits), immer mit
  grünem `pnpm check` bzw. begründeter Ausnahme.
- **Kein Push ohne Marcs ausdrückliche Anweisung** (Design 001 E1), kein Force-Push, kein `git reset --hard`, kein
  Release. Fremde Änderungen nie verwerfen.
- `README.md`, `docs/architecture.md`, `prompts/README.md`, `TODO.md` bei relevanten Änderungen mitpflegen.

## 8. Lizenzen

- Eigene Lizenz: **MIT** (`LICENSE`, `package.json`, `Cargo.toml`, `bundle.license`).
- GuiExpert Table, editlicious-editor, Files and Folders: MIT, gleicher Autor.
- Font Awesome 4.5.0: Font SIL OFL 1.1, CSS MIT.
- yt-dlp (Unlicense, Binaries GPLv3+) und ffmpeg (LGPL/GPL) werden **nicht gebündelt** – der Nutzer installiert sie.
