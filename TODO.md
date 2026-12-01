# TODO

Offene Punkte für die nächste Sitzung. Erledigtes wird gestrichen, nicht gesammelt.

## 1. Wartet auf Marc

- **Freigabe des Design-Dokuments** `prompts/001-projekt-und-durchstich.design.md` (Branch `feat/durchstich`) –
  vorher beginnt Phase 2 nicht. Die Entscheidungen E1–E8 stehen dort mit Empfehlung.
- **Lizenz MIT bestätigen** (im Prompt „in Phase 1 bestätigen lassen“). `LICENSE`, `package.json`, `Cargo.toml`
  und `tauri.conf.json` sind bereits auf MIT gesetzt.
- **Push:** Nach dem ersten Commit vom 01.12.2026 wird nur noch lokal committet, bis Marc es sagt (E1).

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
