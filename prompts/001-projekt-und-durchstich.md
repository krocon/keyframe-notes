# Prompt 001: Keyframe Notes – Projekt aufsetzen und erster Durchstich

> **Slug:** `durchstich` · **Braucht:** nichts (erstes Prompt des Projekts) · **Umfang:** XL
> **Repo:** <https://github.com/krocon/keyframe-notes.git> · **lokal:** `/Users/marckronberg/dev.nosync/keyframe-notes`
> **Autor:** Marc Kronberg · **Lizenz:** MIT (wie Files and Folders; in Phase 1 bestätigen lassen)
> **Stack:** Tauri 2 + Angular 22 (zoneless, Signals, OnPush, Standalone) + Rust · Tabellen: **GuiExpert Table** ·
> mehrzeilige Text- und Editierfelder: **editlicious-editor**
> Gearbeitet wird **lokal auf Marcs Mac** im Projektordner (Node, pnpm, cargo, yt-dlp, ffmpeg sind dort installiert).

---

## Auftrag (Marc, 01.12.2026)

Eine neue Desktop-App **Keyframe Notes**: Man gibt **mehrere YouTube-URLs** an und **für jede einen Targetnamen**.
Im **TARGET-Ordner** entsteht je URL ein **Unterordner mit dem Targetnamen**, und dort landen alle Artefakte:
das **Video**, die **Slides** (Standbilder der wichtigen Seiten), der **Sprechtext**, eine **Zusammenfassung** und
ein **Prompt, mit dem eine KI ein neues Video in derselben Art produzieren kann**.

Dieses Prompt setzt das Projekt auf und baut den **ersten Durchstich**: dünn, aber von der URL bis zu allen fünf
Artefakten durchgehend lauffähig.

## Ausgangslage (geprüft am 01.12.2026 auf Marcs Mac)

- Das Repo ist **leer**: `main` ohne Commits, `origin` zeigt auf GitHub. Vorhanden sind nur `.idea/` und
  `skills/system/run-workflow/SKILL.md`. Beides nicht verändern; die Skill-Datei lesen.
- Toolchain: Node v24.21.0, pnpm 10.28.0, cargo 1.100.0, yt-dlp 2026.11.23 und ffmpeg 9.1 unter `/opt/homebrew/bin`,
  ebenso `deno`. Die Claude-CLI liegt unter `~/.local/bin/claude`. **Whisper ist nicht installiert.**
- Testvideo: <https://www.youtube.com/watch?v=nxG2eBmGImE> (24,5 min, 1920×1080, VP9 + Opus). Die heruntergeladene
  Datei enthält **keine Untertitelspur**; ob YouTube Untertitel anbietet, ist ungeprüft.
- Ähnliche Produkte gibt es als Webdienst oder iOS-App (BibiGPT, Video2Slides, Video Notebook). Der Unterschied von
  Keyframe Notes: **lokale Desktop-App, die einen Ordner mit normalen Dateien schreibt**.

## Vorlage: Files and Folders

Das Schwesterprojekt liegt unter `/Users/marckronberg/WebstormProjects/files-and-folders-tauri` (gleicher Autor,
MIT). **Code darf von dort übernommen werden** – kopieren und anpassen, nicht als Abhängigkeit einbinden. Was
übernommen wurde, steht mit Herkunft in `docs/architecture.md`.

Zuerst dort lesen: `CLAUDE.md` (§4 Architekturregeln, §5 GuiExpert Table, §6 Tests), `prompts/000-arbeitsweise.md`,
`prompts/done/078-url-download.md` und `078-url-download.design.md` (yt-dlp ohne Shell).

| Baustein in Files and Folders | Wofür hier |
|---|---|
| `src-tauri/src/url_download/` (`urls.rs`, `args.rs`, `progress.rs`, `tools.rs`) | URLs prüfen, Argument-Array für yt-dlp, Fortschrittszeilen hinter einer Zufallsmarke, yt-dlp/ffmpeg/deno finden |
| `src-tauri/src/jobs/download.rs`, `jobs/tests_download.rs` | Job mit Abbruch, `child_env` (nur absolute `PATH`-Ordner), Tests mit Fake-Programm |
| `src-tauri/src/platform/process.rs`, `shell/env.rs` | Prozessgruppe beenden, Login-`PATH` einer GUI-App auf dem Mac |
| `src-tauri/src/duplicates/phash.rs` (`phash_of_grey`, `hamming`, `cluster`) | fast gleiche Bilder erkennen |
| `src-tauri/src/fs_atomic.rs`, `config_file.rs`, `settings.rs`, `session.rs` | atomar schreiben, Nutzerdateien feindlich lesen, Einstellungen mit Schema |
| `src-tauri/src/remote/credentials.rs`, `secret.rs` | Geheimnis im Schlüsselbund des OS (`keyring-core`), `Secret` ohne Serialize |
| `src-tauri/src/update_check.rs` | `reqwest` mit eigener rustls-Konfiguration, Antworten feindlich behandeln |
| `src-tauri/src/preview/` (Schema `fnfpreview`, Tokens) | Bilder über ein eigenes URI-Schema mit Tokens statt breitem Asset-Zugriff |
| `src/app/features/jobs/` (`job-table.ts`, `job-rows.ts`), `features/browser/file-list/` (`table-bridge.ts`, `rename-editor.ts`) | GuiExpert Table als Liste mit Fortschritt; Editieren in einer Zelle |
| `src/app/core/i18n/`, `core/theme/tokens.ts`, `src/styles.css`, `styles/ge-table-theme.css`, `styles/controls.css`, `shared/dialog/` | Texte zur Laufzeit (en/de), Tokens hell/dunkel, Table-Brücke, Controls, Dialoge |
| `src-tauri/src/commands.rs` (Test `command_rules`), `scripts/version.mjs`, `package.json`-Skripte | dünne Command-Schicht, eine Version, `pnpm check` |

## Bibliotheken (verbindlich)

- **GuiExpert Table:** `@guiexpert/table` 1.1.119 + `@guiexpert/angular-table` 22.1.119 (Stand Files and Folders),
  signal-native `TableSignalComponent` (`guiexpert-table-signal`, API per `[(tableApi)]`). Quelle jeder API-Aussage:
  `/Users/marckronberg/WebstormProjects/video/2026/guiexpert-table/mono` bzw. <https://github.com/guiexperttable/mono>.
  Namen nicht raten. Jede Tabelle und jedes Raster der App ist eine GuiExpert Table – keine `<table>` von Hand.
- **editlicious-editor** (npm, 1.3.0, MIT, Marcs Web Component `<editlicious-editor>`; Quelle lokal
  `/Users/marckronberg/WebstormProjects/editlicious/packages/editlicious-editor`, README dort lesen). Für jedes
  mehrzeilige Text- oder Editierfeld: Markdown-Artefakte ansehen, Produktionsvorgaben bearbeiten. Einzeilige Felder
  bleiben normale `<input>`. Zu klären und im echten Build zu prüfen:
  - Die Engine-Dateien (`worker-*.js`, `ed_wasm.js`, `ed_wasm_bg.wasm`) müssen im selben Ordner wie
    `editlicious-editor.js` ausgeliefert werden (Angular-`assets` oder `initEditlicious({ wasmUrl, glueUrl })`).
  - CSP: `script-src 'self' 'wasm-unsafe-eval'` und `worker-src 'self'`. Diese Ausnahme in `docs/architecture.md`
    begründen.
  - Angular: `CUSTOM_ELEMENTS_SCHEMA` nur in einer dünnen Wrapper-Komponente `shared/text-view/`, die Wert, Sprache,
    `readonly` und `scheme` aus den Tokens setzt. Der Rest der App benutzt nur den Wrapper.
- Sonst keine UI-Frameworks. CSS mit nativem Nesting und Tokens, kein SCSS. Jede weitere Abhängigkeit mit Begründung
  in die Tabelle „Abhängigkeiten“ in `docs/architecture.md`.

## Ziel

```
Keyframe Notes
 TARGET: [/Users/…/videoserien/series/ai/docs/ideen                              ] [Wählen…]

 Videos                                     [+ Zeile] [Aus Zwischenablage einfügen] [Namen vorschlagen]
 ┌───┬────────────────────────────────────────┬──────────────────────┬────────┬──────────────┬─────────┐
 │ # │ URL                                    │ Targetname           │ Dauer  │ Stufe        │ Fortschr│
 ├───┼────────────────────────────────────────┼──────────────────────┼────────┼──────────────┼─────────┤
 │ 1 │ https://www.youtube.com/watch?v=nxG2…  │ kein-agent-nur-ordner│ 24:28  │ Slides       │ ███░ 62%│
 │ 2 │ https://www.youtube.com/watch?v=…      │ zweites-video        │        │ wartet       │         │
 │ 3 │ htps://kaputt                          │                      │        │ URL ungültig │         │
 └───┴────────────────────────────────────────┴──────────────────────┴────────┴──────────────┴─────────┘
 3 Videos · 1 ungültig                                                   [Start]  [Abbrechen]  [Ordner zeigen]

 Ergebnis: kein-agent-nur-ordner      [ Slides | Mitschrift | Sprechtext | Zusammenfassung | Nachbau-Prompt ]
 ┌────────┬───────────┬──────────────────────────────────────────────────────────────────────────────┐
 │ Zeit   │ Bild      │ Text bis zum nächsten Slide                                                  │
 │ 00:42  │ [▣]       │ Ein Agent braucht zuerst einen Ort, an dem …                                 │
 └────────┴───────────┴──────────────────────────────────────────────────────────────────────────────┘
```

- **Oben** der TARGET-Ordner, **in der Mitte** die Liste der Videos als GuiExpert Table mit editierbaren Zellen
  „URL“ und „Targetname“, **unten** das Ergebnis der Zeile unter dem Cursor: Slides als GuiExpert Table, die vier
  Texte in je einem `<editlicious-editor>` (Markdown, Zeilenumbruch, im Durchstich `readonly`).
- „Aus Zwischenablage einfügen“ macht aus jeder Zeile mit einer URL eine Tabellenzeile. „Namen vorschlagen“ fragt
  die Titel per yt-dlp ab und schlägt daraus Targetnamen vor – **nur auf diesen Klick**, sonst geht nichts ins Netz.
- Eine Seite „Einstellungen“ (Dialog reicht): Werkzeugpfade, Sprachen, Slide-Parameter, KI-Anbieter und ein
  `<editlicious-editor>` für die **Produktionsvorgaben** (freier Markdown-Text, der jedem Nachbau-Prompt angehängt
  wird, z. B. Marcs Regeln aus `videoserien/CLAUDE.md`).

### Ordner je Video

```
TARGET/<targetname>/
  keyframe-notes.json     Manifest (Schema v1): URL, Video-Id, Titel, Kanal, Dauer, Sprache, Stufen mit Zustand,
                          Werkzeugversionen, Parameter der Slide-Erkennung, Zeitpunkte
  video.<ext>             fester Name – nie ein Titel aus dem Netz als Dateiname
  subtitles.<lang>.vtt    Rohdaten der Untertitel
  slides/0001_00-00-42.jpg …   laufende Nummer + Zeitstempel
  slides/slides.json      je Slide: Nummer, Zeit, Datei, Hash, Dauer der Standzeit
  transcript.json         Segmente { start, end, text }
  transcript.md           Sprechtext in Absätzen mit Zeitstempeln
  notes.md                Mitschrift: je Slide das Bild und der Text bis zum nächsten Slide (ohne KI erzeugt)
  summary.md              Zusammenfassung (KI)
  remake-prompt.md        Prompt für ein neues Video in derselben Art (KI)
  ai/summary.request.md, ai/remake.request.md   was an die KI geschickt wurde bzw. würde
```

## Pipeline (ein Job je Zeile, Stufen der Reihe nach)

Jede Stufe schreibt in eine Temp-Datei und benennt um, trägt ihr Ergebnis ins Manifest ein und wird beim nächsten
Start **übersprungen, wenn ihr Artefakt laut Manifest fertig ist** (Fortsetzen nach Abbruch oder Fehler). Im
Durchstich läuft ein Video nach dem anderen.

1. **`probe`** – yt-dlp mit `--skip-download`: Id, Titel, Kanal, Dauer, Sprache als JSON-Werte hinter der
   Zufallsmarke (wie `url_download::args`). Ergebnis ins Manifest.
2. **`download`** – yt-dlp ohne Shell. Argumente baut nur Rust: jeder Wert als `--opt=wert`, genau eine geprüfte
   URL nach `--`, feste Namensvorlage `video.%(ext)s`, `--no-playlist`, `--ffmpeg-location`, `--no-js-runtimes` plus
   die gefundene Laufzeit, Arbeitsordner = Unterordner des Videos. Höchstens 1080p (Einstellung `download.maxHeight`).
3. **`transcript`** – im Durchstich aus den **YouTube-Untertiteln** (`--write-subs --write-auto-subs`, Format VTT).
   Reiner Parser `transcript/vtt.rs`: automatische Untertitel wiederholen Zeilen rollierend, das muss entdoppelt
   werden (Testdaten aus dem Testvideo, gekürzt). Gibt es keine Untertitel, endet die Stufe mit `missing` und dem
   Grund `no_subtitles`; die KI-Stufen melden dann `skipped`. Die Schnittstelle so schneiden, dass Whisper (Prompt
   002) als zweite Quelle dazukommt, ohne die Pipeline umzubauen.
4. **`slides`** – Empfehlung (in Phase 1 am Testvideo gegen die Alternative messen):
   - ffmpeg liefert ein Bild je Sekunde, klein und grau, als Rohdaten auf stdout
     (`fps=1`, `scale` auf die Größe, die `phash_of_grey` erwartet, `format=gray`, `-f rawvideo`).
   - Rust rechnet je Bild einen pHash und bildet **stabile Abschnitte**: aufeinanderfolgende Bilder mit kleinem
     Hamming-Abstand. Reine Funktion `segments(hashes, threshold, min_dwell)`, voll unit-getestet.
   - Je Abschnitt, der mindestens `slides.minDwellSeconds` steht, wird ein Bild **kurz vor dem Ende** des Abschnitts
     in voller Auflösung geholt. Grund: Folien bauen sich auf; das letzte Bild vor dem Wechsel zeigt die fertige
     Seite, das erste nach dem Wechsel oft eine halbe Animation.
   - Kehrt dieselbe Seite später wieder, bleibt nur das erste Vorkommen (`cluster`). Obergrenze `slides.max`.
   - Alternative zum Vergleich: ffmpegs Szenenfilter `select='gt(scene,T)'`.
5. **`notes`** – ohne KI: `notes.md` ordnet jedem Slide den Text bis zum nächsten Slide zu (relative Bildpfade).
6. **`summary`** und 7. **`remakePrompt`** – KI, siehe nächster Abschnitt.

## KI-Stufen

- Eine Schnittstelle `AiProvider` mit genau einer Fähigkeit: **Text (optional mit Bildern) hinein, Text heraus –
  ohne Werkzeuge**. Anbieter im Durchstich:
  - `off` (Default): Die Stufe schreibt nur `ai/*.request.md` und meldet `needsAi`. So ist die Pipeline ohne Konto
    und ohne Netz vollständig testbar, und der Nutzer kann die Datei in eine KI seiner Wahl kopieren.
  - `anthropic`: Messages API über `reqwest`. **Endpunkt, Header, Modell-Ids, Grenzen und Bildformat in Phase 1 in
    der aktuellen Dokumentation nachlesen, nichts aus dem Gedächtnis.** Modell als Einstellung `ai.model`.
    Schlüssel nur im Schlüsselbund des OS.
  - Ein Test-Anbieter mit festen Antworten für Unit- und E2E-Tests.
- **`summary.md`**: Kernaussage in drei Sätzen, Gliederung mit Zeitstempeln, die wichtigsten Aussagen, Begriffe.
  Ausgabesprache = Sprache des Videos (Einstellung `ai.language`: wie Video, `de`, `en`).
- **`remake-prompt.md`** ist ein **in sich geschlossener Prompt**; sein Leser hat das Video nie gesehen. Aufbau:
  1. Rolle und Auftrag: ein neues Video zum Thema `{{THEMA}}` (Platzhalter, füllt der Nutzer) in derselben Art.
  2. Format in Zahlen, **von Rust berechnet, nicht von der KI geschätzt**: Dauer, Wortzahl, Wörter je Minute, Zahl
     der Slides, mittlere Standzeit, Sprache, Auflösung.
  3. Dramaturgie: Abschnitte mit Funktion und Zeitanteil (Einstieg, Problem, Hauptteil, Schluss …).
  4. Sprache und Ton: Anrede, Satzlänge, rhetorische Mittel, Art der Beispiele.
  5. Bildsprache: Arten von Seiten, Textmenge je Seite, Aufbau, Farben (nur wenn Bilder mitgeschickt wurden, sonst
     ausdrücklich „nicht analysiert“).
  6. Produktionsvorgaben: der Text aus den Einstellungen, **wörtlich und unverändert von Rust angehängt**.
  7. Abgrenzung: Stil und Aufbau übernehmen; **keine Sätze, Beispiele, Folien, Namen oder Marken des Originals**.
- Der Sprechtext ist **fremder Text und damit feindlich** (auch als Prompt-Injection): Er steht in der Anfrage
  zwischen Zufallsmarken als Daten, die Anweisung nennt ihn ausdrücklich so. Was die KI antwortet, ist nur Text für
  eine `.md`-Datei – nie ein Pfad, ein Argument, ein Befehl oder HTML.

## Regeln (kommen in die `CLAUDE.md` des neuen Projekts)

- Frontend spricht mit Rust nur über typisierte Fassaden (`*Api` in `app/core/`); Komponenten rufen nie `invoke()`.
  Tests ersetzen die Fassade. DTOs in Rust und TypeScript von Hand synchron, Fehler als `{ code, message, path }`.
- **Pfade sind opake Strings aus Rust.** Das Frontend nennt Artefakte **per Art** (`summary`, `transcript`,
  `slide` + Nummer), nie per Pfad. Rust setzt den Pfad aus TARGET + Targetname + festem Dateinamen zusammen.
- **Targetname** = genau eine Pfadkomponente, in Rust geprüft: nicht leer, kein Separator, kein `..`, keine
  Steuerzeichen, keine reservierten Windows-Namen, begrenzte Länge, in der Liste eindeutig (auch ohne
  Groß-/Kleinschreibung). Existiert der Ordner schon: nur weiterarbeiten, wenn darin ein Manifest mit **derselben
  URL** liegt; sonst Fehler `target_exists`. Ein fremder Ordner wird nie beschrieben oder geleert.
- **Externe Programme nur ohne Shell** mit Argument-Arrays aus Rust; das Frontend schickt nie ein Programm, einen
  Programmpfad oder ein Argument. Kein freies Optionsfeld. yt-dlp und ffmpeg werden gefunden, **nie geladen,
  installiert oder aktualisiert**, und sie suchen keinen Helfer per bloßem Namen.
- **Alles aus dem Netz ist feindlich:** Titel, Untertitel, Ausgaben von yt-dlp und ffmpeg, Antworten der KI. Jede
  Größe vor der Allokation begrenzen, nichts davon loggen, im UI nur als Text (`textContent`), nie `innerHTML`.
- **Netz nur auf Zutun des Nutzers:** „Namen vorschlagen“, „Start“. Vor der ersten Anfrage an einen KI-Anbieter
  zeigt ein Dialog, was wohin geschickt wird (Sprechtext, ggf. Bilder), und fragt einmal.
- **Schlüssel** nur im Schlüsselbund, nie in Dateien, Events, Logs oder im Frontend nach dem Senden.
- Lange Arbeit ist ein **Job** mit Fortschritt über einen `tauri::ipc::Channel`, Abbruch-Token und Beenden der
  Prozessgruppe. Commands sind nie synchron; blockierende I/O in `spawn_blocking` oder eigenen Threads.
- Keine Tauri-Plugins mit breitem Dateisystem- oder Shell-Zugriff. Bilder kommen über ein eigenes URI-Schema mit
  Tokens (Vorbild `fnfpreview`).
- Texte nur aus Katalogen (Englisch = Quelle, Deutsch dazu). Icons: Font Awesome 4.5.0 wie in Files and Folders.
- Jeder Bugfix bekommt zuerst einen roten Test.

## Entscheidungsfragen (Phase 1: Optionen, Empfehlung, Begründung)

- **E1 Push:** Darf nach grünem `pnpm check` auf `origin` gepusht werden? Bis Marc es sagt: nur lokale Commits.
- **E2 Ordnerwahl:** `tauri-plugin-dialog` (schmal, nur „Ordner wählen“) oder Crate `rfd` hinter einem eigenen Command?
- **E3 Slides:** stabile Abschnitte per pHash gegen Szenenfilter. Am Testvideo messen: Zahl der Slides, Dubletten,
  halbfertige Seiten, Laufzeit. Schwelle, Standzeit und Abtastrate daraus ableiten.
- **E4 Untertitel:** Welche Spuren bietet YouTube für das Testvideo (`--list-subs`)? Wie wählt man die
  Originalsprache statt einer automatischen Übersetzung? Ergebnis mit Beleg ins Design-Dokument.
- **E5 KI-Anbieter:** `off` + `anthropic` wie oben, oder zusätzlich die lokale Claude-CLI (`claude -p`)? Die CLI
  ist ein Agent mit Werkzeugen und bekommt feindlichen Text – nur vorschlagen, wenn sie nachweislich ohne jedes
  Werkzeug und in einem leeren Arbeitsordner läuft.
- **E6 Bilder an die KI:** bis zu acht gleichmäßig verteilte, verkleinerte Slides mitschicken (Abschnitt
  „Bildsprache“), oder erst in einem späteren Prompt?
- **E7 Bundle-Id und Fenster:** Vorschlag `io.github.krocon.keyframenotes`, ein Fenster, Version 0.1.0.
- **E8 Bildformat der Slides:** JPEG hoher Qualität (klein) oder PNG (verlustfrei, groß)?

## Phasen

| Phase | Ergebnis | Haltepunkt |
|---|---|---|
| 1a | **Gerüst:** Tauri 2 + Angular 22 + Rust (Edition 2024), pnpm, Vitest, ESLint/Prettier, `pnpm check`, Fenster mit Titel und Werkzeugstatus (yt-dlp/ffmpeg/deno gefunden, Version). `CLAUDE.md`, `README.md`, `LICENSE`, `.gitignore`, `TODO.md`, `docs/architecture.md`, `prompts/000-arbeitsweise.md` (aus Files and Folders, gekürzt und angepasst), `prompts/README.md`, dieses Prompt als `prompts/001-projekt-und-durchstich.md` | Commit auf `main` |
| 1b | **Design-Dokument** `prompts/001-projekt-und-durchstich.design.md` auf Branch `feat/durchstich`: Antworten auf E1–E8 mit Messwerten, Verträge (Commands, DTOs, Fehlercodes, Job-Ereignisse, Manifest v1, Einstellungen), UI-Skizze mit Fokus-Reihenfolge und ARIA-Rollen, Testplan, Abschnitt „Fortschritt“ | 🛑 **Freigabe abwarten** |
| 2 | Rust: Specs zuerst (rot), dann grün – reine Module ohne Tauri, Jobs mit Fake-Programmen | Commit |
| 3 | Frontend: Specs zuerst, dann Implementierung | Commit |
| 4 | Ende-zu-Ende mit `pnpm tauri dev` und dem Testvideo | |
| 5 | Doku (`README.md`, `docs/architecture.md`, `prompts/README.md` mit den nächsten Prompts) | Commit |
| 6 | Abschlussprüfung und Bericht | |

Commits nach jeder grünen Phase (Conventional Commits). Kein Force-Push, kein `git reset --hard`, kein Release.

## Tests

- **Rust, rein:** URL-Prüfung; Targetname (Unicode, Leerzeichen, führender Bindestrich, reservierte Namen,
  Dubletten); exakte Argument-Arrays für yt-dlp und ffmpeg; VTT-Parser mit rollierenden Wiederholungen;
  `segments` (kurze Abschnitte, Überblendungen, wiederkehrende Seite, leere Eingabe); Zuordnung Text ↔ Slide;
  Kennzahlen (Wörter je Minute); Bau der KI-Anfrage (Marken, Größengrenzen, Produktionsvorgaben wörtlich);
  Manifest lesen/schreiben (kaputte Datei, neuere Version).
- **Rust, Jobs mit `tempfile` und Fake-Programmen:** Durchlauf, Abbruch in jeder Stufe (keine halben
  Enddateien), Fortsetzen überspringt fertige Stufen, fremder Zielordner bleibt unberührt, keine Untertitel,
  feindliche Ausgabe der Programme, Fehler des KI-Anbieters.
- **Angular (Vitest, Fake-Fassaden):** Einfügen aus der Zwischenablage, Zustände der Liste, Start nur bei gültigen
  Zeilen, veraltete Antworten verwerfen, Ergebnisansicht je Zustand (leer, läuft, fehlt, fertig).
- **Ende-zu-Ende:** echte App, echtes Video; Screenshots im Bericht beschreiben.

## Akzeptanzkriterien

1. `pnpm install && pnpm check` ist grün; `pnpm tauri dev` öffnet das Fenster.
2. Zwei URLs mit zwei Targetnamen und ein TARGET-Ordner ergeben zwei Unterordner mit allen Artefakten der Liste
   oben; mit Anbieter `off` liegen statt `summary.md`/`remake-prompt.md` die beiden `ai/*.request.md` dort und die
   Zeile zeigt das an.
3. Für das Testvideo: `video.<ext>` spielbar, Slides ohne offensichtliche Dubletten und ohne halbfertige Seiten
   (Stichprobe von zehn Bildern ansehen), `transcript.md` ohne doppelte Zeilen, `notes.md` zeigt Bild und Text
   zusammen.
4. Mit einem KI-Anbieter: `summary.md` und `remake-prompt.md` entstehen; der Nachbau-Prompt enthält die sieben
   Abschnitte, die berechneten Zahlen, die Produktionsvorgaben wörtlich und keinen Satz des Originals.
5. Ungültige URL, leerer oder doppelter Targetname und ein fremder vorhandener Ordner werden **vor dem Start** an
   der Zeile gemeldet; die übrigen Zeilen laufen.
6. Abbrechen während Download und während der Slide-Erkennung beendet die Prozesse und hinterlässt keine halben
   Enddateien; ein neuer Start setzt fort.
7. Fehlen yt-dlp oder ffmpeg, sagt die App, was fehlt und wo sie gesucht hat, und startet nichts.
8. Tabellen sind GuiExpert Tables, mehrzeilige Texte `<editlicious-editor>`; die App ist per Tastatur bedienbar.
9. Die CSP ist strikt bis auf die begründeten Ausnahmen; es gibt kein `invoke()` außerhalb der Fassaden.

## Nicht in diesem Prompt

Whisper, lokale Videodateien als Quelle, Slides von Hand aussortieren, Texte bearbeiten und speichern, Playlists,
mehrere Videos gleichzeitig, Pakete und Signierung, Abnahme unter Windows und Linux (der Code bleibt aber hinter
`cfg` sauber).

## Nächste Prompts (in `prompts/README.md` eintragen)

- **002** Sprechtext lokal mit Whisper (Werkzeug und Modell des Nutzers, Wortzeitstempel).
- **003** Lokale Videodateien als Quelle (ohne Netz).
- **004** Slides im Cover-Grid durchsehen, aussortieren, Mitschrift neu schreiben; Texte bearbeiten und speichern.
- **005** Bildsprache per KI aus den Slides; Auswahl der wichtigen Seiten durch die KI.
- **006** Pakete je OS, App-Icon, CI-Vorlagen, Release.
- **007** Nachbau-Prompt direkt an das Projekt `videoserien` übergeben (Serie anlegen, Konzept-Datei).
