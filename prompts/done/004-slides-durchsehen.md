# Prompt 004: Slides durchsehen und Texte bearbeiten

> **Slug:** `slides-durchsehen` · **Branch:** `feat/slides-durchsehen` · **Braucht:** 001 · **Umfang:** L
> Zuerst `prompts/000-arbeitsweise.md` und `CLAUDE.md` lesen. Auftrag von Marc (01.12.2026): „mache die prompts
> selbständig fertig bis einschliesslich prompt 006, merge immer alles in den main“ – der Haltepunkt nach Phase 1
> entfällt, das Design-Dokument wird trotzdem geschrieben.

---

## Auftrag

Bisher ist das Ergebnis eines Videos **nur zum Ansehen**. Die Slide-Erkennung liefert aber auch Bilder, die keine
Slides sind (das Testvideo: etwa 6 Sprecherbilder unter 90), und die KI-Texte will man nachbessern – oder, ohne
Anbieter, die Antwort einer anderen KI einfügen. Dieser Prompt macht das Ergebnis **bearbeitbar**:

1. **Slides durchsehen:** eine zweite Ansicht des Reiters „Slides“ als **Raster** (Cover Grid der GuiExpert Table)
   mit vielen kleinen Bildern auf einmal. Einzelne Slides lassen sich **aussortieren** und wieder aufnehmen.
2. **Mitschrift neu schreiben:** `notes.md`, Kennzahlen und die Bilder für die KI folgen den Slides, die bleiben.
3. **Texte bearbeiten und speichern:** Mitschrift, Zusammenfassung und Nachbau-Prompt im Editor ändern und in den
   Ordner zurückschreiben. Ohne KI-Anbieter: die Antwort einer anderen KI einfügen und speichern.

## Ausgangslage

- `slides/slides.json` kennt je Slide `{ n, time, pickTime, standSeconds, file, hash }`. Die Bilder gehen in voller
  Größe (1920 × 1080, ~150 kB) ins Fenster, gezeigt werden 160 × 90 (`TODO.md`). Rust beantwortet höchstens acht
  Bilder gleichzeitig; ein Raster mit dreißig großen Bildern braucht **Vorschaubilder**.
- Die Table baut (bis 1.1.119) bei jedem Scroll-Schritt alle Zellen neu; `SlidePictures` hängt das alte `<img>`
  wieder ein. 1.1.120 löst das in der Table, liegt aber noch nicht auf npm (der Lauf „Publish to npm“ scheiterte am
  01.12.2026 an einem Browser-Test).
- Die Stufe `notes` schreibt `notes.md` bei **jedem** Lauf neu; die KI-Stufen behalten einen fertigen Text nur bei
  gleichem Anbieter und Modell. Beides würde Handarbeit überschreiben.
- `shared/text-view/` kann schon editieren (`readonly = false`, `valueChange`) – so arbeitet der Einstellungsdialog.

## Ziel

### Slides

- Umschalter „Tabelle | Raster“ im Reiter „Slides“. Das Raster zeigt je Slide Bild, Nummer und Zeit; ein
  aussortierter Slide bleibt sichtbar, aber blass und durchgestrichen.
- Bedienung mit Maus **und** Tastatur: Pfeiltasten bewegen den Fokus (bringt das Cover Grid mit), `Enter` oder
  Doppelklick schaltet „aussortiert“ um, ebenso `Entf`/`Rücktaste` und ein Knopf für den Slide mit dem Fokus.
- Aussortiert heißt: Der Slide steht weiter in `slides.json` (mit `excluded: true`) und seine Datei bleibt liegen –
  nichts wird gelöscht. Er fehlt in der Tabelle, in `notes.md`, in den Kennzahlen und unter den Bildern für die KI;
  sein Text fällt dem Slide davor zu.
- **Vorschaubilder** (`slides/thumbs/`, 480 px breit) entstehen in der Stufe `slides`; für Ordner von früher werden
  sie beim nächsten Start nachgeholt. Tabelle und Raster zeigen die Vorschau, das volle Bild bleibt die Datei.

### Texte

- In den Reitern Mitschrift, Zusammenfassung und Nachbau-Prompt: „Bearbeiten“ → der Editor wird schreibbar →
  „Speichern“ / „Verwerfen“. Der Sprechtext bleibt nur lesbar (er ist aus `transcript.json` abgeleitet).
- Ohne Anbieter (`needsAi`): neben der Anfrage ein Knopf „Antwort einfügen“ – ein leerer Editor, dessen Inhalt als
  Zusammenfassung bzw. Nachbau-Prompt gespeichert wird.
- Ein von Hand gespeicherter Text ist im Manifest markiert (`edited`) und wird **von keinem Lauf überschrieben**.
  „Mitschrift neu schreiben“ ersetzt eine bearbeitete Mitschrift erst nach Rückfrage.

## Regeln

- Das Fenster nennt Slides **per Nummer** und Texte **per Art** – nie per Pfad. Rust schreibt nur in einen Ordner
  mit unserem Manifest, atomar, begrenzt (Text höchstens 4 MiB, bereinigt), und nie während ein Job läuft.
- Nichts wird gelöscht: Aussortieren ist umkehrbar.
- Jede Tabelle und jedes Raster ist eine GuiExpert Table; Lücken dort werden nicht hier umgangen, sondern als
  `// TODO(guiexpert)` markiert und für das Mono-Repo vorgeschlagen.

## Entscheidungsfragen (im Design beantworten)

1. Wo steht „aussortiert“ – in `slides.json`, im Manifest oder in einer eigenen Datei?
2. Schreibt Aussortieren die Mitschrift sofort neu oder erst auf Knopfdruck?
3. Was passiert mit den Markierungen, wenn die Slides mit anderen Parametern neu erkannt werden?
4. Wie groß sind die Vorschaubilder, und wann entstehen sie?
5. Welche Texte sind bearbeitbar; wie verträgt sich das mit dem Überspringen der Stufen?
6. Braucht das Raster den Element-Cache `SlidePictures` (solange 1.1.120 fehlt)?

## Tests

- Rust: `slides.json` mit `excluded` (alt und neu), Mitschrift/Kennzahlen/KI-Bilder ohne aussortierte Slides,
  `set_slides_excluded` (unbekannte Nummer, fremder Ordner, während eines Jobs, Link statt Datei),
  `save_artefact` (Art nicht erlaubt, zu groß, Steuerzeichen, fremder Ordner, während eines Jobs), Überspringen
  bearbeiteter Texte in der Pipeline, Vorschaubilder (entstehen, werden nachgeholt, kommen nur über Tokens).
- Angular: Umschalter, Raster-Zeilen aus dem Ergebnis, Aussortieren über Store und Fassade, Bearbeiten/Speichern/
  Verwerfen je Reiter, „Antwort einfügen“, gesperrt während eines Jobs, Fehler, Kataloge.
- Im Browser mit nachgestelltem Backend: Raster zeichnet, Tastatur, kein Flackern beim Scrollen.

## Akzeptanzkriterien

1. Der Reiter „Slides“ hat Tabelle und Raster; das Raster füllt die Breite und lässt sich mit Tastatur bedienen.
2. Ein aussortierter Slide fehlt in Tabelle, Mitschrift und Kennzahlen; „wieder aufnehmen“ stellt alles her.
3. Ein bearbeiteter Text steht in der Datei, übersteht einen neuen Start und ist im Manifest markiert.
4. Ohne Anbieter lässt sich die Antwort einer anderen KI als Zusammenfassung speichern; die Zeile zeigt „fertig“.
5. Während ein Job läuft, ist nichts bearbeitbar.
6. `pnpm check` grün.

## Nicht in diesem Prompt

- Slides umsortieren, zusammenlegen oder neue Zeitpunkte von Hand setzen.
- Den Sprechtext bearbeiten. Mehrere Slides auf einmal markieren.
- Auswahl der wichtigen Seiten durch die KI (Prompt 005).
