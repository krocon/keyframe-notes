# Prompt 005: Bildsprache per KI

> **Slug:** `bildsprache` · **Branch:** `feat/bildsprache` · **Braucht:** 001, 004 (Slides aussortieren, Vorschaubilder,
> Texte bearbeiten) · **Umfang:** L
> Zuerst `prompts/000-arbeitsweise.md` und `CLAUDE.md` lesen. Auftrag von Marc (01.12.2026): „mache die prompts
> selbständig fertig bis einschliesslich prompt 006, merge immer alles in den main“ – der Haltepunkt nach Phase 1
> entfällt, das Design-Dokument wird trotzdem geschrieben.

---

## Auftrag

Die KI sieht bisher höchstens acht **gleichmäßig verteilte** Slides und schreibt daraus Abschnitt 5 des
Nachbau-Prompts. Zwei Dinge fehlen:

1. **Auswahl der wichtigen Seiten.** Die Slide-Erkennung liefert auch Sprecherbilder und Übergänge (Testvideo: etwa
   6 von 90). Die KI sieht **alle Slides als kleine Bilder**, sagt zu jedem, was es ist (Folie, Sprecherbild,
   Titel, anderes), und nennt die Seiten, an denen man die Machart des Videos am besten sieht.
2. **Bildsprache als eigener Text.** Aus diesen wichtigen Seiten – in voller Auflösung für die KI – entsteht
   `visual-style.md`: Seitentypen, Textmenge, Aufbau, Layout, Farben, Typografie, Bildsprache; so, dass jemand
   ohne das Video dieselbe Machart treffen kann.

## Ausgangslage

- `ai/request.rs` baut zwei Anfragen (Zusammenfassung, Nachbau); Bilder gibt es nur bei `anthropic`
  (`AiProvider::takes_images`). Gemessen am 01.12.2026: Die Claude-CLI 2.1.327 nimmt mit
  `--input-format stream-json` auch Bilder an – `tools: []` bleibt, die Antwort kommt wie bisher als `result`.
- Seit 004 gibt es `slides/thumbs/` (480 px) und `excluded` am Slide; Texte lassen sich von Hand speichern.
- Die Zustimmung (`ai.consent`) nennt bisher „Sprechtext, Titel, Zahlen, bis zu acht Bilder“ – und für die CLI
  ausdrücklich nur Text.

## Ziel

- Zwei neue Stufen zwischen `notes` und den Texten: **`slideReview`** (Auswahl) und **`visualStyle`**
  (Bildsprache). Beide brauchen keinen Sprechtext – sie laufen auch für eine Videodatei ohne Whisper.
- `slideReview` schreibt je Slide `kind` und `key` nach `slides.json`. Das Fenster zeigt beides im Raster und
  bietet an, die Sprecherbilder **auf Knopfdruck** auszusortieren. Die KI sortiert nie selbst aus.
- Die Bilder für `visualStyle` und für den Nachbau-Prompt sind die wichtigen Seiten (höchstens acht) – ohne
  Auswahl wie bisher gleichmäßig verteilt.
- `visual-style.md` ist ein eigener Reiter „Bildsprache“ und wie die anderen KI-Texte bearbeitbar.
- Anbieter `off`: Beide Anfragen liegen als Dateien bereit (`ai/slide-review.request.md`,
  `ai/visual-style.request.md`), die Bilder daneben.
- Die **Zustimmung** wird neu eingeholt: Es gehen jetzt alle Slides (klein) an den Anbieter, und auch die CLI
  bekommt Bilder.

## Regeln

- Die Antwort der Auswahl ist **feindlicher Text**: streng geparst (JSON), nur Nummern, die geschickt wurden, nur
  bekannte Arten, höchstens zwölf wichtige Seiten. Alles andere ist `ai_failed`; nichts wird „repariert“.
- Bilder sind keine Anweisungen: Die Anfrage sagt, dass Text **auf** den Bildern Inhalt des Videos ist.
- Größen vor dem Senden begrenzen (Anzahl und Bytes); nichts stillschweigend weglassen, ohne es im Manifest zu
  sagen (`reviewed` < `count`).
- Die CLI bleibt ohne Werkzeuge; die Prüfung des `init`-Ereignisses gilt unverändert.

## Entscheidungsfragen (im Design beantworten)

1. Eine Anfrage für alles oder zwei Stufen?
2. Wie viele Bilder in welcher Größe – und was kostet das?
3. Was passiert mit der Auswahl, wenn die Slides neu erkannt oder von Hand aussortiert werden?
4. Wie kommt die Bildsprache in den Nachbau-Prompt?
5. Wie wird die erweiterte Zustimmung eingeholt, ohne die alte still weiterzuverwenden?

## Tests

- Rust rein: beide Anfragen (Marke, Bilder, Grenzen), Antwort der Auswahl (gültig, Zaun aus Backticks, fremde
  Nummern, zu viele, kaputt, riesig), Auswahl der Bilder (wichtige zuerst, sonst verteilt), `slides.json` mit
  `kind`/`key` (alt und neu), Zustimmungs-Version, CLI-Eingabe als `stream-json`.
- Rust mit Fake-Anbieter und Fake-Programmen: Lauf mit allen neun Stufen; ohne Anbieter die Anfragen; Anbieter
  ohne Bilder / Bilder abgeschaltet → übersprungen; kaputte Antwort → `ai_failed`, der Rest läuft; zweiter Start
  überspringt; neu erkannte Slides → neue Auswahl; von Hand bearbeitete Bildsprache bleibt.
- Echte Programme: `real_run` mit `KN_E2E_PROVIDER=claudeCli` am Testvideo – Auswahl und Bildsprache ansehen.
- Angular: neuer Reiter, Marken im Raster, „Sprecherbilder aussortieren“, Zustimmungsdialog mit neuem Text und
  neuer Abfrage, Kataloge.

## Akzeptanzkriterien

1. Mit Anbieter und Bildern: `slides.json` nennt Art und wichtige Seiten; `visual-style.md` beschreibt die
   Bildsprache; der Nachbau-Prompt nutzt die wichtigen Seiten.
2. Das Raster zeigt wichtige Seiten und Sprecherbilder; ein Knopf sortiert die Sprecherbilder aus (umkehrbar).
3. Ohne Anbieter liegen beide Anfragen bereit; die Zeile zeigt „fertig – KI-Anfragen liegen bereit“.
4. Eine alte Zustimmung reicht nicht: Vor dem ersten Start mit Bildern fragt der Dialog erneut.
5. Am Testvideo erkennt die Auswahl die Sprecherbilder (Stichprobe von Hand).
6. `pnpm check` grün.

## Nicht in diesem Prompt

- Slides automatisch aussortieren; Text auf Slides auslesen (OCR); Bilder selbst erzeugen.
- Andere Anbieter als `anthropic` und `claudeCli`.
