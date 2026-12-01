# TODO

Offene Punkte für die nächste Sitzung. Erledigtes wird gestrichen, nicht gesammelt.

## 1. Wartet auf Marc

- **Abnahme im echten Fenster** (Prompt 001, Phase 4): `pnpm tauri dev`, zwei URLs mit zwei Targetnamen, Start,
  Abbrechen während Download und Slides, neuer Start, Ergebnis ansehen, Einstellungen, „Wählen…“ (nativer
  Ordnerdialog), „Ordner zeigen“. Claude konnte das Fenster nicht bedienen (kein Zugriff, keine Bildschirmaufnahme);
  geprüft sind die Oberfläche im Browser mit nachgestelltem Backend und die Pipeline mit den echten Programmen –
  Stand je Kriterium: Design 001, „Stand der Akzeptanzkriterien“.
- **Anbieter `anthropic`** mit einem echten API-Schlüssel einmal laufen lassen (Bilder, Fallbacks). Getestet ist er
  gegen einen lokalen Testserver.
- **Ein zweites Video mit klassischen, stehenden Folien** für die Slide-Schwellen (Design 001 §9).
- **Whisper echt ausprobieren** (Prompt 002): `brew install whisper-cpp`, ein Modell laden (z. B.
  `ggml-large-v3-turbo.bin`), in den Einstellungen wählen, ein Video ohne Untertitel starten. Bisher lief die
  Erkennung nur gegen ein nachgestelltes `whisper-cli`; die Aufrufe stammen aus dem Quelltext von whisper.cpp 1.9.6.
  Danach: `KN_E2E_TARGET=<Ordner> KN_WHISPER_MODEL=<Datei> cargo test real_run -- --ignored --nocapture`.
  Dabei auch ansehen: Sprachen ohne Leerzeichen (mit `--split-on-word` ist dort ein „Wort“ ein ganzes Segment).

## 2. Prompt 001, Reste

- **Aus dem Review (Design 001, „Externes Review“), Marcs Entscheidung:** Programmpfade und Zielordner nur noch
  über Dateidialoge in Rust setzen statt als Text aus dem Fenster (#1)? Eine Liste erlaubter Hosts für URLs (#3)?
- Aus dem Review, klein: `run_version` mit sauberer Umgebung (#8); KI-Stufe neu anfragen, wenn sich Sprache,
  Bilder oder Sprechtext geändert haben (#5); Markdown aus Untertiteln in `notes.md` entschärfen (#6).

- Nach der Abnahme: Prompt und Design nach `prompts/done/` verschieben (`git mv`), Index anpassen.
- Review 001 #5 (halb erledigt): Zusammenfassung und Bildsprache werden nicht neu angefragt, wenn sich Sprache
  oder Sprechtext ändern oder die Slides neu erkannt werden. Seit 005 merken sich Bildsprache und Nachbau-Prompt
  nur, welche Slides aussortiert waren.

## 3. Später

- **App-Icon:** `src-tauri/icons/source/app-icon.png` ist ein Platzhalter. Echtes Icon, Pakete je OS, Signierung,
  `THIRD-PARTY-NOTICES.txt` (Font Awesome, editlicious, GuiExpert, Crates) → Prompt 006.
- **`docs/themes.md`** stammt aus Files and Folders und beschreibt dessen Farbschemata. Hier gibt es bisher nur
  hell/dunkel nach dem System (`src/styles.css`). Entscheiden: Schemata übernehmen (eigener Prompt) oder die Datei
  entfernen.
- **GuiExpert Table baut bei jedem Scroll-Schritt alle sichtbaren Zellen neu** – Bilder flackerten. Hier umgangen:
  `SlidePictures` hängt das alte `<img>` wieder ein (`// TODO(guiexpert)` in `slide-table.ts`). Im Mono-Repo
  vorgeschlagen: `prompts/029-zellen-beim-scrollen-behalten.md`. Wenn das veröffentlicht ist: Cache entfernen, und
  prüfen, ob die Videoliste Fokus und Cursor noch von Hand wiederherstellen muss.
- Videoliste: Pfeiltasten zwischen den Zeilen und `Entf` für „Zeile entfernen“ (heute: Tab und der Knopf je Zeile).
- Die Liste der Zeilen überlebt keinen Neustart der App (nur der Zielordner wird gemerkt).
- Windows und Linux: Code hinter `cfg`, aber nie gebaut oder gestartet.
