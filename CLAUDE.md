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

- **Einstellungen mit Reitern und Suche** (02.12.2026, ohne eigenen Prompt, Vorbild Files and Folders): der Dialog
  scrollt nicht mehr; sechs Reiter (Allgemein, Programme, Spracherkennung, Slides, KI, Produktionsvorgaben) und
  ein Suchfeld, das Reiter ohne Treffer sperrt und im Reiter nur die gefundenen Zeilen lässt. Angesehen im Browser
  (1000 × 780, hell und dunkel, nachgestelltes Backend), nicht im echten Fenster.
- **Cookies aus dem Browser** (02.12.2026, ohne eigenen Prompt, Vorbild Files and Folders): Auswahl „Cookies aus
  Browser“ im Hauptfenster, Fehlercode `sign_in_required`, die Zeile von yt-dlp als Tooltip am Status. Anlass:
  YouTubes Bot-Check. Im Terminal läuft yt-dlp mit Chromes Cookies; die App als Paket braucht dafür unter macOS
  den Festplattenvollzugriff (Hinweis mit Knopf, Fehlercode `cookies_unreadable`, `docs/architecture.md`
  „Externe Programme“). Mit eingeschaltetem Vollzugriff ist die App noch nicht gelaufen (`TODO.md` §1). Die
  Meldung des Programms hinter einem Fehler steht im Ergebnisbereich der gewählten Zeile.
- **Prompt 007 (Links aus dem Browser ziehen) ist umgesetzt** (`prompts/done/007-links-ziehen*.md`): Ein Link, der
  aufs Fenster gezogen wird, wird eine Zeile; der Targetname ist aus dem Titel geraten, den der Drag mitbringt –
  ohne Netz. Dafür ist `dragDropEnabled` aus, und der WebView lädt nur noch die App (`navigation.rs`). Gemessen ist
  nur Safari (Titel-Link, Adresszeile); Chrome, Firefox und der Drop im echten Fenster stehen in `TODO.md` §1.
- **Prompt 006 (Pakete und Release) ist umgesetzt** (`prompts/done/006-pakete-und-release*.md`): Version 0.2.0,
  eigenes Icon, Bundle-Ziele für macOS/Windows/Linux, `THIRD-PARTY-NOTICES.txt`, CI-Vorlagen unter `docs/ci/` (`release.yml` ist eingeschaltet),
  `docs/release.md`. Gebaut und angesehen: `.app`/`.dmg` auf Marcs Mac. **Getaggt:** `v0.2.0` (auf Marcs Ja vom 01.12.2026). Der Release-Workflow hat daraus Pakete für macOS, Windows und Linux gebaut und einen **Release-Entwurf** angelegt – **nicht veröffentlicht**; Windows- und Linux-Pakete hat noch niemand gestartet.
- **Prompt 005 (Bildsprache per KI) ist umgesetzt** (`prompts/done/005-bildsprache*.md`): zwei Stufen, die Bilder
  an die KI schicken – `slideReview` (Art und wichtige Seiten je Slide, Antwort = streng geparstes JSON) und
  `visualStyle` (`visual-style.md`). Die Claude-CLI bekommt Bilder über `--input-format stream-json`. Am Testvideo
  mit der echten CLI gelaufen (`real_run`, `KN_E2E_PROVIDER=claudeCli`).
- **Prompt 004 (Slides durchsehen, Texte bearbeiten) ist umgesetzt** (`prompts/done/004-slides-durchsehen*.md`):
  Raster-Ansicht der Slides (Cover Grid), Aussortieren (`excluded` in `slides.json`), Vorschaubilder
  (`slides/thumbs/`), Mitschrift/Zusammenfassung/Nachbau-Prompt von Hand speichern (`edited` im Manifest).
- **Prompt 003 (lokale Videodateien) ist umgesetzt** (`prompts/done/003-lokale-videodateien*.md`): Eine Zeile kann
  eine Videodatei dieses Rechners nennen, gewählt über einen Dateidialog in Rust; ohne Netz und ohne yt-dlp. Mit
  dem echten ffprobe/ffmpeg an `.work/video/video.webm` gelaufen (`real_file`).
- **Prompt 002 (Sprechtext lokal mit Whisper) ist umgesetzt** (`prompts/done/002-whisper*.md`): zweite Quelle für die
  Stufe `transcript`, wenn YouTube keine Untertitel hat – `whisper-cli` (whisper.cpp) mit einem Modell des Nutzers.
  Nur mit nachgestelltem Programm getestet; auf Marcs Mac ist kein `whisper-cli` installiert.
- **Prompt 001 (Projekt und erster Durchstich) ist umgesetzt** – Design und Fortschritt:
  `prompts/001-projekt-und-durchstich.design.md`. Die App nimmt mehrere YouTube-URLs mit je einem Targetnamen und
  schreibt je Video einen Ordner: Video, Sprechtext (aus den YouTube-Untertiteln), Slides, Mitschrift, dazu die
  KI-Anfragen bzw. – mit einem Anbieter – Zusammenfassung und Nachbau-Prompt.
- **Offen aus 001:** die Abnahme im echten Fenster durch Marc (Phase 4, s. `TODO.md` §1) und der Lauf mit dem
  Anbieter `anthropic` (braucht einen API-Schlüssel).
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
| Skript-Tests | `pnpm scripts:test` (`node --test`: Version, Architekturregeln, Notices, Release-Notizen) |
| Lizenztexte | `pnpm notices` (schreibt `THIRD-PARTY-NOTICES.txt`), `pnpm notices:check` (Teil von `pnpm check`) |
| Pakete | `pnpm tauri:build:mac` (`.app`, `.dmg`); `pnpm icon` (Icon neu zeichnen, braucht `magick`); `pnpm release:notes` |
| Version | `pnpm version:check`, `pnpm version:set X.Y.Z` (Quelle `package.json`) |
| Alles prüfen | `pnpm check` |
| Debug-Build | `pnpm tauri build --debug --no-bundle`; als `.app`: `pnpm tauri build --debug --bundles app` |
| Echte Programme (ohne `pnpm check`) | in `src-tauri/`: `cargo test probe_this_machine -- --ignored --nocapture` · `KN_E2E_TARGET=<Ordner> cargo test real_run -- --ignored --nocapture` (lädt das Testvideo; mit `KN_E2E_PROVIDER=claudeCli` schreibt die Claude-CLI die KI-Texte) · `… cargo test real_cancel …` · `KN_FRAMES=<Datei> cargo test the_test_video -- --ignored` · `KN_E2E_TARGET=<Ordner> KN_E2E_FILE=<Video> cargo test real_file -- --ignored --nocapture` (lokale Datei, ohne Netz) |

Nicht ausführbare Checks im Abschlussbericht mit Grund nennen. Port 1421, damit Files and Folders (1420) daneben
laufen kann.

**Externe Programme** (werden nur gefunden, nie geladen, installiert oder aktualisiert): `yt-dlp`, `ffmpeg`,
`deno` (oder `node`) – auf Marcs Mac unter `/opt/homebrew/bin` – und optional `whisper-cli` (dort nicht
installiert). Probeläufe mit echten Videos schreiben nach
`.work/` (gitignored), nie ins Repo.

## 3. Layout

```
src/                         Angular 22 (zoneless, Signals, OnPush, Standalone)
  app/app.ts                 Fenster: Werkzeugstatus + Einstellungen in einer Zeile, Videoliste, Ergebnis; Dialoge
  app/core/error/            AppError { code, message, path }, toAppError, describeAppError/errorText, Texte
  app/core/about/            AboutApi (get_app_info)
  app/core/diskaccess/       DiskAccessApi (disk_access_status, open_disk_access_settings), DiskAccessStore (Root)
  app/core/tools/            ToolsApi (tool_status), ToolsStore (Root: Bericht, `ready`), install-hints.ts
                             (Befehle und Adressen, die das Fenster nur zeigt und kopiert)
  app/core/settings/         SettingsApi (Einstellungen, Produktionsvorgaben, Ordnerdialog, Schlüssel),
                             SettingsStore (Root; setzt auch die Sprache des Fensters), DTOs
  app/core/jobs/             JobsApi (check_rows, parse_url_lines, start_job mit Channel, cancel_job), DTOs
  app/core/results/          ResultsApi (load_result, read_artefact, show_target_folder), DTOs
  app/core/os/               ClipboardApi (nur auf Knopfdruck)
  app/core/i18n/             Laufzeit-i18n; Kataloge je Feature `*-texts.ts` + `*-texts.de.ts`, catalogs.spec.ts
  app/features/videos/       VideosStore (Root: Zeilen, Prüfung, der eine Job, Zustimmung), videos-logic.ts (rein),
                             VideoList (Zielordner, Knöpfe), VideoTable (GuiExpert Table, editierbare Zellen),
                             video-table-model.ts (rein: Spalten, `changedCells` – welche Zellen neu zu zeichnen sind),
                             LinkDrop (das ganze Fenster nimmt Links aus dem Browser; Listener am `document`),
                             drop-data.ts (rein: was ein Drag mitbringt, begrenzt und ohne das Dokument zu berühren)
  app/features/result/       ResultStore (Root: Ordner der gewählten Zeile, Text je Reiter), ResultView (Reiter),
                             SlideTable (GuiExpert Table), SlideGrid (Cover Grid: durchsehen, aussortieren),
                             SlidePictures (die `<img>` der letzten Zeilen und Kacheln, für Repaints)
  app/features/settings/     SettingsDialog (ein Reiter je Bereich, Suche über alle; jeder Reiter bleibt im Dokument
                             und wird nur versteckt), settings-logic.ts (rein: Bereiche, Zeilen, Suche),
                             ConsentDialog, Texte
  app/features/tool-status/  Werkzeuge: eine Zeile, solange alles da ist; sonst was fehlt und wo gesucht wurde
  app/shared/text-view/      Wrapper um `<editlicious-editor>` – einzige Stelle mit CUSTOM_ELEMENTS_SCHEMA
  app/shared/dialog/         Modal auf dem nativen `<dialog>`
  app/shared/copy-line/      CopyLine: eine Zeile (Befehl, Adresse) als Text + „Kopieren“ – die App führt sie nie aus
  assets/font-awesome-4.5.0/ Font Awesome 4.5.0
  testing/                   Fake*Api (nie im Produktivcode importieren)
  styles.css                 Design-Tokens hell/dunkel, `.btn`, `.field`
  styles/ge-table-theme.css  GuiExpert-Brücke: einzige Stelle mit `--ge-table-*`
src-tauri/                   Rust (Tauri 2)
  src/lib.rs                 Module, Zustand, Schema `knslide`, Plugin `stay` (Navigation), Registrierung der Commands
  src/navigation.rs          `stays_in_app`: der WebView lädt nur die App
  src/commands.rs            dünne Command-Schicht (`blocking`, `job_env`, Test `command_rules`)
  src/error.rs               AppError (serde snake_case)
  src/disk_access.rs         Festplattenvollzugriff (macOS): Probe ohne Abfrage, feste Adresse der Systemeinstellungen
  src/urls.rs, target.rs     URL prüfen, Links eines Drops (`parse_dropped`); Targetname, Prüfung der ganzen
                             Liste, „gehört der Ordner uns?“
  src/sources.rs             Quelle einer Zeile: URL oder im Dialog gewählte Videodatei (`PickedFiles`, `file://`)
  src/ffprobe.rs             ffprobe (neben ffmpeg) für lokale Dateien: Argumente, Ausgabe feindlich lesen
  src/manifest.rs            `keyframe-notes.json` (Schema v1), Stufen und ihre Zustände
  src/settings.rs            `settings.json` (Schema v1), `production-rules.md`
  src/proc.rs                Programm starten: ohne Shell, saubere Umgebung, Abbruch, Zeitlimit
  src/ytdlp.rs, ffmpeg.rs    Argument-Arrays; Zeilen hinter der Zufallsmarke lesen
  src/pipeline.rs            die neun Stufen eines Videos (+ pipeline_tests.rs mit Fake-Programmen)
  src/jobs.rs                ein Job zur Zeit, Ereignisse, „Namen vorschlagen“
  src/transcript/            Segmente (mit Wortzeiten), Absätze; vtt.rs (Parser), track.rs (welche Untertitelspur),
                             whisper.rs (Argumente, JSON von whisper-cli feindlich lesen, Wörter → Segmente)
  src/slides/                Erkennung (ruhige Abschnitte, Auswahl), phash.rs
  src/notes.rs               Mitschrift und Kennzahlen
  src/ai/                    request.rs (Anfragen, Nachbau-Prompt, Auswahl der Slides, Bildsprache), anthropic.rs,
                             claude_cli.rs (Text auf stdin, mit Bildern eine Zeile stream-json)
  src/secrets.rs             Schlüsselbund, `Secret`
  src/result.rs              Ergebnis fürs Fenster: Texte per Art, Bilder und Vorschaubilder über Tokens
  src/edit.rs                was der Nutzer nach einem Lauf ändert: Slides aussortieren, Texte von Hand speichern
  src/tools/, platform/      Programme finden; Prozessgruppen; große Dateien klonen/kopieren (`files.rs`)
  src/text.rs, time.rs, fs_atomic.rs, about.rs
  capabilities/default.json  nur core:default
scripts/                     version.mjs, architecture.test.mjs (Regeln aus §4 am Quelltext), notices.mjs (+ notices/),
                             release-notes.mjs
docs/                        architecture.md, release.md (Pakete, Checkliste, Signierung), ci/ (Workflow-Vorlagen; `release.yml` läuft als `.github/workflows/release.yml`)
prompts/                     Feature-Prompts (000 Arbeitsweise, 001 + Design, README = Index)
.work/                       Probeläufe, Messskripte, Testvideo – gitignored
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
- **Cookies liest yt-dlp nur aus einem Browser, den der Nutzer im Fenster wählt** (`ytdlp::Browser`, acht feste
  Namen → `--cookies-from-browser=<name>`): kein Profil, kein Keyring, keine Cookie-Datei. Die Wahl steht am Job
  (`JobSpec.cookiesBrowser`) und wird nie gespeichert. Eine Zeile von yt-dlp, die eine Anmeldung verlangt, wird
  `sign_in_required` (`ytdlp::asks_for_sign_in`); findet yt-dlp den Cookie-Speicher nicht, `cookies_unreadable`.
- **Festplattenvollzugriff (macOS) wird nur angesehen, nie angefordert** (`disk_access.rs`, aus Files and Folders):
  ohne ihn hält macOS die Cookies eines Browsers von der App fern, ohne zu fragen. Die Probe löst keine Abfrage
  aus; `open_disk_access_settings` öffnet eine feste Adresse – nichts davon kommt aus dem Fenster.
- **Programmpfade** kommen nur aus der Suche oder aus den Einstellungen (`tools.*Path`: vom Nutzer im Dialog
  eingetragen, absolut, lokal, ausführbar) – nie mit einem Aufruf (Job, Command). Offene Frage aus dem Review 001:
  die Pfade über einen Dateidialog in Rust setzen statt als Text aus dem Fenster (`TODO.md`).
- **Videodateien als Quelle** kommen nur über `pick_video_files` (Dialog in Rust). Rust merkt sich die gewählten
  Pfade für die Sitzung (`sources::PickedFiles`); ein Text gilt nur als Datei, wenn er **genau** ein gemerkter Pfad
  ist – sonst ist er eine (ungültige) URL und wird nie angefasst. Im Manifest steht die Datei als `file://`-Adresse;
  gelesen wird immer der Pfad aus der Zeile, nie der aus einem Manifest. Die Quelldatei wird nur gelesen.
- **ffmpeg und ffprobe lesen nur lokale Dateien in bekannten Formaten:** jede Eingabe bekommt
  `-protocol_whitelist file` **und** `-format_whitelist` (`ffmpeg::input`/`picture_input`: Videocontainer bzw.
  `image2`). ffmpeg wählt den Demuxer nach dem Inhalt, nicht nach dem Namen – ohne die Liste folgte es einem Skript
  oder einer Playlist, die `video.mp4` heißt. `video.<ext>` gilt nur mit einer Containerendung
  (`sources::VIDEO_EXTENSIONS`), auch wenn ein Manifest etwas anderes sagt.
- **Neue Pfade zu Dateien des Nutzers setzt nur ein Dateidialog in Rust** (seit 002: `whisper.modelPath` über
  `pick_whisper_model`). `save_settings` übernimmt solche Felder nicht aus dem Fenster
  (`settings::save_from_window`).
- **`whisper-cli` ist anders als yt-dlp:** kein `--opt=wert`, kein `--`; jeder Wert ist ein eigenes Argument, was
  nicht mit `-` beginnt, ist eine Eingabedatei, `@datei` eine Antwortdatei, und ein unbekanntes Argument endet mit
  Exit 0. Also: Pfade absolut oder `.tmp/…`, Erfolg = die lesbare JSON-Datei (`transcript/whisper.rs`).
- **Im eigenen Ordner wird keinem Link gefolgt:** gelesen wird nur, was eine normale Datei ist (`is_plain_file`),
  Unterordner (`ai/`, `slides/`, `.tmp/`) müssen echte Ordner sein, Temp-Dateien haben Zufallsnamen und werden nur
  neu angelegt (`write_atomic`). Auch ein Manifest ist fremder Text und wird beim Laden bereinigt.
- **„Ordner zeigen“** zeigt nur den Zielordner oder einen Ordner mit unserem Manifest, und nur im Dateimanager
  (`open -R`) – nie „öffnen“.
- **Alles aus dem Netz ist feindlich:** Titel, Untertitel, Ausgaben von yt-dlp und ffmpeg, Antworten der KI. Jede
  Größe vor der Allokation begrenzen, nichts davon loggen, im UI nur als Text (Interpolation/`textContent`), nie
  `innerHTML`. Der Sprechtext steht in KI-Anfragen zwischen Zufallsmarken als Daten.
- **Ein Drag von außen ist feindlicher Text und gehört allein `LinkDrop`** (Design 007). Das Fenster begrenzt, was
  er mitbringt, und liest Markup nur über `DOMParser` in ein eigenes Dokument (`drop-data.ts`); jede Adresse und
  jeden Titel beurteilt Rust (`urls::parse_dropped`). Ein Drop macht nie eine Datei zur Quelle und geht nie ins
  Netz. `LinkDrop` nimmt **jeden** Drag von außen der Seite weg (`preventDefault`, keine Weitergabe) – auch wenn
  gerade nichts angenommen wird; wer irgendwo ein eigenes `drop` braucht, erweitert `LinkDrop`, statt daneben zu
  lauschen. `dragDropEnabled` bleibt aus (mit Tauris Handler sieht die Seite keinen Drop).
- **Der WebView lädt nur die App** (`navigation::stays_in_app`, Plugin `stay` in `lib.rs`): kein Link, keine
  Datei, kein `window.location`. Wer eine weitere Herkunft braucht, trägt sie dort mit Test ein.
- **Netz nur auf Zutun des Nutzers:** „Namen vorschlagen“, „Start“. Vor der ersten Anfrage an einen KI-Anbieter
  zeigt ein Dialog, was wohin geschickt wird, und fragt einmal. Ändert sich, **was** geschickt wird, steigt
  `settings::CONSENT_VERSION` (und `CONSENT_VERSION` in `settings.models.ts`) – eine ältere Zustimmung zählt dann
  nicht mehr.
- **Kein `@` erreicht die Claude-CLI.** Sie öffnet jede Datei, die ihr Prompt als `@pfad` nennt, und schickt den
  Inhalt mit – trotz `--tools ""`, als Text und als stream-json (gemessen 2.1.327). `claude_cli::input` ersetzt
  jedes `@` durch `＠`; nach einem Update der CLI neu messen (`cargo test real_mention -- --ignored`).
- **Bilder für eine KI kommen nur aus echten Ordnern** (`slides/`, `slides/thumbs/` mit `real_dir_or_absent`) und
  sind begrenzt: Auswahl höchstens 100 Vorschaubilder, je 512 KiB, zusammen 16 MiB.
- **Was da ist, bleibt, wenn es niemand neu machen könnte:** KI oder Bilder abschalten macht keinen fertigen Text
  „übersprungen“ oder „alt“. Texte aus Bildern merken sich `slidesId`, `excluded`, `shown`; was ein älteres
  Manifest nicht sagt, gilt nicht auf Verdacht als alt.
- **Eine KI entscheidet nichts auf der Platte.** Ihre Antwort ist Text für eine `.md`-Datei oder – bei der Auswahl
  der Slides – streng geparstes JSON, das nur `kind` und `key` an Slides setzt, die geschickt wurden
  (`request::parse_review`). Aussortiert wird nur vom Nutzer; Bilder sind Daten, auch der Text auf ihnen. Der Werkzeugstatus startet nur lokale Programme mit
  `--version`.
- **Schlüssel** nur im Schlüsselbund des OS, nie in Dateien, Events, Logs oder im Frontend nach dem Senden.
- **Lange Arbeit ist ein Job** mit Fortschritt über einen `tauri::ipc::Channel`, Abbruch-Token und Beenden der
  Prozessgruppe. **Commands sind nie synchron** (`async fn`, Test `commands::command_rules`); blockierende I/O in
  `spawn_blocking` (`commands::blocking`) oder eigenen Threads.
- **Was der Nutzer von Hand ändert, bleibt:** Ein Text mit `edited: true` an seiner Stufe wird von keinem Lauf
  überschrieben (`pipeline.rs`: `notes`, `ai`); ein aussortierter Slide wird nie gelöscht. Schreibende Commands
  (`set_slides_excluded`, `rewrite_notes`, `save_artefact`) nennen Slides per Nummer und Texte per Art, schreiben nur
  in einen Ordner mit unserem Manifest und antworten `job_busy`, solange ein Job läuft (`JobManager::when_idle`).
- **Temp-Dateien der Programme** liegen in einem frischen Ordner `.tmp/w-<Zufallsmarke>` (`Work::fresh_work_dir`):
  ffmpeg und whisper-cli schreiben durch jeden Link, den sie unter einem bekannten Namen fänden.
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

- `@guiexpert/table` 1.1.121 + `@guiexpert/angular-table` 22.1.121, signal-native `TableSignalComponent`
  (`guiexpert-table-signal`, API per `[(tableApi)]="api"` mit `api = signal<TableApi | undefined>(undefined)`,
  verdrahtet in einem `effect()`).
- **Quelle jeder API-Aussage:** das Mono-Repo, lokal `/Users/marckronberg/WebstormProjects/video/2026/guiexpert-table/mono`,
  sonst https://github.com/guiexperttable/mono. Namen nicht raten. Vorbilder in Files and Folders:
  `src/app/features/jobs/job-table.ts`, `features/browser/file-list/table-bridge.ts`, `rename-editor.ts`.
- Cover Grid (`CoverGridFactory`, Vorbild `features/result/slide-grid.ts`): kein eigenes Auswahlmodell – der
  Fokus ist die Auswahl; Daten tauschen über `bodyModel.items`/`filteredItems` + `repaintHard()` (nicht `setRows`);
  volle Breite über die Option `coverGridFill`; Enter/Doppelklick = `(cellActivated)`.
- Fakten: Host braucht eine feste Höhe; neues `tableModel`/`tableOptions` = Neuaufbau (Zeilen mit `setRows` +
  `repaintHard()` tauschen); Renderer ohne Angular (`CellRendererIf`), Daten nie in `innerHTML`; Farben über
  `--ge-table-*` nur in `styles/ge-table-theme.css`; Table-API nur über eine Bridge-Klasse ansprechen. In jsdom
  rendert die Table kaum – Logik in Stores/Adaptern testen, Verhalten im echten Fenster prüfen.
- Seit 1.1.120 (`keepCellsOnScroll`, Vorgabe an): Ein Renderer läuft **einmal**, wenn seine Zeile in den Blick
  kommt – nicht mehr bei jedem Scroll-Schritt oder Klick. Geänderte Daten zeigt erst `repaintHard()`/`repaint()`/
  `updateCells()`; ein Aussehen nach Auswahl oder Fokus gehört in `getCustomClassesAt()`. Ein Repaint baut alle
  sichtbaren Zellen neu – darum hängt `SlidePictures` nach dem Aussortieren das alte `<img>` wieder ein.
- Einzelne Zellen neu zeichnen: `updateCells()` (Vorbild `features/videos/video-table.ts`). Die Zelle bekommt
  **dasselbe `<div>`** wieder, geleert, aber mit ihren Klassen und Attributen – ein Renderer setzt deshalb, was er
  an die Zelle hängt, **oder nimmt es weg** (`classList.toggle`), nie nur dazu. Kein `getCustomClassesAt()` für
  etwas, das sich ändert, während ein Eingabefeld den Fokus hat: eine geänderte Klasse baut die ganze Zeile neu.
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
- yt-dlp (Unlicense, Binaries GPLv3+), ffmpeg (LGPL/GPL) und whisper.cpp (MIT) werden **nicht gebündelt** – der
  Nutzer installiert sie.
- `THIRD-PARTY-NOTICES.txt` (erzeugt, nie von Hand ändern) nennt alles, was im Paket steckt. **Nach jeder neuen
  oder geänderten Abhängigkeit `pnpm notices`** – sonst scheitert `pnpm check`.
