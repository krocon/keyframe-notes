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
             -ac 1 -ar 16000 -c:a pcm_s16le -f wav .tmp/audio.wav
whisper-cli  --model <abs Modell> --file .tmp/audio.wav --language <xx|auto>
             --output-json --output-file .tmp/whisper --max-len 1 --split-on-word --no-prints
whisper-cli  --version                                    (Werkzeugstatus)
```

Arbeitsordner = Ordner des Videos, Umgebung wie bei den anderen Programmen. Kein Zeitlimit (Abbruch jederzeit).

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
- Grenzen: JSON höchstens 64 MiB, 400 000 Wörter, 200 Zeichen je Wort.
- Mitschrift: Hat ein Segment Wörter, zählt für die Zuordnung zum Slide der Beginn **jedes Worts**.

### Zustände

| Lage | Stufe `transcript` |
|---|---|
| YouTube liefert | `done`, wie bisher – Whisper wird nicht gestartet |
| YouTube hat nichts, Whisper nicht eingerichtet | `missing`, Grund `no_subtitles` (Text nennt jetzt Whisper) |
| YouTube hat nichts, Whisper fertig | `done`, Quelle `whisper` |
| Whisper hört keine Sprache | `missing`, Grund `no_speech` |
| Whisper scheitert (kein JSON, Exit ≠ 0, Modell fehlt) | `failed`, Code **`transcribe_failed`** (neu) |
| YouTube-Untertitel scheitern, Whisper nicht eingerichtet | `failed`, `subtitles_failed` wie bisher |

`missing` wird bei jedem Start neu versucht (das war schon so) – wer Whisper später einrichtet, startet einfach neu.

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
      Stufe `transcript` mit Rückfall, Fehlercode `transcribe_failed`. 151 Rust-Tests grün, davon 6 neue mit
      nachgestelltem `whisper-cli` (alle Artefakte, Untertitel gewinnen, Fehlerbilder, Sprache, Abbruch und Nachholen).
- [x] Phase 3 Frontend: Werkzeugstatus (Whisper nur in der Zeile, wenn gefunden), Einstellungen „Spracherkennung“
      (Programmpfad, Modell wählen/entfernen), Texte en/de. 70 Frontend-Tests grün.
- [x] Phasen 4–6: Doku, unabhängiges Review (Abschnitt unten), `pnpm check` grün.
      **Nicht gelaufen: ein echtes `whisper-cli`** – auf Marcs Mac ist keines installiert, und die App installiert
      nichts. Was das für die Akzeptanzkriterien heißt: 1, 3 und 5 sind geprüft (Tests), 2 und 4 nur mit dem
      nachgestellten Programm.
