# Architektur

> Entscheidungen, Herkunft übernommener Bausteine, Abhängigkeiten und die CSP von Keyframe Notes.
> Regeln für die tägliche Arbeit: `CLAUDE.md` §4. Entwurf des ersten Durchstichs:
> `prompts/001-projekt-und-durchstich.design.md`.

## Überblick

```
Fenster (Angular 22, zoneless)                         Rust (Tauri 2)
  Komponenten ── Stores (Signals) ── *Api (Fassade) ──invoke──▶ commands.rs (dünn, async)
                                                                   │ spawn_blocking / Job-Thread
                                                                   ▼
                                                        reine Module ohne Tauri
                                                        (tools/, später pipeline/, transcript/, slides/ …)
                                                                   │ ohne Shell, Argument-Arrays
                                                                   ▼
                                                        yt-dlp · ffmpeg · deno   (vom Nutzer installiert)
```

- Die App schreibt **einen Ordner mit normalen Dateien** je Video. Es gibt keine Datenbank; der Zustand eines
  Videos steht in dessen Manifest `keyframe-notes.json`.
- Das Frontend kennt keine Pfade und keine Programme. Es nennt Dinge per Art und Id; Rust rechnet Pfade und baut
  Argumente.

## Entscheidungen

| # | Entscheidung | Begründung |
|---|---|---|
| A1 | Tauri 2 + Angular 22 + Rust wie Files and Folders | gleicher Autor, bewährte Regeln und Bausteine; kleine Binary, WebView des Systems |
| A2 | Externe Programme werden **gesucht, nie gebündelt oder geladen** | yt-dlp-Binaries sind GPLv3+, ffmpeg LGPL/GPL – in einer MIT-App nicht bündeln; kein Selbst-Update, keine Notarisierungsfragen |
| A3 | Suchpfad = Standardorte (macOS: `path_helper`, Homebrew, `~/.local/bin`, `~/.deno/bin`, `~/.cargo/bin`) vor dem `PATH` der App; **keine Login-Shell** | eine aus dem Finder gestartete App hat einen minimalen `PATH`. Die Login-Shell zu fragen (wie Files and Folders, Design 061) führt das Profil des Nutzers aus – für drei Programme, deren Pfad man auch einstellen kann, ist das unnötig. Wer woanders installiert, setzt `tools.*Path` (Design 001) |
| A4 | Ein Fehlertyp `AppError { code, message, path }` | wie `FsError` in Files and Folders; das UI übersetzt nach `code`, Rusts `message` steht nur in Klammern dahinter |
| A5 | Commands nie synchron, blockierende Arbeit in `spawn_blocking` | synchrone Commands laufen in Tauri 2 auf dem Main-Thread und frieren das Fenster ein; Test `commands::command_rules` |
| A6 | Architekturregeln als Test am Quelltext (`scripts/architecture.test.mjs`) | „kein `invoke()` außerhalb der Fassaden“, „kein `innerHTML`“, „keine Test-Doubles im Produktivcode“ lassen sich billig maschinell prüfen |
| A7 | Dev-Server auf Port 1421 | Files and Folders nutzt 1420; beide Apps sollen nebeneinander laufen |
| A9 | Spracherkennung nur mit **whisper.cpp** (`whisper-cli`), Modell über einen Dateidialog in Rust (Design 002) | das Python-Programm `whisper` und `mlx_whisper` laden fehlende Modelle selbst aus dem Netz; whisper.cpp hat keinen Netzcode. Der Modellpfad ist der erste Pfad, den das Fenster nicht setzen kann (`settings::save_from_window`) |
| A10 | Videodateien des Rechners nur über einen Dialog in Rust; im Manifest als `file://`-Adresse (Design 003) | das Fenster kann keinen Pfad erfinden (`sources::PickedFiles`), und „derselbe Ordner“ bleibt ein Vergleich von `source.url` – ohne neues Schema |
| A11 | Das Video einer lokalen Quelle wird in den Ordner **kopiert** (macOS: `clonefile`) | der Ordner soll für sich stehen; auf APFS kostet der Klon weder Zeit noch Platz (gemessen: 447 MB sofort) |
| A12 | „Aussortiert“ steht am Slide in `slides.json`, „von Hand bearbeitet“ an der Stufe im Manifest (Design 004) | nichts wird gelöscht; alte Dateien bleiben lesbar (Felder mit Default); die Pipeline hat **eine** Regel fürs Überspringen: `edited` schlägt alles |
| A13 | Bildadressen (`knslide`-Tokens) bleiben gleich, solange die Datei dieselbe ist (Pfad, Größe, Änderungszeit) | nach jedem Aussortieren liest das Fenster den Ordner neu – mit neuen Adressen lüde es jedes Bild noch einmal. Eine neu geschriebene Datei bekommt eine neue Adresse, die alte erlischt |
| A14 | Auswahl der Slides und Bildsprache sind **zwei** KI-Stufen (`slideReview`, `visualStyle`), Design 005 | viele kleine Bilder mit JSON-Antwort und wenige große mit Markdown-Antwort haben verschiedene Kosten, Fehlerbilder und Regeln fürs Überspringen; die Auswahl steht fest, bevor große Bilder geschickt werden |
| A15 | Die Zustimmung trägt eine Version (`ai.consentVersion`) und merkt sich, ob sie die Bilder nannte (`ai.consentImages`) | seit 005 gehen alle Slides als kleine Bilder an den Anbieter, auch an die CLI – ein Ja zum alten Text („Sprechtext und bis zu acht Bilder“) oder zu „nur Text“ deckt das nicht |
| A16 | Workflows als Vorlagen (`docs/ci/`), eingeschaltet nur auf Marcs Auftrag (seit 01.12.2026: `release.yml`); kein Tag und kein veröffentlichter Release ohne Marc (Design 006) | ein aktiver Workflow läuft auf seinem Konto, ein Release ist öffentlich – beides schaltet er selbst ein |
| A17 | Kein `@` erreicht die Claude-CLI (`claude_cli::without_mentions`: jedes wird `＠`) | die CLI öffnet jede Datei, die ihr Prompt als `@pfad` nennt, und schickt den Inhalt mit – auch mit `--tools ""`, als Text und als stream-json (gemessen 2.1.327, Review 005). Sprechtext und Titel sind fremder Text; sie dürfen keine Datei dieses Rechners wählen. Nach einem Update der CLI neu messen: `cargo test real_mention -- --ignored` |
| A18 | Texte aus Bildern (`visualStyle`, `remakePrompt`) merken sich Erkennung, aussortierte und gezeigte Slides (`slidesId`, `excluded`, `shown`); was da ist, bleibt, wenn es niemand neu machen könnte | sonst bliebe ein Text aus den falschen Bildern für immer – oder eine abgeschaltete KI versteckte einen fertigen Text (Review 005 #1, #4) |
| A19 | Wie man fehlende Programme und ein Whisper-Modell bekommt, **zeigt** das Fenster nur: Befehl und Adresse als Text mit „Kopieren“ (`shared/copy-line/`, Werte in `core/tools/install-hints.ts`) | A2 bleibt: die App installiert und lädt nichts, startet keinen Paketmanager und öffnet keine Adresse (kein Opener-Plugin, kein `<a>`). Die Zwischenablage wird nur auf den Knopf beschrieben. Geprüft am 01.12.2026: die Homebrew-Formel `whisper.cpp` (alter Name `whisper-cpp`) liefert `whisper-cli` und nennt dieselbe Adresse für die Modelle |
| A20 | Links kommen per **HTML5-Drag-and-drop** ins Fenster: `dragDropEnabled: false`, ein Satz Listener am `document` (`features/videos/link-drop.ts`), das ganze Fenster ist das Ziel (Design 007) | Tauris eigenes Drop-Ereignis nennt nur Dateipfade und hält – solange es an ist – jeden Drop vom WebView fern (gelesen in tauri-runtime-wry 2.13.0 und wry 0.58.2). Ein eigener nativer Handler wären drei Plattform-Implementierungen statt eines Web-Standards. Wer später Dateien aufs Fenster ziehen lassen will, braucht die Pfade wieder aus Rust |
| A21 | Was ein Drag mitbringt, liest das Fenster (`drop-data.ts`, Markup über `DOMParser`), **beurteilt** wird es in Rust (`urls::parse_dropped`); der Name einer Zeile wird nur aus dem Drag geraten, nie aus dem Netz | Gemessen in WebKit: `DOMParser` (und `<template>`) lädt und startet nichts aus feindlichem HTML, `innerHTML` im lebenden Dokument dagegen schon (`.work/drop/domparser.swift`, Design 007 M2). Ein HTML-Leser in Rust wäre eine neue direkte Abhängigkeit für dieselbe Arbeit. Das Loslassen ist kein „Start“: ein Drag kann ein Versehen sein |
| A22 | Der WebView lädt **nur die App**: Inline-Plugin `stay` mit `on_navigation` → `navigation::stays_in_app` | ein WebView folgt jedem Link und jeder Datei, die auf ihn fällt und die die Seite nicht annimmt. Das Fenster fängt Drops ab (A20); Rust ist die zweite Linie und gilt auch für alles, was kein Drop ist |
| A8 | Texte zur Laufzeit aus Katalogen (en = Quelle, de dazu), Sprache des Systems beim Start | Mechanik aus Files and Folders (Design 015); eine Einstellung für die Sprache kommt mit den Einstellungen |

## Übernommen aus Files and Folders

Kopiert und angepasst, nicht als Abhängigkeit eingebunden. Quelle:
`/Users/marckronberg/WebstormProjects/files-and-folders-tauri` (MIT, gleicher Autor), Stand 01.12.2026.

| Hier | Quelle dort | Was geändert wurde |
|---|---|---|
| `src-tauri/src/tools/mod.rs` | `src-tauri/src/url_download/tools.rs` | `tool_settings` (liest `download.*Path`) entfällt bis zu den Einstellungen; `DownloadTools` heißt `ToolsReport` und nennt zusätzlich die durchsuchten Ordner (`searched`, Funktion `report`) |
| `src-tauri/src/tools/env.rs` | `src-tauri/src/shell/env.rs` (`merge_path`, `fallback_dirs`, `parse_path_helper`, `system_paths`) | ohne Login-Shell (A3); `standard_dirs` nennt zusätzlich `~/.local/bin` und `~/.deno/bin` auf macOS |
| `src-tauri/src/platform/process.rs` | `src-tauri/src/platform/process.rs` | ohne `decode_oem` (hier wird keine Konsolenausgabe dekodiert) |
| `src-tauri/src/about.rs` | `src-tauri/src/about.rs` | unverändert bis auf den Namen im Test |
| `src-tauri/src/commands.rs` (`blocking`, Test `command_rules`) | `src-tauri/src/commands.rs` | Liste der Command-Dateien, keine Ausnahmen für den Main-Thread |
| `src-tauri/src/error.rs` | `src-tauri/src/error.rs` (Form von `FsError`) | eigene, kurze Code-Liste |
| `src/app/core/i18n/i18n.ts`, `i18n.spec.ts`, `catalogs.spec.ts` | `src/app/core/i18n/` | Katalogliste; die Prüfungen für Aktionen und Farb-Token entfallen |
| `src/app/core/error/app-error.ts` | `src/app/core/fs/fs-error.ts` | eigene Code-Liste |
| `src/app/core/about/` | `src/app/core/about/` | Fassade ohne `providedIn: 'root'` – verdrahtet in `app.config.ts` |
| `src/styles.css` (Namen der Tokens, Werte hell/dunkel) | `src/styles.css` | nur die allgemeinen Tokens; neu `--color-ok`, `--color-warning`, `--spacing-*` |
| `src/assets/font-awesome-4.5.0/` | `src/assets/font-awesome-4.5.0/` | unverändert |
| `scripts/version.mjs`, `version.test.mjs` | `scripts/` | Name der Crate |
| `angular.json`, `tsconfig*.json`, `eslint.config.js`, `.prettierrc`, `.editorconfig` | Root | Projektname, Port 1421 |
| `prompts/000-arbeitsweise.md` | `prompts/000-arbeitsweise.md` | gekürzt und angepasst |
| `src-tauri/src/urls.rs` | `src-tauri/src/url_download/urls.rs` | `check_text` heißt `parse_lines` und zählt nur, was es nicht übernimmt; leere Eingabe ist ein eigener Grund |
| `src-tauri/src/slides/phash.rs` | `src-tauri/src/duplicates/phash.rs` | nur `phash_of_grey` und `hamming`, ohne die Gruppierung |
| `src-tauri/src/fs_atomic.rs` | `src-tauri/src/fs_atomic.rs` | ohne `backup_copy` |
| `src-tauri/src/ytdlp.rs` (Muster: `--opt=wert`, URL nach `--`, Zeilen hinter einer Zufallsmarke, `error_text`) | `url_download/args.rs`, `progress.rs` | Inhalt neu: ein Feld je Protokollzeile, feste Namensvorlage, keine Vorlagen-Datei |
| `src-tauri/src/ytdlp.rs` (`Browser`, `asks_for_sign_in`) und die Auswahl „Cookies aus Browser“ in `features/videos/video-list.ts` | `url_download/mod.rs`, `progress.rs`, `features/urldownload/url-download-dialog.ts` | die Wahl gilt für die Jobs des Fensters statt für einen Dialog; eine Anmelde-Sperre hat hier einen eigenen Fehlercode (`sign_in_required`) |
| `src-tauri/src/disk_access.rs`, `src/app/core/diskaccess/` | `src-tauri/src/disk_access.rs`, `commands/disk_access.rs`, `core/diskaccess/`, `features/diskaccess/disk-access.store.ts` | Anlass sind hier die Cookies eines Browsers, nicht die Fragen je Ordner; kein Dialog und keine Einstellung „nicht mehr zeigen“ – der Hinweis steht nur, solange ein Browser gewählt ist; geöffnet wird mit `/usr/bin/open` statt der Crate `open` |
| `src-tauri/src/proc.rs` (Lesen über Threads, Abbruch, `child_env`) | `jobs/download.rs`, `jobs/shell.rs` | ein Aufruf `run` für alle Programme, Zeitlimit, stdin |
| `src-tauri/src/secrets.rs` | `secret.rs`, `remote/credentials.rs` | ein Konto je Anbieter statt je Profil |
| `src-tauri/src/ai/anthropic.rs` (TLS-Konfiguration, begrenztes Lesen der Antwort) | `update_check.rs` | POST statt GET, keine Weiterleitungen, Wiederholung bei 429/5xx |
| `src-tauri/src/result.rs` (Bilder über Tokens) | `preview/` (Schema `fnfpreview`) | Schema `knslide`, Tokens je geladenem Ordner |
| `src-tauri/src/text.rs` (`new_marker`, Bereinigen) | `shell/env.rs::new_marker`, `url_download/progress.rs::clean_text` | Marke mit 32 Hex-Zeichen |
| `src/app/features/settings/settings-logic.ts` (`fold`, `matches`, Treffer je Bereich) und der Aufbau des Einstellungsdialogs (Suchfeld oben, Reiter senkrecht nach APG) | `src/app/features/settings/settings-logic.ts`, `settings-dialog.ts` | ein Bereich ist eine Liste von Zeilen des Dialogs statt von Schlüsseln eines Schemas; die Reiter bleiben während der Suche stehen (Reiter ohne Treffer sind gesperrt, im Reiter stehen nur die gefundenen Zeilen) statt einer Trefferliste; „Speichern“/„Abbrechen“ für den ganzen Dialog statt „gilt sofort“ |

Weitere Bausteine, die der Durchstich übernehmen wird (URL-Prüfung, Argument-Arrays, Fortschrittszeilen hinter
einer Zufallsmarke, Job mit Abbruch, pHash, atomares Schreiben, Einstellungen, Schlüsselbund, `reqwest` mit eigener
rustls-Konfiguration, URI-Schema mit Tokens, GuiExpert-Brücke, Controls, Dialoge), stehen im Design-Dokument und
kommen mit ihrer Herkunft in diese Tabelle, sobald sie im Repo sind.

## Abhängigkeiten

### npm (Laufzeit)

| Paket | Wofür |
|---|---|
| `@angular/core`, `common`, `compiler`, `platform-browser` 22 | UI-Framework (zoneless, Signals) |
| `@tauri-apps/api` 2 | `invoke`, `isTauri` – nur in den Fassaden |
| `rxjs`, `tslib` | von Angular verlangt |

| `@guiexpert/table` 1.1.121, `@guiexpert/angular-table` 22.1.121 | jede Tabelle der App (Videoliste, Slides) – verbindlich, gleicher Autor |
| `editlicious-editor` 1.3.0 | jedes mehrzeilige Textfeld (Artefakte ansehen, Produktionsvorgaben bearbeiten) – verbindlich, gleicher Autor; zur Laufzeit geladen, nicht gebündelt |

### npm (Entwicklung)

`@angular/build`, `@angular/cli`, `@angular/compiler-cli`, `typescript` (Build) · `vitest`, `jsdom` (Tests) ·
`eslint`, `@eslint/js`, `typescript-eslint`, `angular-eslint`, `@angular-eslint/builder` (Lint) · `prettier`
(Format) · `@tauri-apps/cli` (Dev-Fenster, Build, Icons).

### Crates

| Crate | Wofür |
|---|---|
| `tauri` 2, `tauri-build` | Fenster, Commands, Build |
| `serde`, `serde_json` | DTOs über die Grenze, Manifest, Einstellungen |
| `url` | URLs parsen statt mit einem Muster zu raten – schon im Baum (tauri) |
| `icu_normalizer` | NFC-Schlüssel für Targetnamen: „ü“ in zwei Unicode-Formen ist auf APFS derselbe Ordner – schon im Baum (url → idna) |
| `reqwest` (`rustls-no-provider`, `system-proxy`), `rustls` (ring), `rustls-platform-verifier` | Anbieter `anthropic`: HTTPS mit der Zertifikatsprüfung des Systems, ohne OpenSSL und ohne aws-lc – `reqwest` ist schon im Baum (tauri) |
| `tokio` (`time`, `macros`) | auf Antwort und Abbruch zugleich warten – schon im Baum (tauri) |
| `base64` | Bilder in einer KI-Anfrage – schon im Baum (tauri) |
| `keyring-core` + `apple-native-keyring-store` / `windows-native-keyring-store` / `dbus-secret-service-keyring-store` | der API-Schlüssel liegt nur im Schlüsselbund des Systems |
| `zeroize` | ein Geheimnis wird beim Freigeben aus dem Speicher gelöscht |
| `rfd` | „Wählen…“: der native Ordnerdialog hinter genau einem Command (Design 001 E2) – statt `tauri-plugin-dialog`, das `tauri-plugin-fs` mitbrächte |
| `libc` (nur Unix) | `setsid`/`killpg`: ein Kindprozess mit allem, was er startet, beenden |
| `windows-sys` (nur Windows) | Job Object für dasselbe unter Windows |
| `tempfile` (nur Tests) | Testordner und Fake-Programme |

### Mitgelieferte Dateien

| Was | Lizenz | Wofür |
|---|---|---|
| Font Awesome 4.5.0 (`src/assets/font-awesome-4.5.0/`) | Font SIL OFL 1.1, CSS MIT | Icons der gesamten UI |
| `THIRD-PARTY-NOTICES.txt` (erzeugt von `scripts/notices.mjs`) | – | Lizenztexte aller Crates, npm-Pakete und mitgelieferten Dateien; Ressource in jedem Paket |

`scripts/notices.mjs`, `scripts/release-notes.mjs`, `docs/ci/` und das Gerüst von `docs/release.md` stammen aus
Files and Folders (Design 017) und sind angepasst (Design 006).

## Sicherheit

### Content Security Policy (`src-tauri/tauri.conf.json`)

```
default-src 'self';
script-src 'self' 'wasm-unsafe-eval';
worker-src 'self';
style-src 'self' 'unsafe-inline';
img-src 'self' data: knslide: http://knslide.localhost;
font-src 'self' data:;
connect-src 'self' ipc: http://ipc.localhost
```

| Ausnahme | Begründung |
|---|---|
| `style-src 'unsafe-inline'` (+ `dangerousDisableAssetCspModification: ["style-src"]`) | Angular setzt Komponenten-Styles zur Laufzeit als `<style>`-Elemente; ohne die Ausnahme hätte die App kein CSS. Übernommen aus Files and Folders |
| `script-src 'wasm-unsafe-eval'` | `editlicious-editor` ist eine Rust-Engine als WebAssembly. Die Ausnahme erlaubt nur das Übersetzen von WebAssembly, **nicht** `eval` oder `new Function` für JavaScript – Skripte kommen weiter nur von `'self'` |
| `worker-src 'self'` | die Engine läuft in einem Web Worker, der aus dem eigenen Ordner `editlicious/` geladen wird |
| `connect-src 'self'` | der Editor holt seine `.wasm`-Datei per `fetch` aus dem eigenen Ordner; `ipc:` ist der Kanal von Tauri. Ins Netz geht nur Rust |
| `img-src knslide:` | Slide-Bilder kommen über das eigene Schema mit Tokens (`result.rs`) – kein Zugriff auf Dateien per Pfad |

Der Editor wird nicht gebündelt: `angular.json` legt `editlicious-editor.js`, `worker-*.js`, `ed_wasm.js` und
`ed_wasm_bg.wasm` als Assets nach `editlicious/`, und `shared/text-view/` lädt das Modul zur Laufzeit von dort. So
findet es Worker und Engine neben sich (sie werden relativ zum Modul gesucht) – im Dev-Server wie im Paket.

### Drops und Navigation (Design 007)

- **Alles in einem Drag ist Text einer fremden Webseite.** Das Fenster begrenzt ihn (`text/uri-list` und
  `text/plain` je 32 Ki Zeichen und nur ganze Zeilen, Markup über 128 KiB wird nicht gelesen, höchstens 50 Paare
  aus Adresse und Titel mit zusammen 16 Ki Zeichen, kein halbes Zeichen) und reicht ihn an `parse_dropped_links`;
  Rust begrenzt noch einmal (zusammen 256 KiB), prüft jede Adresse mit `urls::check_one` und nimmt höchstens
  20 Links je Drop – wie viele Zeilen der Drag eines Links trägt, bestimmt die Seite. Die Liste wächst nie über
  die 200 Zeilen, die `check_rows` auf einmal prüft. Markup wird in ein eigenes Dokument geparst (`DOMParser`), aus dem nur
  `href`, Text, `title`, `aria-label` und `alt` gelesen werden – es berührt das Dokument des Fensters nie.
- **Ein Drop nennt nie eine Datei.** `file:`, ein bloßer Pfad, `javascript:` und `data:` scheitern an `check_one`
  und werden nur gezählt; `parse_dropped` kennt weder Platte noch `PickedFiles`. Videodateien kommen weiter nur
  über den Dialog in Rust.
- **Jeder Drag von außen wird der Seite weggenommen** (`preventDefault`, keine Weitergabe), auch während ein Job
  läuft oder ein Dialog offen ist: nichts landet in einem Eingabefeld oder im Editor, nichts navigiert. Ein Drag,
  der im Fenster begann, bleibt unberührt. Dass gerade nichts angenommen wird, sagt der Hinweis – der Mauszeiger
  kann es auf macOS nicht (wry macht aus `dropEffect = 'none'` ein „kopieren“).
- **Navigation:** erlaubt sind `tauri://localhost`, `http(s)://tauri.localhost` und – nur im Dev-Build – die
  `devUrl`. Alles andere lehnt `navigation::stays_in_app` ab.
- Kein Netz: Beim Loslassen startet kein Programm. Fehlt der Titel, bleibt der Targetname leer.

### Fähigkeiten des Fensters

`src-tauri/capabilities/default.json` erlaubt nur `core:default`. Keine Plugins für Dateisystem, Shell oder HTTP –
jede Fähigkeit ist ein eigener, schmaler Command in `commands.rs`.

### Externe Programme

- Gesucht wird nur in absoluten Ordnern; ein relativer `PATH`-Eintrag wird übersprungen, ein eingestellter Pfad muss
  absolut sein und (unter Windows) auf diesem Rechner liegen.
- Die Versionsprüfung läuft in einer eigenen Prozessgruppe mit Zeitlimit (yt-dlp 20 s, sonst 5 s); hängt sie, wird
  die ganze Gruppe beendet. Gelesen werden höchstens 4 KiB, übernommen nur `[0-9A-Za-z.+_-]{1,40}`.
- Nichts davon wird geloggt.
- Jede Eingabe von ffmpeg und ffprobe steht hinter `-protocol_whitelist file` und `-format_whitelist`
  (`matroska,webm,mov,mp4,avi,mpeg,mpegts,asf,flv,ogg`, für Slide-Bilder `image2`): Ein Video – auch eines von der
  Platte des Nutzers – kann aus dem Netz stammen. ffmpeg wählt den Demuxer nach dem Inhalt; ein `ffconcat`-Skript
  oder eine Playlist mit dem Namen eines Videos würde sonst andere Dateien des Nutzers lesen (die Protokoll-Liste
  allein verhindert das nicht – Review 003 #2). Gemessen mit ffmpeg 9.1: Skript und Playlist enden mit „Format not
  on whitelist“; webm, mp4, mov, avi, ts, mkv und flv laufen, das Testvideo liefert weiter 90 Slides.
- **Cookies aus einem Browser** liest yt-dlp nur, wenn der Nutzer im Fenster einen Browser wählt
  (`--cookies-from-browser=<name>`, `ytdlp::Browser`): einer von acht festen Namen, kein Profil, kein Keyring, keine
  Cookie-Datei. Die Wahl steht am Job (`JobSpec.cookiesBrowser`), gilt für „Namen vorschlagen“ und „Start“ und wird
  **nicht gespeichert** – nach einem Neustart der App ist sie wieder „keine“. Anlass: YouTube antwortet manchen
  Anschlüssen mit „Sign in to confirm you’re not a bot“ (gemessen 02.12.2026, yt-dlp 2026.11.23, jedes Video); so
  eine Zeile wird zum Fehlercode `sign_in_required`, dessen Text auf die Auswahl zeigt. yt-dlp liest dabei den
  Cookie-Speicher des Browsers selbst (bei Chrome fragt macOS nach dem Schlüsselbund); die App sieht die Cookies nie.
- **macOS gibt die Daten anderer Apps nur mit Festplattenvollzugriff her – und fragt nicht.** Gemessen am
  02.12.2026 (macOS 27.2, App als Paket aus dem Finder gestartet, Chrome gewählt): `tccd` schreibt
  „Service kTCCServiceSystemPolicyAppDataDetailed does not allow prompting; recording denied“, der Kernel
  „System Policy: Python deny file-read-data …/Application Support/Google/Chrome“, und yt-dlp meldet
  „could not find chrome cookies database“. Aus dem Terminal läuft derselbe Aufruf, weil dort das Recht des
  Terminals zählt. Deshalb:
  - `disk_access.rs` (aus Files and Folders) **sieht nur nach**, ob der Festplattenvollzugriff an ist (Probe: die
    TCC-Datenbank öffnen – das löst nie eine Abfrage aus), und kennt die feste Adresse der Seite in den
    Systemeinstellungen. Die App gibt sich nichts selbst.
  - Wählt der Nutzer einen Browser und die Probe sagt `denied`, steht das **vor dem Start** in der Zeile „Sign-in“,
    mit dem Knopf „Systemeinstellungen öffnen“ (`open_disk_access_settings`: `/usr/bin/open` mit der festen
    Adresse, ohne Shell, nichts aus dem Fenster).
  - Eine Zeile von yt-dlp mit „cookies database“ wird `cookies_unreadable` (`ytdlp::cookies_unreadable`) – der
    Text nennt beide Ursachen: Browser nicht installiert, oder das System lässt die App nicht lesen.
  - Die App ist nur ad hoc signiert; macOS bindet die Freigabe an die Signatur. Ob sie einen neuen Build
    übersteht, ist nicht gemessen.
- `ffprobe` wird neben dem gefundenen ffmpeg erwartet und nur für lokale Dateien gestartet; seine Ausgabe ist auf
  1 MiB begrenzt.
- `whisper-cli` (optional) zählt nur, wenn `--version` mit `whisper.cpp version:` antwortet. Es bekommt jeden Wert
  als eigenes Argument (das Programm kennt weder `--opt=wert` noch `--`). Tonspur und Ergebnis liegen in einem
  Ordner `.tmp/w-<Zufallsmarke>`, der je Erkennung mit `create_dir` entsteht: ffmpeg und `whisper-cli` schreiben
  durch jeden Link, den sie unter einem bekannten Namen fänden. Ein Exit-Code 0 gilt nicht als Erfolg – nur die
  Datei, die sich lesen lässt (höchstens 64 MiB, 200 000 Wörter, 8 MiB Text).
