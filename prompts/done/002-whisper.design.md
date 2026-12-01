# Design 002: Sprechtext lokal mit Whisper

> **Status:** freigegeben durch Marcs Auftrag vom 01.12.2026 („selbständig fertig machen“) · **Auftrag:**
> [002-whisper.md](002-whisper.md) · **Branch:** `feat/whisper`
> Alle Aussagen über `whisper-cli` stammen aus dem Quelltext von whisper.cpp **1.9.6** (`examples/cli/cli.cpp`,
> `examples/common-whisper.cpp`, gelesen am 01.12.2026) und aus der Homebrew-Formel `whisper.cpp` 1.9.6.
> **Auf Marcs Mac ist kein `whisper-cli` installiert – kein echter Lauf.**

## Entscheidungen

| | Frage | Entscheidung |
|---|---|---|
| E1 | Programme | Nur **`whisper-cli`** (whisper.cpp). `whisper` (OpenAI, Python) lädt fehlende Modelle selbst aus dem Netz, `mlx_whisper` ebenso – beides verstößt gegen „Netz nur auf Zutun“. whisper.cpp hat keinen Netzcode; Modelle kommen aus getrennten Skripten |
| E2 | Wortzeiten | **`--max-len 1 --split-on-word`**: jedes „Segment“ der JSON-Datei ist dann ein Wort mit `offsets.from/to` in ms. Die Tokens aus `--output-json-full` wären Wortteile, die wir selbst zusammensetzen müssten, und ihr Format unterscheidet sich zwischen 1.9.6 und `master` |
| E3 | Sprache | Die Sprache des Videos (erster Teil, `de` aus `de-DE`), wenn sie zwei oder drei Kleinbuchstaben hat; sonst `auto`. Entsteht mit vorgegebener Sprache keine Ausgabe (1.9.6 endet bei unbekannter Sprache mit Exit 0), ein zweiter Lauf mit `auto`. Die erkannte Sprache (`result.language`) steht im Manifest und füllt `video.language`, wenn sie fehlte |
| E4 | Fortschritt | Aus **stdout**: `whisper-cli` schreibt je Wort `[00:00:01.000 --> 00:00:01.400]  Text`. Gelesen wird nur die Endzeit; Fortschritt = Endzeit / Dauer. `--print-progress` schriebe nach stderr (das `proc::run` nicht stückweise weitergibt) |
| E5 | Wann | Nur als **Rückfall**: YouTube hat keine Spur, die Spur ist leer, oder das Laden scheitert. Kein „immer“ |
| E6 | Modellpfad | Nur über **`pick_whisper_model`** (Dateidialog in Rust, speichert selbst). `save_settings` übernimmt `whisper.modelPath` **nicht** aus dem Fenster, sondern behält den gespeicherten Wert; `clear_whisper_model` leert ihn. Damit gilt für den neuen Pfad die strengere Regel aus dem Review 001 #1 |
| E7 | Phasen | 2 (Rust) und 3 (Frontend) getrennt, 4–6 zusammen |

## Fakten zur CLI (1.9.6)

- Kein `--opt=wert`, kein `--`: Wert ist immer ein eigenes Argument. Jedes Argument ohne führendes `-` ist eine
  Eingabedatei; ein einzelnes Argument mit `@` am Anfang ist eine Antwortdatei → unsere Pfade sind absolut oder
  beginnen mit `.tmp/`.
- Ein unbekanntes Argument: Meldung nach stderr und **`exit(0)`**. Modell fehlt oder ist kaputt: Exit 3. Eingabe
  unlesbar: Exit 11.
- `--version` → stdout `whisper.cpp version: 1.9.6`, Exit 0. Ältere Builds ohne die Option: leeres stdout, Exit 0 →
  bei uns „antwortet nicht“ (Zustand `failed`), wird nicht benutzt.
- `--output-json --output-file X` schreibt `X.json` (nicht atomar): `result.language`, `transcription[]` mit
  `offsets.from`/`offsets.to` (ms) und `text`. Escaped werden nur `"` und `\` – Steuerzeichen können roh in der
  Datei stehen.
- `--no-prints` schaltet die Protokolle ab; Wörter auf stdout und Fehler auf stderr bleiben.
- Eingabe: miniaudio liest wav/flac/mp3/ogg und rechnet selbst um; die Homebrew-Formel ist ohne ffmpeg gebaut →
  wir geben immer 16 kHz, Mono, 16 Bit WAV.

## Verträge

### Aufrufe

```
ffmpeg       -hide_banner -loglevel error -nostdin -y -i video.<ext> -vn -sn -dn -map 0:a:0
             -ac 1 -ar 16000 -c:a pcm_s16le -f wav <W>/audio.wav
whisper-cli  --model <abs Modell> --file <W>/audio.wav --language <xx|auto>
             --output-json --output-file <W>/whisper --max-len 1 --split-on-word --no-prints
whisper-cli  --version                                    (Werkzeugstatus)
```

Arbeitsordner = Ordner des Videos, Umgebung wie bei den anderen Programmen. Kein Zeitlimit (Abbruch jederzeit).
`<W>` = `.tmp/w-<Zufallsmarke>`: ein Ordner, der unmittelbar vorher mit `create_dir` entsteht und nach der Stufe
wieder verschwindet (Review #1) – beide Programme schreiben mit „öffnen und kürzen“, also durch jeden Link.

### Einstellungen (Schema bleibt v1; neue Felder haben Defaults)

| Schlüssel | Typ, Default | |
|---|---|---|
| `tools.whisperPath` | Text, leer = suchen (`whisper-cli`) | absolut, lokal, ausführbar – wie die anderen |
| `whisper.modelPath` | Text, leer | nur über `pick_whisper_model` / `clear_whisper_model` |

### Commands

| Command | Parameter → Rückgabe |
|---|---|
| `pick_whisper_model` | – → `string \| null` (nativer Dateidialog, Filter `*.bin`; speichert `whisper.modelPath`) |
| `clear_whisper_model` | – → – |
| `tool_status` | `ToolsReport` bekommt `whisper: ToolStatus` |
| `save_settings` | behält `whisper.modelPath` aus der Datei |

### Manifest und Dateien

- `tools.whisper`: Version. `stages.transcript`: `source: "whisper"`, `track` = erkannte Sprache, `model` =
  Dateiname des Modells (kein Pfad), `segments`, `words`.
- `transcript.json`: `source: "whisper"`; Segmente dürfen `words: [{ start, end, text }]` tragen (fehlt bei YouTube).
- Segmente aus Wörtern: neues Segment nach einer Pause ab 800 ms, nach einem Satzende (ab drei Wörtern) oder
  spätestens nach 40 Wörtern. Hinweise in Klammern (`[Musik]`, `(lacht)`, `*…*`) fallen weg, auch über mehrere
  Wörter.
- Grenzen: JSON höchstens 64 MiB, 200 000 Wörter (beim Lesen gezählt, nicht danach), 200 Zeichen je Wort, 8 MiB
  Text insgesamt – damit bleibt `transcript.json` unter den 64 MiB, die wieder gelesen werden.
- Mitschrift: Hat ein Segment Wörter, zählt für die Zuordnung zum Slide der Beginn **jedes Worts**.

### Zustände

| Lage | Stufe `transcript` |
|---|---|
| YouTube liefert | `done`, wie bisher – Whisper wird nicht gestartet |
| YouTube hat nichts, Whisper nicht eingerichtet | `missing`, Grund `no_subtitles` (Text nennt jetzt Whisper) |
| YouTube hat nichts, Whisper fertig | `done`, Quelle `whisper` |
| Whisper hört keine Sprache | `missing`, Grund `no_speech` – mit Modell und Version; bei gleichem Modell wird nicht noch einmal zugehört |
| Das Video hat keine Tonspur | `missing`, Grund `no_audio` (ffmpeg: „matches no streams“) |
| YouTube-Untertitel scheitern **und** Whisper hat nichts | `failed`, `subtitles_failed` – der Fehler geht nicht verloren |
| Whisper scheitert (kein JSON, Exit ≠ 0, Modell fehlt) | `failed`, Code **`transcribe_failed`** (neu) |
| YouTube-Untertitel scheitern, Whisper nicht eingerichtet | `failed`, `subtitles_failed` wie bisher |

`missing` mit `no_subtitles` wird bei jedem Start neu versucht (das war schon so) – wer Whisper später einrichtet,
startet einfach neu.

### Oberfläche

- Werkzeugstatus: Whisper ist optional. Alles da → eine Zeile wie bisher, mit Whisper dahinter, wenn gefunden.
  Fehlt nur Whisper, bleibt es bei der einen Zeile.
- Einstellungen, Abschnitt „Spracherkennung (Whisper)“: Programmpfad (Text, wie die anderen), Modell (Pfad nur
  lesbar) mit „Wählen…“ und „Entfernen“, darunter ein Satz: Die App lädt nichts; `whisper-cli` und ein Modell
  installiert der Nutzer selbst.

## Tests

Wie im Auftrag. Die Fake-`whisper-cli` ist ein Shell-Skript wie die anderen: schreibt ihre Aufrufe mit, gibt Wörter
auf stdout aus, kopiert eine vorbereitete JSON-Datei nach `<-of>.json` und kennt Flags für „hängt“, „kein JSON“,
„Exit 3“.

## Fortschritt

- [x] Phase 2 Rust (`b677935`): `transcript/whisper.rs` (Argumente, JSON feindlich lesen, Wörter → Segmente,
      Fortschritt aus stdout), `Segment.words`, Mitschrift am Wort, `whisper-cli` in der Werkzeugsuche (zählt nur
      mit `whisper.cpp version:`), `tools.whisperPath`, `whisper.modelPath` (nur über `pick_whisper_model`),
      Stufe `transcript` mit Rückfall, Fehlercode `transcribe_failed`. Nach dem Review 155 Rust-Tests grün, davon 9 mit
      nachgestelltem `whisper-cli` (alle Artefakte, Untertitel gewinnen, Fehlerbilder, Sprache, Abbruch und Nachholen).
- [x] Phase 3 Frontend: Werkzeugstatus (Whisper nur in der Zeile, wenn gefunden), Einstellungen „Spracherkennung“
      (Programmpfad, Modell wählen/entfernen), Texte en/de. 70 Frontend-Tests grün.
- [x] Phasen 4–6: Doku, unabhängiges Review (Abschnitt unten), `pnpm check` grün.
      **Nicht gelaufen: ein echtes `whisper-cli`** – auf Marcs Mac ist keines installiert, und die App installiert
      nichts. Was das für die Akzeptanzkriterien heißt: 1, 3 und 5 sind geprüft (Tests), 2 und 4 nur mit dem
      nachgestellten Programm.

## Externes Review (01.12.2026) – Befunde und was daraus wurde

Ein Agent, der den Code nicht geschrieben hat, las die Änderung gegen `CLAUDE.md` §4. Kein kritischer Befund;
Argument-Bau, die Regel für den Modellpfad, Abbruch und die DTOs hielten. Jeder behobene Punkt bekam zuerst einen
roten Test.

| # | Befund | Entscheidung | Test |
|---|---|---|---|
| 1 | Ein Link unter `.tmp/audio.wav` (gelegt, während das Video lädt) wird von ffmpeg `-y` überschrieben – mit dem echten ffmpeg bestätigt | **behoben:** frischer Ordner `.tmp/w-<Zufall>` je Erkennung, mit `create_dir` | `pipeline::links_planted_in_the_work_area_of_the_recogniser_are_never_written_through` |
| 2 | Ein Video ohne Sprache wird bei jedem Start neu erkannt; ein Video ohne Tonspur scheitert jedes Mal | **behoben:** `no_speech`/`no_audio` merken Modell und Version und werden damit behalten | `pipeline::a_video_without_speech_is_not_listened_to_again` |
| 3 | Größen erst nach dem Aufbau geprüft: Millionen leerer Einträge; `transcript.json` kann größer werden als die Lesegrenze | **behoben:** Einträge werden beim Lesen gezählt, 8 MiB Text insgesamt, Prüfung vor dem Schreiben | `whisper::hostile_files_are_bounded_and_cleaned` |
| 4 | Scheitern die YouTube-Untertitel und Whisper hat nichts, geht der Fehler als `missing` verloren | **behoben** | `pipeline::the_error_of_youtube_is_not_lost_when_the_recogniser_has_nothing` |
| 5 | Zweiter Lauf mit `auto` auch nach einem Absturz; als Fehlertext die letzte Zeile der Hilfe | **behoben:** zweiter Lauf nur nach Exit 0 ohne Datei; die Zeile `error: …` zählt | `pipeline::a_recogniser_that_fails_is_reported_and_the_rest_runs` |
| 6 | `pick_whisper_model` speichert still einen anderen Pfad (gekürzt oder leer) | **behoben:** ein Pfad, der sich nicht unverändert speichern lässt, wird abgelehnt | `settings::the_window_cannot_name_the_model_file` |
| 7 | Sprachen ohne Leerzeichen (Chinesisch, Japanisch, Thai): ein „Wort“ ist ein ganzes Segment | **offen** – nur mit dem echten Programm zu klären (`TODO.md`) | – |
| 8 | Die Tonspur bleibt bis zum Ende des Laufs liegen | **behoben** mit #1 | – |
| – | `tools.whisperPath` ist weiter Text aus dem Fenster | wie die anderen Programmpfade – Marcs offene Entscheidung aus Review 001 #1 | – |
