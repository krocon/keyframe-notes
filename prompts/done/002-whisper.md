# Prompt 002: Sprechtext lokal mit Whisper

> **Slug:** `whisper` · **Branch:** `feat/whisper` · **Braucht:** 001 · **Umfang:** M
> Zuerst `prompts/000-arbeitsweise.md` und `CLAUDE.md` lesen. Auftrag von Marc (01.12.2026): „mache die prompts
> selbständig fertig bis einschliesslich prompt 006, merge immer alles in den main“ – der Haltepunkt nach Phase 1
> entfällt, das Design-Dokument wird trotzdem geschrieben.

---

## Auftrag

Hat ein Video bei YouTube **keine Untertitel in seiner eigenen Sprache**, bleibt die Stufe `transcript` heute bei
`missing` stehen – und mit ihr Mitschrift-Text, Zusammenfassung und Nachbau-Prompt. Künftig erkennt ein **lokales
Programm des Nutzers** den Sprechtext aus der Tonspur: **whisper.cpp** (`whisper-cli`) mit einem **Modell, das der
Nutzer selbst geladen hat**. Nichts davon geht ins Netz.

## Ausgangslage (geprüft am 01.12.2026)

- Auf Marcs Mac ist **kein** `whisper-cli` installiert und kein ggml-Modell vorhanden (nur `openai-whisper` als
  Python-Paket ohne Skript im `PATH`). Die echten Läufe dieses Prompts können hier also nicht stattfinden.
- Die Stufe `transcript` in `src-tauri/src/pipeline.rs` fragt nur YouTube; `transcript/mod.rs` kennt schon
  `SourceKind` und die Idee mehrerer Quellen.
- Fakten zur CLI stammen aus dem Quelltext von whisper.cpp 1.9.6 (`examples/cli/cli.cpp`), nicht aus dem
  Gedächtnis – sie stehen im Design-Dokument.

## Ziel

1. **Werkzeug:** `whisper-cli` wird wie yt-dlp und ffmpeg **gefunden, nie geladen oder installiert**
   (`tools.whisperPath` oder die Suche). Es ist **optional**: Fehlt es, läuft alles wie bisher.
2. **Modell:** eine Datei des Nutzers (`ggml-*.bin`). Sie wird über einen **Dateidialog in Rust** gewählt; das
   Fenster kann den Pfad nur ansehen und löschen, nicht setzen.
3. **Stufe `transcript`:** erst YouTube (wie bisher), dann Whisper – wenn YouTube nichts hat oder das Laden der
   Untertitel scheitert. ffmpeg zieht die Tonspur als 16-kHz-Mono-WAV nach `.tmp/`, `whisper-cli` schreibt JSON
   nach `.tmp/`, Rust liest es feindlich und schreibt `transcript.json`/`transcript.md` wie bisher.
4. **Wortzeitstempel:** Whisper liefert die Zeit jedes Worts. Sie stehen in `transcript.json`, und die Mitschrift
   teilt den Text damit **am Wort** auf die Slides auf statt am Segment.
5. **Oberfläche:** Der Werkzeugstatus nennt Whisper als optionales Programm; die Einstellungen haben einen
   Abschnitt „Spracherkennung“ (Programmpfad, Modell wählen/entfernen); die Ergebnisansicht sagt bei fehlenden
   Untertiteln, dass Whisper helfen würde.

## Regeln

- Argumente baut nur Rust; `whisper-cli` kennt **kein** `--opt=wert` und **kein** `--` – jeder Wert ist ein eigenes
  Element, die Eingabe steht hinter `--file`, Pfade sind absolut oder beginnen mit `.tmp/`.
- Exit-Code 0 beweist nichts (ein unbekanntes Argument endet mit 0): Erfolg ist die lesbare JSON-Datei.
- Die Ausgabe ist feindlich: Größe begrenzen, Text bereinigen, nichts loggen.
- Kein Netz: Die App lädt weder Programm noch Modell. Die Einstellungen sagen, was der Nutzer selbst tun muss.

## Entscheidungsfragen (im Design beantworten)

1. Welche Programme zählen (`whisper-cli` allein, auch `whisper` von OpenAI, `mlx_whisper`)?
2. Wortzeiten über `--max-len 1 --split-on-word` oder über die Tokens aus `--output-json-full`?
3. Sprache: die des Videos vorgeben oder erkennen lassen?
4. Fortschritt: woher?
5. Whisper nur als Rückfall oder wählbar „immer“?

## Tests

- Rust rein: Argument-Array, JSON-Parser (kaputt, zu groß, Steuerzeichen, Klammer-Hinweise, leere Wörter),
  Wörter → Segmente, Mitschrift am Wort, Modellpfad-Prüfung, Werkzeugsuche und Version.
- Rust mit Fake-Programmen: kein Untertitel + Whisper → alle Artefakte; Untertitel vorhanden → Whisper wird nicht
  gestartet; Whisper scheitert (kein JSON trotz Exit 0) → `transcribe_failed`, die übrigen Stufen laufen; Abbruch
  während Whisper → keine halben Dateien; zweiter Start nach `missing` mit jetzt vorhandenem Whisper holt nach.
- Rust ignoriert: `real_whisper` mit `KN_WHISPER_MODEL=<Datei>` (läuft nur, wo `whisper-cli` installiert ist).
- Angular: Werkzeugstatus mit/ohne Whisper, Einstellungen (Modell wählen/entfernen), Texte, Kataloge.

## Akzeptanzkriterien

1. Ohne `whisper-cli` verhält sich die App wie vor diesem Prompt; der Werkzeugstatus bleibt eine Zeile.
2. Mit `whisper-cli` und Modell bekommt ein Video ohne Untertitel Sprechtext, Mitschrift mit Text und die
   KI-Stufen; das Manifest nennt Quelle `whisper`, Sprache, Modellname und Version.
3. Das Fenster kann den Modellpfad nicht setzen – nur der Dialog in Rust.
4. Abbrechen während der Erkennung beendet `whisper-cli` und hinterlässt keine halben Enddateien.
5. `pnpm check` grün.

## Nicht in diesem Prompt

- Modelle laden oder verwalten, VAD, Sprecher trennen, Übersetzen.
- Whisper statt vorhandener YouTube-Untertitel („immer“) – erst, wenn es jemand braucht.
