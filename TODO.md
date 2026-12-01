# TODO

Offene Punkte für die nächste Sitzung. Erledigtes wird gestrichen, nicht gesammelt.

## 1. Wartet auf Marc

- Nichts. Das Design 001 ist seit dem 01.12.2026 freigegeben (MIT bestätigt; `feat/durchstich` wird nach jeder
  grünen Phase gepusht, `main` erst nach der Abnahme).

## 2. Prompt 001, noch offen

- Phase 2 (Rust), 3 (Frontend), 4 (Ende-zu-Ende mit dem Testvideo), 5 (Doku), 6 (Abschlussprüfung).
- Einstellungen `tools.*Path` an `commands::tool_status` anschließen (heute `ToolSettings::default()`).

## 3. Später

- **App-Icon:** `src-tauri/icons/source/app-icon.png` ist ein Platzhalter (mit ffmpeg gezeichnet). Echtes Icon,
  Pakete je OS, Signierung, `THIRD-PARTY-NOTICES.txt` → Prompt 006.
- **`docs/themes.md`** stammt aus Files and Folders und beschreibt dessen Farbschemata. Hier gibt es bisher nur
  hell/dunkel nach dem System (`src/styles.css`). Entscheiden: Schemata übernehmen (eigener Prompt) oder die Datei
  entfernen.
- **pnpm:** Der Prompt nennt 10.28.0; über `/opt/homebrew/bin` läuft 10.20.0, das sich wegen `packageManager` selbst
  auf 10.28.0 umstellt. Kein Handlungsbedarf, nur zur Einordnung.
- Windows und Linux: Code hinter `cfg`, aber nie gebaut oder gestartet.
