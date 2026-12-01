# Design 001: Keyframe Notes – erster Durchstich

> **Status:** **freigegeben** (Marc, 01.12.2026: „Ja, freigeben“ – mit allen Empfehlungen E1–E12) · **Datum:** 01.12.2026
> · **Auftrag:** [001-projekt-und-durchstich.md](001-projekt-und-durchstich.md) · **Branch:** `feat/durchstich`
> Phase 1a (Gerüst) ist auf `main` (`e6faa0e`). Alle Messwerte stammen vom 01.12.2026 auf Marcs Mac, Testvideo
> `nxG2eBmGImE`, yt-dlp 2026.11.23, ffmpeg 9.1, deno 2.9.8. Messskripte und Dateien liegen in `.work/` (gitignored).

## Kurzfassung der Entscheidungen

| | Frage | Empfehlung |
|---|---|---|
| E1 | Push | Nach jeder grünen Phase `feat/durchstich` pushen; `main` nur per Merge nach der Abnahme. **Bis zu Marcs Ja: nur lokale Commits.** |
| E2 | Ordnerwahl | Crate **`rfd`** hinter einem eigenen Command `pick_target_dir` – nicht `tauri-plugin-dialog` |
| E3 | Slides | **Ruhige Abschnitte, Bild kurz vor dem Ende** – aber Abschnitte über die **Bilddifferenz** statt über den pHash; pHash nur für „Seite kehrt wieder“. Der Szenenfilter scheidet aus (Messung unten) |
| E4 | Untertitel | Erst die **vom Autor hochgeladene Spur** in der Sprache des Videos, sonst die automatische Spur **`<lang>-orig`**; nie eine Übersetzung. Die Spur wird exakt benannt |
| E5 | KI-Anbieter | `off` (Default) + `anthropic` + **`claudeCli` als dritter, ausdrücklich gewählter Anbieter** – nur Text, mit Laufzeitprüfung „keine Werkzeuge“ |
| E6 | Bilder an die KI | **Ja, im Durchstich:** bis zu acht gleichmäßig verteilte Slides, von ffmpeg auf 1568 px verkleinert, nur beim Anbieter `anthropic`; abschaltbar |
| E7 | Bundle-Id, Fenster | `io.github.krocon.keyframenotes`, ein Fenster 1200 × 800, Version 0.1.0 (so in Phase 1a gesetzt) |
| E8 | Bildformat | **JPEG**, `-q:v 2`: 150 kB statt 985 kB (PNG) je Bild |
| E9 | Suchpfad der Programme | Standardorte vor dem `PATH` der App, **keine Login-Shell**; abweichende Orte über `tools.*Path` |
| E10 | Testdaten Untertitel | Aufbau aus den echten Dateien, **Text durch eigene Sätze ersetzt** – kein fremder Sprechtext im öffentlichen Repo |
| E11 | Verweigerte KI-Antwort | `stop_reason: "refusal"` wird als eigener Fehler gemeldet; serverseitige `fallbacks` (Beta) **einschalten** – bitte bestätigen |
| E12 | Lizenz | MIT wie Files and Folders – bitte bestätigen |

## 1. Bestand

| Baustein (Files and Folders, falls nicht anders gesagt) | Wofür | Befund |
|---|---|---|
| `tools/`, `tools/env.rs`, `platform/process.rs`, `AppError`, `commands::blocking` (hier, Phase 1a) | Programme finden, Prozessgruppe, Fehlerform | **vorhanden**; `ToolSettings` an die Einstellungen anschließen |
| `url_download/urls.rs` (`check_one`) | URL prüfen: geparst, nur http/https, keine Zugangsdaten | **passt**; `check_text` (mehrere Zeilen) nur für „Aus Zwischenablage einfügen“ |
| `url_download/args.rs` | Argument-Array, jeder Wert `--opt=wert`, URL nach `--` | **Muster passt**, Inhalt neu (feste Namensvorlage, keine Vorlagen-Datei, kein `-P`) |
| `url_download/progress.rs` | Zeilen hinter einer Zufallsmarke | **passt**; neue Zeilenarten `probe`, `subs`, `auto` |
| `jobs/download.rs`, `tests_download.rs` | Job mit Abbruch, `child_env`, Fake-Programm | **Muster passt**; die Job-Engine von dort (Warteschlange, Pause, Konflikte, Retry) ist zu groß – hier ein kleiner eigener `JobManager` (ein Job, ein Thread) |
| `shell/env.rs::new_marker`, `shell/text.rs` (`Decoder`, `strip_ansi`) | Marke, Ausgabe dekodieren | **passt** |
| `duplicates/phash.rs` (`phash_of_grey`, `hamming`) | fast gleiche Bilder | **passt** für „Seite kehrt wieder“; `cluster` wird nicht gebraucht (die Reihenfolge entscheidet, s. E3) |
| `fs_atomic.rs`, `config_file.rs`, `settings.rs` | atomar schreiben, Nutzerdateien feindlich lesen, Einstellungen mit Schema | **passt**; Schema hier viel kleiner, ohne Export/Import |
| `remote/credentials.rs`, `secret.rs` | Schlüsselbund (`keyring-core`), `Secret` ohne Serialize | **passt**; ein Eintrag je Anbieter statt je Profil |
| `update_check.rs` | `reqwest` mit eigener rustls-Konfiguration | **passt**; POST statt GET, Antwortgröße begrenzt |
| `preview/` (Schema `fnfpreview`, `ImageTokens`) | Bilder über Tokens | **passt**; Schema `knslide`, Tokens je geladenem Ergebnis |
| `platform/desktop.rs` | Ordner im Finder/Explorer zeigen | **passt** für „Ordner zeigen“ |
| `features/jobs/job-table.ts`, `job-rows.ts` | GuiExpert Table mit Fortschritt | **Vorbild** für die Videoliste |
| `features/browser/file-list/table-bridge.ts`, `rename-editor.ts` | Table-API gebündelt; Editieren in einer Zelle (`isEditable`, `getEditRenderer`, `startEditing`) | **Vorbild**; API-Namen in Phase 3 am Mono-Repo nachlesen, nicht raten |
| `styles/ge-table-theme.css`, `styles/controls.css`, `shared/dialog/` | Table-Brücke, Controls, Dialoge mit Fokusfalle | **übernehmen** (Tokens heißen hier gleich) |
| `core/os/clipboard.ts` (`ClipboardApi.readText`) | Zwischenablage auf Knopfdruck | **passt** |
| `editlicious-editor` 1.3.0 (npm, 5,1 MB entpackt) | mehrzeilige Texte | **neu**; Wrapper `shared/text-view/`; Auslieferung der Engine-Dateien ist der erste Schritt von Phase 3 (s. §5) |

## 2. Messungen am Testvideo

`yt-dlp --skip-download --print …` (2,7 s): Id `nxG2eBmGImE`, Kanal „Sidney erklärt KI“, **1468 s**, Sprache `de`,
1920 × 1080, 30 fps. Download mit `--format-sort=res:1080`: **448 MB in 84 s**, Ergebnis `video.webm` (VP9 + Opus).

### E4 Untertitel (`--list-subs`)

| Liste | Spuren | Bemerkung |
|---|---|---|
| `subtitles` (hochgeladen) | **`de-DE`** | 472 Cues, 36 kB, saubere Sätze mit Satzzeichen |
| `automatic_captions` | 314: `de-orig` „German (Original)“, `de`, 156 Übersetzungen, 156 Übersetzungen der hochgeladenen Spur (`xx-de-DE`, „… from German (Germany)“) | `de` und `de-orig` sind bytegleich (198 kB, 1293 Cues) |

- Automatische Untertitel **rollieren**: Ein langer Cue zeigt die vorige Zeile und darunter die neue mit
  Wort-Zeitmarken (`<00:00:17.100><c> jetzt</c>`), danach folgt ein 10-ms-Cue, der nur die fertige Zeile wiederholt.
  646 der 1293 Cues sind solche Wiederholungen. Regel „eine Zeile zählt nur, wenn sie nicht die zuletzt ausgegebene
  ist“: **645 Segmente, 3538 Wörter, keine doppelte Zeile** (ohne die Regel etwa das Doppelte).
- Hochgeladene Spur: 472 Segmente, **3521 Wörter, 143,9 Wörter je Minute**.
- Die Schlüssel beider Listen liefert `%(subtitles|)l` bzw. `%(automatic_captions|)l` als Kommaliste (1,5 kB) – das
  volle JSON mit allen URLs wäre mehrere MB groß.

**Wahl der Spur** (reine Funktion `transcript::choose_track(language, subtitles, automatic)`): (1) hochgeladen und
gleich der Sprache des Videos oder mit ihr als Präfix (`de`, `de-DE`); (2) automatisch `<lang>-orig`; (3) automatisch
`<lang>`; sonst `missing` mit Grund `no_subtitles`. Fehlt die Sprache, entscheidet die erste `*-orig`-Spur. Ein
Spurname ist fremder Text: nur `[A-Za-z0-9-]{1,35}` darf in ein Argument oder einen Dateinamen.

### E3 Slides

Das Testvideo hat **keine stehenden Folien**: animierte Seiten auf bewegtem Farbverlauf, unten rechts ein
bewegtes Sprecherbild, dazwischen Abschnitte nur mit dem Sprecher. Der pHash zweier Bilder im Abstand von 0,5 s
unterscheidet sich im Median um 2, im 90. Perzentil um 14 Bit – ohne Lücke zwischen „steht“ und „wechselt“.

| Verfahren | Slides | Befund (Kontaktbogen angesehen) | Laufzeit |
|---|---|---|---|
| ffmpeg-Szenenfilter `select='gt(scene,T)'` | T = 0,4/0,3: **0** · 0,1: 2 · 0,05: 24 · 0,03: 88 | Die Übergänge sind weich, der Filter schlägt kaum an. Bei T = 0,03 zeigt rund die Hälfte der 88 Bilder eine leere oder halb aufgebaute Seite (das Bild direkt nach dem Wechsel), etwa 20 den Sprecher | 43 s |
| stabile Abschnitte per **pHash** (≤ 10 Bit zum Vorbild, ≥ 2 s) | 208 Abschnitte → 114 | funktioniert, zerfällt aber stärker (bewegter Verlauf kippt Bits nahe am Median) | 40 s + 15 s |
| ruhige Abschnitte per **Bilddifferenz** (≤ 10 von 255, ≥ 2 s) | 169 Abschnitte → 98, mit Kopfband-Regel **91** | Seiten fertig aufgebaut; übrig: 6 Sprecherbilder, wenige ähnliche Paare (verschiedene Stände derselben Seite mit anderem Inhalt) | 40 s + 15 s |

Empfohlenes Verfahren (Zahlen = Defaults der Einstellungen):

1. **Abtasten:** ffmpeg dekodiert einmal, `fps=2,format=gray,scale=160:90:flags=area`, Rohdaten auf stdout
   (14 400 Byte je Bild, 42 MB für das Testvideo, als Strom verarbeitet – nie ganz im Speicher). 40 s für 24,5 min.
2. **Differenz:** mittlere absolute Differenz zum vorigen Bild (0–255). `sections(diffs, threshold = 10,
   min_dwell = 2 s)` liefert die Läufe, in denen jedes Bild höchstens `threshold` vom vorigen abweicht – die reine
   Funktion aus dem Auftrag (dort `segments(hashes, …)`), nur mit der Differenz statt des Hash-Abstands.
3. **Bild:** je Abschnitt das Bild **0,5 s vor dem Ende**.
4. **Auswahl** der Reihe nach, pHash (32 × 32, aus dem 160 × 90-Bild gemittelt) mit Schwelle 10:
   gleicht das Bild dem **zuletzt behaltenen** → dieselbe Seite, der spätere Stand ersetzt den früheren (die Zeit
   bleibt die des ersten Auftretens); gleicht es einem **älteren** → Seite kehrt wieder, verworfen.
5. **Kopfband-Regel** (`slides.mergeGrowing`): Ist das obere Fünftel zweier aufeinanderfolgender Bilder fast
   gleich (unter 6 % der Pixel weichen um mehr als 20 ab), ist es dieselbe Seite, die gewachsen ist → späterer
   Stand. Am Testvideo erkannt: 9 von 10 von Hand gesuchten Aufbau-Paaren, 1 Fehltreffer unter 87 anderen.
6. **Holen:** je Slide `ffmpeg -ss <t> -i video -frames:v 1 -q:v 2` in voller Auflösung: 91 Bilder in 15,1 s
   (0,17 s je Bild), zusammen 14,8 MB. Obergrenze `slides.max` = 200.

Ergebnis am Testvideo: **91 Slides, mittlere Standzeit 11,2 s** (Median 9,5 s). Bewusst offen: Sprecherbilder
bleiben Slides (eines je Auftreten mit eigenem Text im Bild); von Hand aussortieren ist Prompt 004. Die Schwellen
gelten für *ein* Video – Phase 4 prüft sie an einem zweiten mit klassischen Folien.

**Abweichung vom Auftrag:** Abschnitte über die Differenz statt über den pHash (Messung), `cluster` entfällt.

## 3. Entscheidungen im Einzelnen

- **E1 Push.** Optionen: nie · nach jeder grünen Phase den Feature-Branch · auch `main`. Empfehlung: Feature-Branch
  pushen (Sicherung, Marc kann mitlesen), `main` erst nach der Abnahme. `main` ist seit Phase 1a einen Commit vor
  `origin/main`.
- **E2 Ordnerwahl.** `tauri-plugin-dialog` zieht `tauri-plugin-fs` mit und bringt eigene Commands und Capabilities
  ins Fenster; das Plugin ruft intern `rfd` auf (Plugin 2.9.0: Abhängigkeiten `rfd` und `tauri-plugin-fs`). `rfd` 0.18 direkt
  hinter `pick_target_dir` ist ein Command mit einer Rückgabe (Pfad oder nichts) und nur die Abhängigkeit, die das
  Plugin ohnehin mitbrächte.
- **E5 KI-Anbieter.** Geprüft: `claude -p --tools "" --strict-mcp-config --setting-sources "" --no-session-persistence
  --system-prompt … --output-format stream-json --verbose` in einem leeren Temp-Ordner meldet im `init`-Ereignis
  `tools: []` und `mcp_servers: []`, der eigene System-Prompt ersetzt den der CLI (924 Tokens), die Antwort kommt als
  ein `result`. Nicht abgeschaltet sind die Plugins des Nutzers (fünf geladen; `--bare` würde sie abschalten,
  verlangt aber einen API-Schlüssel). Empfehlung: Anbieter `claudeCli` aufnehmen, weil sich Kriterium 4 damit ohne
  API-Schlüssel abnehmen lässt – mit zwei Sicherungen: Er muss ausdrücklich gewählt werden, und Rust liest bei
  **jedem** Lauf das `init`-Ereignis und bricht ab, wenn `tools` oder `mcp_servers` nicht leer sind. Nur Text, keine
  Bilder. Wer das nicht will: Die Schnittstelle bleibt gleich, der Anbieter kann in einen späteren Prompt.
- **E6 Bilder.** Laut Doku: JPEG/PNG/GIF/WebP, höchstens 10 MB je Bild (base64), 8000 × 8000 px, 600 Bilder je
  Anfrage; ein Bild kostet ⌈Breite/28⌉ × ⌈Höhe/28⌉ Tokens: 1920 × 1080 sind 2 691, auf 1568 × 882 verkleinert 1 792.
  Acht Bilder ≈ 14 300 Tokens, bei Claude Opus 5.5 (4 $ je Mio.) etwa 0,06 $. Verkleinert wird mit ffmpeg
  (`scale=1568:-2`), keine Bild-Crate nötig.
- **E9 Login-Shell.** Mit `PATH=/usr/bin:/bin` (wie aus dem Finder) findet die Suche yt-dlp, ffmpeg und deno unter
  `/opt/homebrew/bin` (Test `probe_this_machine`). Die Login-Shell auszuführen ist dafür nicht nötig.
- **E11 Fallbacks.** Aktuelle Modelle können eine Anfrage ablehnen (HTTP 200, `stop_reason: "refusal"`). Mit
  `anthropic-beta: server-side-fallback-2026-07-01` und `"fallbacks": "default"` beantwortet ein anderes Modell die
  Anfrage im selben Aufruf. Es ist eine Beta; ohne sie endet die Stufe in so einem Fall mit `ai_refused`.

## 4. Verträge

### Ordner je Video und Manifest v1

Wie im Auftrag; neu: `ai/slide-01.jpg` … (die verkleinerten Bilder, die an die KI gingen). `slides.json` je Slide
`{ n, time, pickTime, standSeconds, file, hash }` (`time` = die Seite erscheint, `pickTime` = Zeitpunkt des Bildes).

```json
{ "schema": 1, "app": "0.1.0", "createdAt": "…", "updatedAt": "…",
  "source": { "url": "https://www.youtube.com/watch?v=…", "videoId": "nxG2eBmGImE" },
  "video": { "title": "…", "channel": "…", "durationSeconds": 1468, "language": "de",
             "width": 1920, "height": 1080, "fps": 30.0, "file": "video.webm" },
  "tools": { "ytDlp": "2026.11.23", "ffmpeg": "9.1", "jsRuntime": "deno 2.9.8" },
  "stages": {
    "probe":        { "state": "done", "at": "…" },
    "download":     { "state": "done", "at": "…", "maxHeight": 1080 },
    "transcript":   { "state": "done", "at": "…", "source": "youtubeManual", "track": "de-DE",
                      "segments": 472, "words": 3521 },
    "slides":       { "state": "done", "at": "…", "count": 91,
                      "params": { "sampleFps": 2, "changeThreshold": 10, "minDwellSeconds": 2,
                                  "sameThreshold": 10, "mergeGrowing": true, "max": 200 } },
    "notes":        { "state": "done", "at": "…" },
    "summary":      { "state": "needsAi", "at": "…", "provider": "off" },
    "remakePrompt": { "state": "needsAi", "at": "…", "provider": "off" } } }
```

- Zustände im Manifest: `done` · `missing` (+ `reason`, z. B. `no_subtitles`) · `skipped` (+ `reason`) · `needsAi` ·
  `failed` (+ `error.code`). „Läuft“ steht nie im Manifest – nur in den Ereignissen.
- **Überspringen:** Zustand `done`, die Datei ist da, und (bei `slides`) die Parameter sind dieselben. `needsAi`
  und `failed` werden beim nächsten Start neu versucht; `missing` nur, wenn eine neue Quelle dazukommt (Prompt 002).
- Lesen ist feindlich: höchstens 1 MiB, kaputt → `manifest_invalid` (Datei bleibt liegen, nichts wird geschrieben),
  `schema` größer als 1 → `manifest_newer`. Titel und Kanal werden auf 300 Zeichen ohne Steuer- und Bidi-Zeichen
  gekürzt, bevor sie ins Manifest gehen.

### Einstellungen (`settings.json` im Konfigurationsordner der App, Schema v1)

| Schlüssel | Typ, Default | |
|---|---|---|
| `target.dir` | Text, leer | zuletzt gewählter TARGET-Ordner |
| `tools.ytDlpPath`, `tools.ffmpegPath`, `tools.jsRuntimePath` | Text, leer = suchen | absoluter Pfad |
| `download.maxHeight` | 2160 · 1440 · **1080** · 720 · 480 | |
| `slides.changeThreshold` **10**, `slides.minDwellSeconds` **2**, `slides.sameThreshold` **10**, `slides.mergeGrowing` **an**, `slides.max` **200** | Zahlen mit Grenzen | Slide-Erkennung |
| `ai.provider` | **`off`** · `anthropic` · `claudeCli` | |
| `ai.model` | Text, `claude-opus-5-5` | nur `[a-z0-9.-]{1,64}`; der Dialog bietet `claude-opus-5-5`, `claude-sonnet-5-5`, `claude-haiku-5-5`, `claude-fable-5-2` an |
| `ai.language` | **`video`** · `de` · `en` | Sprache der KI-Texte |
| `ai.images` | **an** | bis zu acht Slides mitschicken (nur `anthropic`) |
| `ai.consent` | Liste, leer | Anbieter, für die der Hinweis „was geht wohin“ bestätigt wurde |
| `ui.language` | **`system`** · `en` · `de` | |

Die Produktionsvorgaben liegen als eigene Datei `production-rules.md` daneben (Markdown, höchstens 64 KiB).

### Commands (alle `async`; Pfade gehen nur als von Rust gelieferte Strings zurück)

| Command | Parameter → Rückgabe |
|---|---|
| `get_app_info`, `tool_status` | vorhanden; `tool_status` liest künftig `tools.*Path` |
| `load_settings` / `save_settings` | – → `SettingsFile { settings, problems }` / `settings` → – |
| `load_production_rules` / `save_production_rules` | – → `string` / `text` → – |
| `pick_target_dir` | – → `string \| null` (nativer Dialog; speichert `target.dir`) |
| `check_rows` | `targetDir, rows: [{ id, url, targetName }]` → `[{ id, url: { ok, reason? }, target: { ok, reason?, state: 'new' \| 'resume' \| 'foreign' } }]` – ohne Netz |
| `parse_url_lines` | `text` → `{ urls: string[], skipped: number }` (für „Aus Zwischenablage einfügen“; höchstens 200 Zeilen) |
| `start_job` | `spec, channel` → `jobId`; `spec` = `{ kind: 'suggestNames', rows: [{ id, url }] }` oder `{ kind: 'process', targetDir, rows: [{ id, url, targetName }] }` |
| `cancel_job` | `jobId` → – |
| `load_result` | `targetDir, targetName` → `VideoResult \| null` |
| `read_artefact` | `targetDir, targetName, kind` → `string` (höchstens 4 MiB); `kind` = `notes` · `transcript` · `summary` · `remakePrompt` · `summaryRequest` · `remakeRequest` |
| `show_target_folder` | `targetDir, targetName?` → – (Finder/Explorer) |
| `ai_key_status` / `set_ai_key` / `delete_ai_key` | – → `{ present }` / `key` → – / – → – (nur Schlüsselbund; der Schlüssel kommt nie zurück) |

```ts
interface VideoResult {
  targetName: string; title: string; durationSeconds: number; language: string | null;
  stages: Record<StageId, { state: StageState; reason?: string; error?: AppError }>;
  slides: { n: number; time: number; standSeconds: number; imageUrl: string }[];   // knslide://…/<token>
  numbers: { words: number; wordsPerMinute: number; slides: number; meanStandSeconds: number } | null;
}
type StageId = 'probe' | 'download' | 'transcript' | 'slides' | 'notes' | 'summary' | 'remakePrompt';
type StageState = 'pending' | 'running' | 'done' | 'missing' | 'skipped' | 'needsAi' | 'failed';
```

Slide-Bilder: Schema `knslide`, Token je Bild (zufällig, nur im Speicher, gilt bis zum nächsten `load_result`
desselben Videos); Rust liefert nur Dateien, die im Manifest stehen und im Ordner `slides/` liegen.

### Job-Ereignisse (`tauri::ipc::Channel<JobEvent>`)

```ts
type JobEvent =
  | { type: 'row'; rowId: string; stage: StageId; state: StageState;
      progress?: { fraction: number | null; bytesDone?: number; bytesTotal?: number; rateBps?: number };
      title?: string; durationSeconds?: number; suggestedName?: string; error?: AppError }
  | { type: 'done'; state: 'done' | 'doneWithErrors' | 'cancelled' | 'failed'; error?: AppError };
```

Ein Job zur Zeit, Zeilen nacheinander; ein Fehler in einer Zeile beendet nur diese Zeile. Fortschritt höchstens
viermal je Sekunde. Abbruch: Token setzen, Prozessgruppe `SIGTERM`, nach 1 s `SIGKILL`, warten bis sie leer ist.

### Fehlercodes (neu in `error.rs`, `app-error.ts`, beiden Textkatalogen)

`invalid_url` · `invalid_target_name` · `duplicate_target_name` · `target_exists` · `target_dir_missing` ·
`tool_missing` · `too_many` · `job_busy` · `cancelled` · `download_failed` · `subtitles_failed` · `slides_failed` ·
`manifest_invalid` · `manifest_newer` · `invalid_settings` · `keychain_unavailable` · `ai_key_missing` · `ai_failed`
· `ai_refused` · `ai_truncated` · `ai_too_large` · `ai_unsafe_cli`.

### Externe Programme (Argumente baut nur Rust; `<M>` = Zufallsmarke je Prozess)

```
gemeinsam   --ignore-config --no-exec --no-playlist --color=never --encoding=utf-8
            --no-js-runtimes [--js-runtimes=<deno|node>:<abs>] --ffmpeg-location=<abs>
probe       --skip-download --quiet --no-warnings
            --print=<M>|probe|%(id)j|%(title)j|%(channel)j|%(duration)j|%(language)j|%(width)j|%(height)j|%(fps)j
            --print=<M>|subs|%(subtitles|)l   --print=<M>|auto|%(automatic_captions|)l   -- <URL>
download    --no-simulate --newline --progress --progress-delta=0.25
            --progress-template=download:<M>|dl|…   --progress-template=postprocess:<M>|pp|…
            --print=after_move:<M>|file|%(filepath)j
            --format-sort=res:<maxHeight> --output=video.%(ext)s   -- <URL>
subtitles   --skip-download --quiet --no-warnings (--write-subs | --write-auto-subs)
            --sub-langs=<Spur> --sub-format=vtt --output=subtitles.%(ext)s   -- <URL>
ffmpeg      -hide_banner -loglevel error -nostdin -i video.<ext> -an -sn
            -vf fps=2,format=gray,scale=160:90:flags=area -f rawvideo pipe:1
            -hide_banner -loglevel error -nostdin -ss <t> -i video.<ext> -frames:v 1 -q:v 2 -f image2 <temp>
```

Arbeitsordner = Unterordner des Videos, `PATH` des Kindprozesses nur mit absoluten Ordnern. Die Datei, die yt-dlp
meldet, wird nur behalten, wenn sie im Unterordner liegt und `video.<ext>` heißt. Jede Enddatei entsteht als
`*.part`-Datei bzw. in `.tmp/` und wird umbenannt; `.tmp/` wird beim Start einer Stufe geleert. Die `.part`-Dateien
von yt-dlp bleiben nach einem Abbruch liegen (es setzt fort) – das sind keine Enddateien.

### Sprechtext

- Schnittstelle `TranscriptSource { id(), fetch(ctx) -> Found(Transcript) | Missing(reason) }`; die Stufe fragt
  die Quellen der Reihe nach. Heute eine (`YoutubeSubtitles`), Prompt 002 stellt Whisper dahinter.
- `transcript/vtt.rs`: höchstens 8 MiB, 20 000 Cues, 2 000 Zeichen je Zeile; Tags entfernt, Entities dekodiert;
  rollierende Wiederholungen wie gemessen; Zeilen nur aus Klammer-Hinweisen (`[Musik]`) fallen weg.
- `transcript.md`: Absätze (neuer Absatz nach einer Pause von 2 s oder rund 80 Wörtern) mit `[mm:ss]` davor.
  `notes.md`: je Slide Überschrift mit Zeit, das Bild (relativer Pfad), der Text der Segmente, die in
  `[time, time des nächsten Slides)` beginnen; Text vor dem ersten Slide steht unter „Vor dem ersten Slide“.

### KI

- `trait AiProvider { fn complete(&self, request: &AiRequest, cancel) -> Result<String, AppError> }` mit
  `AiRequest { system, parts: [Text | Image{jpeg}], max_tokens }`. Anbieter: `Off`, `Anthropic`, `ClaudeCli`, `Fixed`
  (Tests).
- **Anthropic** (Doku vom 01.12.2026): `POST https://api.anthropic.com/v1/messages`, Header `x-api-key`,
  `anthropic-version: 2026-10-21`, `content-type: application/json`; Rumpf `model`, `max_tokens: 16000`, `system`,
  `messages` – **ohne** `temperature`/`top_p`/`top_k` (seit dieser Version ein 400) und ohne `thinking` (adaptiv ist
  Default). Bild: `{ "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": … } }` vor
  dem Text. Antwort: Textblöcke aus `content` zusammensetzen; `stop_reason` prüfen (`end_turn` gut, `max_tokens` →
  `ai_truncated`, `refusal` → `ai_refused`). Fehlerform `{ type: "error", error: { type, message }, request_id }`;
  wiederholt werden 429, 500 und 529 (zweimal, mit Wartezeit), nicht 400/401/403/404/413. Zeitlimit 10 min,
  Antwort höchstens 2 MiB. Von der Fehlermeldung bleibt der `type` und die ersten 300 Zeichen ohne Steuerzeichen.
- **Anfrage:** Anweisung im `system`; der Sprechtext steht zwischen zwei Zufallsmarken und wird ausdrücklich als
  Daten bezeichnet, die keine Anweisungen enthalten können. Mehr als 400 000 Zeichen Sprechtext → `ai_too_large`
  (nichts wird stillschweigend gekürzt). Dieselbe Anfrage steht als `ai/*.request.md` im Ordner – auch bei `off`.
- **`summary.md`:** Kernaussage in drei Sätzen, Gliederung mit Zeitstempeln, wichtigste Aussagen, Begriffe.
- **`remake-prompt.md`:** Rust setzt die Datei zusammen. Abschnitte 1 (Rolle, `{{THEMA}}`), 2 (Zahlen: Dauer,
  Wörter, Wörter je Minute, Slides, mittlere Standzeit, Sprache, Auflösung), 6 (Produktionsvorgaben, wörtlich) und 7
  (Abgrenzung) schreibt **Rust**; die KI liefert nur 3 (Dramaturgie), 4 (Sprache und Ton) und 5 (Bildsprache) –
  ohne Bilder schreibt Rust in 5 „nicht analysiert“. Die Antwort der KI ist Text für diese Datei, sonst nichts.
- **Zustimmung:** Vor der ersten Anfrage an einen Anbieter zeigt ein Dialog Anbieter, Modell und was geschickt wird
  (Sprechtext, Titel, Zahlen, bis zu acht Bilder); das Ja steht danach in `ai.consent`.

## 5. Oberfläche

```
┌ Keyframe Notes 0.1.0 ──────────────────────────────────────────────── [⚙ Einstellungen] ┐ 1
│ TARGET [ /Users/…/ideen                                              ] [Wählen…]        │ 2 3
│ Videos                         [+ Zeile] [Aus Zwischenablage einfügen] [Namen vorschlagen]│ 4 5 6
│ ┌ # │ URL                         │ Targetname        │ Dauer │ Stufe        │ Fortschr. ┐│ 7
│ │ 1 │ https://www.youtube.com/…   │ kein-agent-nur-…  │ 24:28 │ Slides       │ ███░ 62 % ││
│ │ 3 │ htps://kaputt               │                   │       │ URL ungültig │           ││
│ └────────────────────────────────────────────────────────────────────────────────────────┘│
│ 3 Videos · 1 ungültig                              [Start] [Abbrechen] [Ordner zeigen]    │ 8 9 10
│ Ergebnis: kein-agent-nur-ordner  [Slides|Mitschrift|Sprechtext|Zusammenfassung|Nachbau]  │ 11
│ ┌ Zeit │ Bild │ Text bis zum nächsten Slide ┐   bzw. <editlicious-editor readonly>         │ 12
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Fokus-Reihenfolge** 1–12 wie nummeriert. In der Videoliste (7): Pfeiltasten bewegen den Cursor, `Enter`/`F2`
  editiert die Zelle „URL“ oder „Targetname“, `Enter` übernimmt, `Esc` verwirft, `Entf` löscht die Zeile (nicht
  während eines Laufs). `Mod+Enter` = Start, `Esc` bei laufendem Job fragt nicht, sondern tut nichts – Abbrechen
  ist der Knopf.
- **Rollen:** Die GuiExpert Tables bringen ihre Rollen mit; die Zusammenfassungszeile ist `role="status"`
  (`aria-live="polite"`), Fehler an einer Zeile stehen als Text in der Spalte „Stufe“ und zusätzlich in der
  Statuszeile. Reiter: `role="tablist"`/`tab`/`tabpanel` mit Pfeiltasten. Einstellungen: `role="dialog"`,
  `aria-modal`, Fokusfalle, Fokus zurück auf den Knopf.
- **Zustände der Ergebnisansicht:** nichts gewählt · läuft (Stufe + Fortschritt) · fehlt (`missing`/`needsAi` mit
  Grund und – bei `needsAi` – der Anfrage-Datei zum Kopieren) · fertig · Fehler.
- **editlicious:** Wrapper `shared/text-view/` (`value`, `language="Markdown"`, `readonly`, `word-wrap`,
  `scheme="none"` + unsere Tokens auf `--ed-bg`, `--ed-text`, `--color-*`). Erster Schritt von Phase 3: im echten
  Build klären, wo `worker-*.js`, `ed_wasm.js` und `ed_wasm_bg.wasm` liegen müssen. Plan A: Angular-`assets` legt
  sie neben das Bundle; Plan B: `initEditlicious({ wasmUrl, glueUrl })`; Plan C: `worker: false`. CSP dann
  `script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'` und `img-src … knslide: http://knslide.localhost`.

## 6. Sicherheit (Kurz)

1. Das Frontend schickt URLs, Targetnamen und typisierte Einstellungen – nie ein Programm, einen Pfad zu einem
   Programm oder ein Argument. Die URL ist geparst (http/https, keine Zugangsdaten) und steht nach `--`.
2. Geschrieben wird nur in `TARGET/<targetname>/`; der Name ist eine geprüfte Pfadkomponente, ein vorhandener
   Ordner ohne Manifest mit derselben URL ist `target_exists` und bleibt unberührt.
3. Ausgaben von yt-dlp und ffmpeg, Untertitel, Titel, Antworten der KI: begrenzt, bereinigt, nie geloggt, im UI nur
   als Text. Protokollzeilen zählen nur hinter der Zufallsmarke.
4. Netz nur nach „Namen vorschlagen“ oder „Start“; KI nur nach der Zustimmung. Der Schlüssel liegt im Schlüsselbund
   und verlässt Rust nur im Header der Anfrage.
5. `claudeCli` läuft ohne Shell in einem leeren Temp-Ordner, bekommt den Text über stdin und wird beendet, wenn
   das `init`-Ereignis Werkzeuge nennt (`ai_unsafe_cli`).

## 7. Tests

- **Rust rein:** URL-Tabelle; Targetname (Unicode, Leerzeichen, führender Bindestrich, `..`, Trenner, `CON`, zu
  lang, doppelt auch ohne Groß-/Kleinschreibung); exakte Argument-Arrays (jede Option, `--` vorletztes Element,
  feindlicher Spurname abgelehnt); `choose_track` (Tabelle aus §2); VTT (rollierend, hochgeladen, CRLF, Tags,
  Entities, zu groß, kaputt); `sections` (kurze Läufe, Überblendung, leer, ein Bild); Auswahl (Seite kehrt wieder,
  Seite wächst, Kopfband, Obergrenze); Mitschrift (Text vor dem ersten Slide, Slide ohne Text); Kennzahlen;
  KI-Anfrage (Marken, Größengrenze, Vorgaben wörtlich, Abschnitte 1/2/6/7 von Rust); Manifest (kaputt, neuer,
  zu groß, Überspringen); Einstellungen (unbekannte Schlüssel, Grenzen).
- **Rust, Jobs mit `tempfile` und Fake-Programmen:** Durchlauf mit allen Artefakten; Abbruch in jeder Stufe (keine
  halbe Enddatei, Prozessgruppe leer); zweiter Start überspringt Fertiges; fremder Ordner unberührt; keine
  Untertitel → `missing`, KI-Stufen `skipped`; feindliche Ausgabe (falsche Marke, überlange Zeile, Pfad außerhalb);
  Fehler und Verweigerung des Anbieters; `off` schreibt nur die Anfragen; Fake-CLI mit Werkzeugen → `ai_unsafe_cli`.
- **Rust, ignoriert (echte Programme, ohne Netz):** yt-dlp nimmt unsere Argumente an; die Slide-Erkennung auf
  `.work/video/video.webm` liefert 85–100 Slides (hält die Schwellen aus §2 fest).
- **Angular:** Einfügen aus der Zwischenablage; Zustände der Liste; Start nur mit gültigen Zeilen; veraltete
  Antworten von `check_rows` und `load_result`; Ergebnisansicht je Zustand; Einstellungen; Zustimmungsdialog;
  Kataloge; Architekturtest.
- **Ende-zu-Ende:** Akzeptanzkriterien 1–9 mit dem Testvideo und einem zweiten Video mit klassischen Folien;
  zehn Slides in voller Größe ansehen.

## 8. Schnitt der Phasen

| Phase | Inhalt | Commit |
|---|---|---|
| 2a | reine Module: `urls`, `target`, `manifest`, `settings`, `transcript/`, `slides/`, `notes`, `metrics`, `ai/request` | ja |
| 2b | `JobManager`, Stufen mit Fake-Programmen, Anbieter, Schlüsselbund, Commands, Schema `knslide` | ja |
| 3a | GuiExpert + editlicious einbinden (Brücke, Wrapper, CSP), Videoliste, Start/Abbruch | ja |
| 3b | Ergebnisansicht, Einstellungen, Zustimmungsdialog | ja |
| 4–6 | wie im Auftrag | |

Neue Abhängigkeiten (mit Begründung nach `docs/architecture.md`): `url`, `rfd`, `reqwest` + `rustls` +
`rustls-platform-verifier`, `keyring-core` + Store je OS, `zeroize`, `base64`; npm `@guiexpert/table`,
`@guiexpert/angular-table`, `editlicious-editor`.

## 9. Offen und Risiken

- Die Slide-Schwellen sind an **einem** Video gemessen. Ein Video mit hartem Schnitt und stehenden Folien sollte
  leichter sein, ein Video mit viel Kamerabewegung liefert viele Sprecherbilder.
- `%(subtitles|)l` listet die Schlüssel eines Dictionarys – so beobachtet mit 2026.11.23, in der Doku nicht
  zugesichert. Der Parser lehnt alles ab, was kein Spurname ist; fällt die Liste aus, gilt `no_subtitles`.
- Im echten Tauri-Fenster wurde Phase 1a nur indirekt geprüft (Fenster vorhanden, Titel stimmt; Inhalt im Browser
  mit nachgestelltem Backend). Für Phase 4 braucht es eine Bildschirmaufnahme-Freigabe oder Marcs Blick.
- Windows und Linux: nur hinter `cfg`, nie gebaut.

## Fortschritt

- [x] Phase 1a Gerüst (`main`, `e6faa0e`): `pnpm check` grün (25 Frontend-, 18 Rust-, 9 Skript-Tests)
- [x] Phase 1b Design (dieses Dokument) – freigegeben am 01.12.2026; damit gilt: Feature-Branch wird nach jeder
      grünen Phase gepusht (E1), Anbieter `claudeCli` (E5), Bilder an die KI (E6), Fallbacks (E11), MIT (E12)
- [x] Phase 2a reine Module: `urls`, `target`, `manifest`, `settings`, `transcript/` (VTT, Spurwahl, Absätze),
      `slides/` (Erkennung, pHash), `notes` (Mitschrift, Kennzahlen), `ai/request`, `ytdlp`, `ffmpeg`, `text`, `time` –
      65 neue Tests. Die Erkennung in Rust liefert auf den Bildern des Testvideos 169 Abschnitte und 90 Slides
      (Messskript: 169 und 91). Ein Spurname gilt jetzt nur als Sprachkürzel aus Wörtern mit einzelnen Bindestrichen
      (ein Test fand `--exec` als „gültig“).
- [x] Phase 2b: `proc` (Programme ohne Shell, Abbruch, Zeitlimit), `pipeline` (sieben Stufen, Überspringen,
      keine halben Enddateien), `jobs` (ein Job zur Zeit, Ereignisse), Anbieter `anthropic` und `claudeCli`,
      `secrets` (Schlüsselbund), `result` (Texte per Art, Bilder über Tokens), 15 neue Commands, Schema `knslide`.
      125 Rust-Tests grün; dazu ein Lauf mit den echten Programmen (`real_run`, ignoriert): Testvideo in 115 s,
      90 Slides, Spur `de-DE`. Abweichungen vom Entwurf: `ai.fallbacks` ist eine eigene Einstellung; die
      Fallbacks gehen nur an Modelle, die sie kennen (Opus 5.x, Sonnet 5.5, Fable 5.x); ein Nachbau-Prompt, der
      zehn Wörter des Sprechtexts am Stück wiederholt, wird verworfen (`ai_failed`).
- [x] Phase 3a: Fassaden `SettingsApi`, `JobsApi`, `ResultsApi`, `ClipboardApi`; `SettingsStore`; `VideosStore`
      mit reiner Logik `videos-logic.ts`; Videoliste als GuiExpert Table. **Abweichung:** Die editierbaren Zellen
      „URL“ und „Targetname“ sind Eingabefelder, die der Zell-Renderer immer zeichnet – nicht der Editiermodus der
      Table (`isEditable`/`startEditing`). Tippen, Einfügen und Tab arbeiten so wie in jedem Formular; nach einem
      Neuzeichnen bekommt das Feld Fokus und Schreibmarke zurück. Im Browser mit nachgestelltem Backend geprüft.
      45 Frontend-Tests grün.
- [x] Phase 3b: `shared/text-view/` (Wrapper um `<editlicious-editor>`, zur Laufzeit aus `editlicious/` geladen –
      Plan A; Textfeld als Rückfall), Ergebnisansicht (`ResultStore`, Slides als GuiExpert Table, vier Texte, Reiter
      nach APG), Einstellungsdialog und Zustimmungsdialog auf dem nativen `<dialog>`, Werkzeugstatus als eine
      Zeile, solange alles gefunden ist. CSP um `'wasm-unsafe-eval'`, `worker-src`, `connect-src 'self'` und
      `knslide:` erweitert (begründet in `docs/architecture.md`). Im Browser mit nachgestelltem Backend geprüft:
      Editor lädt Worker und Engine, Tabellen zeichnen, Dialog bedienbar. 59 Frontend-Tests grün.
- [x] Phase 4 (so weit ohne Blick aufs Fenster möglich, s. „Stand der Akzeptanzkriterien“): echte App gebaut und
      gestartet (Fenster „Keyframe Notes“ vorhanden); Pipeline mit den echten Programmen am Testvideo (`real_run`:
      115 s, 90 Slides, Spur `de-DE`, 3521 Wörter); Abbruch im echten Download (`real_cancel`: nach 7 s beendet,
      kein Video unter endgültigem Namen, keine Prozesse übrig); Anbieter `claudeCli` mit der echten CLI (84 s für
      beide Texte, sieben Abschnitte, Vorgaben wörtlich); Produktions-Build unter der CSP der App im Browser
      (Editor lädt Worker und Engine). Dabei gefunden und behoben: Angular schrieb ein Inline-Skript für
      „kritisches CSS“ in die Seite – abgeschaltet (`inlineCritical: false`), die Seite hat kein Inline-Skript mehr.
      **Nicht gesehen: das echte Fenster in Benutzung** (kein Zugriff auf die App, keine Bildschirmaufnahme).
- [x] Phase 5 Doku: `CLAUDE.md`, `README.md`, `TODO.md`, `docs/architecture.md`, `prompts/README.md`
- [x] Phase 6: unabhängiges Review eingearbeitet (Abschnitt „Externes Review“), `pnpm check` grün (59 Frontend-,
      133 Rust-, 9 Skript-Tests), Debug-`.app` gebaut. **Offen: Abnahme im echten Fenster durch Marc.**

## Stand der Akzeptanzkriterien

| # | Kriterium | Stand |
|---|---|---|
| 1 | `pnpm install && pnpm check` grün; `pnpm tauri dev` öffnet das Fenster | **geprüft**: `pnpm check` grün; Fenster mit Titel „Keyframe Notes“ offen (Dev-Lauf in Phase 1a, Debug-`.app` in Phase 4). Inhalt des echten Fensters nicht gesehen |
| 2 | Zwei URLs, zwei Targetnamen → zwei Ordner mit allen Artefakten; mit `off` die beiden `ai/*.request.md`, die Zeile zeigt es | **Tests**: Job mit zwei Videos und Fake-Programmen (`jobs::tests`), Zeilenstatus „fertig – KI-Anfragen liegen bereit“ (`videos-logic.spec`). **Echt**: ein Video mit `off` (`real_run`). Zwei echte URLs in einem Lauf: nicht gelaufen |
| 3 | Testvideo: Video spielbar, Slides ohne offensichtliche Dubletten und halbfertige Seiten, Sprechtext ohne doppelte Zeilen, Mitschrift zeigt Bild und Text | **geprüft am echten Lauf**: `video.webm` (VP9 + Opus, 1468 s laut ffprobe); zehn Slides in voller Größe angesehen – alle fertig aufgebaut, zwei davon Sprecherbilder; `transcript.md` ohne doppelte Zeile; `notes.md` mit 90 Bildern und Text. Bekannt: einzelne ähnliche Paare (Stände einer Seite mit anderem Inhalt) |
| 4 | Mit KI-Anbieter: `summary.md` und `remake-prompt.md`; sieben Abschnitte, berechnete Zahlen, Vorgaben wörtlich, kein Satz des Originals | **geprüft mit `claudeCli`** am Testvideo: vier bzw. sieben Abschnitte, Zahlen aus Rust, Vorgaben wörtlich, keine zehn Wörter des Sprechtexts am Stück (Prüfung in Rust). Abschnitt 5 „nicht analysiert“ (die CLI bekommt keine Bilder). `anthropic` nur gegen einen lokalen Testserver |
| 5 | Ungültige URL, leerer/doppelter Targetname, fremder Ordner vor dem Start an der Zeile; die übrigen laufen | **Tests** Rust (`target`, `jobs`) und Frontend (`videos.store.spec`, `videos-logic.spec`); im Browser gesehen |
| 6 | Abbrechen während Download und Slide-Erkennung beendet die Prozesse, keine halben Enddateien; neuer Start setzt fort | **Tests** mit Fake-Programmen für beide Stufen samt Fortsetzen; **echt** im Download (`real_cancel`). Echt in der Slide-Erkennung: nicht gelaufen |
| 7 | Fehlen yt-dlp oder ffmpeg: sagt, was fehlt und wo gesucht wurde, startet nichts | **Tests** (`tool-status.spec`, `videos.store.spec`, `pipeline::programs_from`) und im Browser gesehen |
| 8 | Tabellen sind GuiExpert Tables, mehrzeilige Texte `<editlicious-editor>`; per Tastatur bedienbar | **im Browser gesehen**: beide Tabellen, Editor in Ergebnis und Einstellungen; Tippen und Tab in der Liste. Reiter mit Pfeiltasten und die Dialoge per Tastatur: nur im Code, nicht durchgespielt |
| 9 | CSP strikt bis auf begründete Ausnahmen; kein `invoke()` außerhalb der Fassaden | **Test** `scripts/architecture.test.mjs`; CSP begründet in `docs/architecture.md`; Produktions-Build unter dieser CSP im Browser. Im echten WebView (`tauri://`, Schema `knslide`) nicht gesehen |

## Externes Review (01.12.2026) – Befunde und was daraus wurde

Ein Agent, der den Code nicht geschrieben hat, las die Rust-Seite gegen `CLAUDE.md` §4. Kein kritischer Befund;
Argument-Bau, Protokollzeilen, VTT-Parser, Geheimnisse und die Prüfung der Claude-CLI hielten. Jeder behobene
Punkt bekam zuerst einen roten Test (rot gesehen), dann den Fix.

| # | Befund | Entscheidung | Test |
|---|---|---|---|
| 1 | Das Fenster nennt Programmpfade: `tools.*Path` (und `target.dir`) kommen als Text über `save_settings` | **offen, Marcs Entscheidung.** So steht es im Auftrag („Einstellungen: Werkzeugpfade“) und so macht es Files and Folders; geprüft wird absolut/lokal/ausführbar. Strenger wäre ein Dateidialog in Rust je Pfad. Regel in `CLAUDE.md` präzisiert | – |
| 2 | Links im eigenen Ordner führen hinaus: `ai` als Link, vorhersagbarer Temp-Name `…tmp-<pid>`, Slides als Links | **behoben:** `write_atomic` mit Zufallsnamen und `create_new`; `ai/` muss ein echter Ordner sein; gelesen wird nur, was eine normale Datei ist (Manifest, Texte, Slides, Video); ein Link unter `video.*`/`subtitles.*` wird vor dem Download entfernt | `fs_atomic::a_planted_link_is_never_written_through`, `pipeline::links_inside_our_folder_are_not_followed`, `result::a_slide_that_became_a_link_is_not_served`, `manifest::a_manifest_that_is_no_plain_file_is_not_read` |
| 3 | Reine Playlist-/Kanal-URLs und Live-Streams: `--no-playlist` reicht nicht, Metadaten und Video können auseinanderfallen, ein Live-Stream läuft endlos | **behoben:** `--playlist-items=1` und `--match-filters=!is_live` in jedem Aufruf (mit echtem yt-dlp geprüft). **Nicht** eingeführt: eine Liste erlaubter Hosts (yt-dlp kann viele Seiten; eigener Prompt, falls gewünscht) | `ytdlp::the_probe` |
| 4 | „Ordner zeigen“ startet Programme: `open <Ordner>` öffnet ein `.app`-Bündel | **behoben:** nur der Zielordner oder ein Ordner mit unserem Manifest, und nur zeigen (`open -R`, `explorer /select,`); der Prozess wird abgewartet | `result::tokens_of_old_folders_are_forgotten_and_the_folder_to_show` |
| 5 | Ein fertiger KI-Text wird zu `needsAi`, wenn später ohne Anbieter gestartet wird | **behoben:** ein fertiger Text bleibt; mit Anbieter wird er behalten, wenn derselbe Anbieter und dasselbe Modell ihn schrieb. Offen: Änderungen an Sprache, Bildern oder Sprechtext lösen keine neue Anfrage aus | `pipeline::a_finished_ai_text_survives_a_run_without_a_provider` |
| 6 | Felder eines fremden Manifests ungeprüft (Sprache landet außerhalb des Markenblocks in der KI-Anfrage); Text vor dem ersten Abschnitt der KI-Antwort | **behoben:** Titel, Kanal, Sprache, Video-Id, Dateiname und Zahlen werden beim Laden wie Netzdaten behandelt; die Antwort zählt ab ihrem ersten Abschnitt. Offen: Markdown aus den Untertiteln (z. B. ein Bildverweis) steht unverändert in `notes.md` | `manifest::what_a_manifest_says_is_cleaned_on_load`, `ai::request::answers_are_checked` |
| 7 | Kopfband-Regel verschmilzt Seiten ohne Überschrift (leerer oberer Rand) | **behoben:** die Regel gilt nur, wenn das Kopfband etwas zeigt. Testvideo unverändert 90 Slides | `slides::pages_without_a_heading_are_not_merged_by_the_header_rule` |
| 8 | Prozesse: Warten auf stderr ohne Grenze; beim Beenden der App läuft ein Job weiter; `run_version` erbt die Umgebung | **behoben:** stderr höchstens 2 s nach Programmende; beim Beenden der App wird der Job abgebrochen (bis 4 s). **Offen:** `run_version` (nur `--version` lokaler Programme) | `proc::a_runaway_that_keeps_stderr_open_does_not_block_the_end` |
| 9 | Kleineres: Manifest beim Fortsetzen doppelt gelesen; späteres `init` der CLI mit Werkzeugen endete als „abgebrochen“; Spurname `all`; unbegrenzt viele Bild-Threads; Pipe statt Datei blockiert das Lesen; `is_dir` auf der Laufzeit | **behoben** (URL wird nach dem zweiten Lesen erneut verglichen; einmal unsicher = unsicher; `all` ist kein Spurname; höchstens acht Bilder gleichzeitig; nur normale Dateien werden geöffnet). **Bewusst so:** Marken und Tokens aus `RandomState` (pro Prozess zufällig verschlüsselt, wie in Files and Folders) statt eines eigenen Zufallsgenerators | `ai::claude_cli::a_cli_with_tools_is_ended_at_once`, `transcript::track::the_list_of_yt_dlp_is_read_defensively` |
