# Design 004: Slides durchsehen und Texte bearbeiten

> **Status:** freigegeben durch Marcs Auftrag vom 01.12.2026 („selbständig fertig machen“) · **Auftrag:**
> [004-slides-durchsehen.md](004-slides-durchsehen.md) · **Branch:** `feat/slides-durchsehen`
> API-Aussagen zur GuiExpert Table stammen aus dem Mono-Repo (Stand 1.1.120, `llms.txt`,
> `packages/angular-table/instructions.md`, `cover-grid-factory.ts`) und sind gegen die installierte 1.1.119 geprüft
> (`node_modules/@guiexpert/table/lib/…/*.d.ts`).

## Entscheidungen

| | Frage | Entscheidung |
|---|---|---|
| E1 | Wo steht „aussortiert“ | In **`slides/slides.json`** als `excluded: true` am Slide (fehlt = nicht aussortiert). Dort steht schon alles über einen Slide; alte Dateien bleiben lesbar. Das Manifest merkt nur die Zahl (`stages.slides.excluded`) |
| E2 | Mitschrift | **Sofort**: `set_slides_excluded` schreibt `slides.json` und – wenn die Mitschrift nicht von Hand bearbeitet ist – `notes.md` neu. Ist sie bearbeitet, bleibt sie, und das Fenster bietet „Mitschrift neu schreiben“ mit Rückfrage an |
| E3 | Neu erkennen | Andere Parameter → neue Slides → die Markierungen sind weg (es sind andere Bilder). Steht so im Hinweis der Einstellungen. Gleiche Parameter: Die Stufe wird übersprungen, die Markierungen bleiben |
| E4 | Vorschaubilder | **480 px** breit, JPEG `-q:v 4`, als `slides/thumbs/<derselbe Name>` – in der Stufe `slides`, im selben Temp-Ordner, mit einem Umbenennen fertig. Für Ordner ohne `thumbs/` holt die (sonst übersprungene) Stufe sie nach. Das Fenster bekommt `thumbUrl` (Vorschau, sonst das volle Bild) |
| E5 | Bearbeitbar | `notes`, `summary`, `remakePrompt`. Speichern setzt an der Stufe `edited: true` (und bei den KI-Stufen den Zustand `done`, Anbieter `manual`). **Regel fürs Überspringen:** `edited` schlägt alles – die Stufe wird behalten, solange die Datei da ist |
| E6 | Flackern im Raster | Das Raster nutzt denselben Element-Cache `SlidePictures` wie die Tabelle, bis 1.1.120 auf npm liegt (`// TODO(guiexpert)` bleibt). Mit Vorschaubildern von ~25 kB ist auch der erste Aufbau billig |
| E7 | Auswahl im Raster | Das Cover Grid hat kein Auswahlmodell: Der Slide mit dem **Fokus** ist der, auf den Knopf und Tasten wirken (`focusChanged` → Signal). „Aussortiert“ zeichnet der Renderer (blass, durchgestrichen) – nach jeder Änderung `repaint` über neue Daten |
| E8 | Während eines Jobs | Alle schreibenden Commands antworten `job_busy`, solange irgendein Job läuft – der Job hält sein Manifest im Speicher und würde die Markierung überschreiben |
| E9 | Phasen | 2 (Rust), 3 (Frontend), 4 (Browser mit nachgestelltem Backend), 5–6 |

## Verträge

### Dateien

```
slides/slides.json          je Slide zusätzlich  "excluded": true   (nur wenn aussortiert)
slides/thumbs/NNNN_hh-mm-ss.jpg                  480 px breit
keyframe-notes.json         stages.slides.excluded: <Zahl>, stages.slides.thumbs: true
                            stages.notes.edited / stages.summary.edited / stages.remakePrompt.edited: true
                            stages.summary.provider: "manual"   (von Hand gespeichert)
```

### Commands (alle `async`, alle nur in einem Ordner mit unserem Manifest, alle `job_busy` während eines Jobs)

| Command | Parameter → Rückgabe |
|---|---|
| `set_slides_excluded` | `targetDir, targetName, numbers: number[], excluded: boolean` → `VideoResult` (neu gelesen). Unbekannte Nummern: `not_found`. Schreibt `slides.json`, die Zahl im Manifest und – wenn nicht bearbeitet – `notes.md` |
| `rewrite_notes` | `targetDir, targetName` → `VideoResult`. Schreibt `notes.md` aus Slides und Sprechtext, löscht `edited` |
| `save_artefact` | `targetDir, targetName, kind, text` → `VideoResult`. `kind` ∈ `notes` · `summary` · `remakePrompt`; Text höchstens 4 MiB, bereinigt (`clean_block`), nicht leer |

`VideoResult.slides[]` bekommt `excluded: boolean` und `thumbUrl: string`; `VideoResult.edited: ArtefactKind[]`.
`load_result` liefert **alle** Slides (das Raster zeigt auch die aussortierten); `text` ist bei einem aussortierten
Slide leer, sein Text steht beim Slide davor. `numbers` zählt nur die Slides, die bleiben.

### Pipeline

| Stufe | Neu |
|---|---|
| `slides` | schreibt `thumbs/`; übersprungen wie bisher, holt aber fehlende `thumbs/` nach (ohne Analyse) |
| `notes` | nur Slides ohne `excluded`; **behalten**, wenn `edited` und die Datei da ist |
| `summary`, `remakePrompt` | **behalten**, wenn `edited` und die Datei da ist – gleich welcher Anbieter; Bilder nur aus Slides ohne `excluded` |

### Oberfläche

```
Ergebnis: name   90 Slides · …            [Slides|Mitschrift|Sprechtext|Zusammenfassung|Nachbau-Prompt]
┌ Slides ─────────────────────────────────────────────────────────────────────────────────────────┐
│ (Tabelle | Raster)   84 von 90 · 6 aussortiert     [Aussortieren ⌫] [Mitschrift neu schreiben]   │
│ ┌────┐ ┌────┐ ┌────┐ ┌────┐ ┌────┐ ┌────┐                                                       │
│ │ 1  │ │ 2  │ │ 3 ̶ │ │ 4  │ │ 5  │ │ 6  │    Kachel: Bild, darunter „3 · 00:14“                  │
│ └────┘ └────┘ └────┘ └────┘ └────┘ └────┘                                                       │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Zusammenfassung ────────────────────────────────────────────────────────────────────────────────┐
│ [Bearbeiten]            bzw.  [Speichern] [Verwerfen]        „von Hand bearbeitet“               │
│ <editlicious-editor>                                                                             │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- Umschalter: zwei Knöpfe als `role="radiogroup"`. Der Knopf „Aussortieren“ heißt „Wieder aufnehmen“, wenn der
  Slide mit dem Fokus aussortiert ist; ohne Fokus ist er aus. Statuszeile `role="status"`.
- Raster: `CoverGridFactory.createCoverGridModel(items, renderer)`, Optionen aus
  `createCoverGridDefaultOptions(…)` + `coverGridFill: { tileWidth: 208, aspectRatio: 9/16, extraHeight: 26 }`.
  Daten tauschen: `bodyModel.items = list; bodyModel.filteredItems = list; api.repaintHard()` (`setRows` gilt nur
  für `AreaModelObjectArray`). `cellActivated` (Enter und Doppelklick) schaltet um; `Entf`/`Rücktaste` über einen
  eigenen `keydown`-Listener am Host mit `api.getActiveCell()`.
- Bearbeiten: `app-text-view` mit `[readonly]="false"`; der Entwurf lebt im `ResultStore` und verfällt, wenn eine
  andere Zeile oder ein anderer Reiter gewählt wird (nach Rückfrage? – nein: „Verwerfen“ ist ausdrücklich, ein
  Wechsel behält den Entwurf je Reiter, bis die Zeile wechselt).

## Tests

Wie im Auftrag. Das Raster rendert in jsdom kaum – geprüft werden die Daten, die es bekommt, und die Ereignisse,
die es weitergibt; das Zeichnen im Browser mit nachgestelltem Backend.

## Fortschritt

- [x] Phase 2 Rust (`f32d099`): `edit.rs` (`set_slides_excluded`, `rewrite_notes`, `save_artefact`),
      `SlideInfo.excluded`, Vorschaubilder in der Stufe `slides` und nachgeholt für alte Ordner, Überspringen
      bearbeiteter Texte, `JobManager::when_idle`, `VideoResult` mit `thumbUrl`/`excluded`/`edited`. 181 Rust-Tests.
      Abweichungen vom Entwurf: Die Slides entstehen jetzt in einem frischen Ordner `.tmp/w-<Zufall>` (vorher
      `.tmp/slides` – derselbe Fehler, den das Review 002 bei der Tonspur fand); Bildadressen bleiben gleich, solange
      die Datei dieselbe ist (sonst lüde das Raster nach jedem Aussortieren alle Bilder neu).
- [x] Phase 3 Frontend (`4a220e2`): `SlideGrid` (Cover Grid, `coverGridFill`, Fokus = Auswahl), Umschalter
      Tabelle/Raster, Aussortieren per Knopf, `Enter`, Doppelklick, `Entf`, `Rücktaste`; Bearbeiten/Speichern/
      Verwerfen und „Antwort einfügen“ in den Text-Reitern; Rückfrage vor „Mitschrift neu schreiben“. 82
      Frontend-Tests. Abweichung: „Mitschrift neu schreiben“ erscheint nur, wenn die Mitschrift von Hand bearbeitet
      ist und Slides aussortiert sind – sonst folgt sie ohnehin von selbst.
- [x] Phase 4, im Browser mit nachgestelltem Backend (01.12.2026, Chromium, 1280 × 860, dunkel): 90 Slides im
      Raster, fünf je Zeile über die volle Breite, Bild mit „Nummer · Zeit“; Klick setzt den Fokusrahmen, `Enter`
      sortiert aus (Kachel blass, Beschriftung durchgestrichen, Zähler „88 von 90 · 2 aussortiert“, Kennzahl im
      Kopf folgt), Pfeiltasten bewegen den Fokus, `Entf` sortiert aus, der Knopf heißt dann „Wieder aufnehmen“;
      der Fokus übersteht das Neuzeichnen; Scrollen ohne leere Kacheln. Reiter Zusammenfassung ohne Anbieter:
      Anfrage mit „Kopieren“ und „Antwort einfügen“ → Editor schreibbar → „Speichern“ ruft `save_artefact` mit Art
      und Text → „von Hand bearbeitet“, Knopf „Bearbeiten“. Keine Fehler in der Konsole.
      **Nicht gesehen:** das echte Fenster (WKWebView), der helle Modus.
- [ ] Phasen 5–6
