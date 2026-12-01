# Prompt 007: Links aus dem Browser ins Fenster ziehen

> **Slug:** `links-ziehen` · **Branch:** `feat/links-ziehen` · **Braucht:** 001, 003 (Grenze zu Videodateien) ·
> **Umfang:** S–M
> Zuerst `prompts/000-arbeitsweise.md` und `CLAUDE.md` lesen. Auftrag von Marc (01.12.2026): „per drag and drop
> können Links vom Browser ins fenster geschoben werden. url wird als neue Zeile aufgenommen, der Titel erraten.“
> Der Haltepunkt nach Phase 1 gilt.

---

## Auftrag

Ein Link, den der Nutzer aus einem Browser **auf das Fenster zieht**, wird eine neue Zeile der Videoliste: die URL
geprüft wie beim Einfügen aus der Zwischenablage, der Targetname **erraten** aus dem Titel, den der Browser dem
Link mitgibt – ohne Netz. Was sich nicht erraten lässt, bleibt leer und geht wie bisher über „Namen vorschlagen“.

## Ausgangslage

- Drei Wege führen heute in die Liste: tippen, „Aus Zwischenablage einfügen“ (`VideosStore.paste` →
  `JobsApi.parseUrlLines` → `urls::parse_lines`) und „Dateien hinzufügen…“ (`pick_video_files`). Einfügen legt
  Zeilen **ohne** Targetnamen an; den Namen bringt erst „Namen vorschlagen“ (yt-dlp, also Netz) über
  `target::suggest_name(title)`.
- **Ziehen geht heute nicht**, und zwar still: Mit der Vorgabe `dragDropEnabled: true` (in `tauri.conf.json` nicht
  gesetzt) hängt Tauri einen eigenen Drop-Handler an den WebView, der jeden Drop für erledigt erklärt. Auf macOS
  reicht wry ihn dann nicht an WKWebView weiter – die Seite sieht weder `dragover` noch `drop`. Tauris eigenes
  Ereignis nennt nur **Dateipfade**; bei einem Link ist die Liste leer. Gelesen (nicht gemessen) in
  `tauri-runtime-wry-2.13.0/src/lib.rs` (`with_drag_drop_handler`, endet mit `true`) und
  `wry-0.58.2/src/wkwebview/drag_drop.rs` (`collect_paths` nimmt nur `isFileURL`).
- Mit `dragDropEnabled: false` bekommt die Seite HTML5-Drag-and-drop. Dann gilt aber das Verhalten des WebViews
  selbst: Ein Link oder eine Datei, die die Seite nicht annimmt, kann **das Fenster dorthin navigieren**.
- Was ein Browser einem gezogenen Link mitgibt (`DataTransfer`): `text/uri-list`, `text/plain`, oft `text/html`
  (`<a href="…">Linktext</a>`), Firefox dazu `text/x-moz-url` (URL, darunter der Titel). Was Safari, Chrome und
  Firefox auf Marcs Mac **wirklich** liefern, hängt davon ab, was gezogen wird (Link im Text, Vorschaubild auf
  YouTube, Adresszeile, Tab, Lesezeichen) – das ist zu messen, nicht zu raten.
- Prompt 003 hat „Dateien auf das Fenster ziehen“ ausgeklammert. Die Regel dazu steht: Eine Videodatei wird nur
  Quelle, wenn sie über den Dateidialog in Rust kam (`sources::PickedFiles`).

## Ziel

1. **Ziehen und loslassen:** Schwebt ein Link über dem Fenster, zeigt es sichtbar, dass es ihn annimmt (Rahmen und
   eine Zeile Text). Beim Loslassen entsteht je Link eine Zeile – am Ende der Liste, leere Zeilen weichen wie beim
   Einfügen.
2. **URL wie beim Einfügen:** geprüft und normalisiert in Rust (`urls::check_one`), nur http/https, nichts doppelt
   (auch nicht gegenüber Zeilen, die schon da sind), höchstens `MAX_URLS`. Eine Meldung in der Live-Region sagt,
   wie viele Links übernommen und wie viele übergangen wurden.
3. **Titel erraten:** Aus dem, was der Drag mitbringt, wird ein Titel gewählt (Reihenfolge der Quellen:
   Entscheidungsfrage 4) und über `target::suggest_name` zum Targetnamen der neuen Zeile; der Titel steht wie bei
   einer gewählten Datei an der Zeile. Ist der „Titel“ leer, die URL selbst oder sichtbar kein Titel (eine
   Laufzeit wie `12:34`), bleibt der Targetname leer.
4. **Kein Netz beim Loslassen.** Geraten wird nur aus den Daten des Drags.
5. **Nicht immer:** Während ein Job läuft (`processing()`) oder ein Dialog offen ist, nimmt das Fenster nichts an –
   der Mauszeiger zeigt es, eine Zeile bleibt aus.
6. **Das Fenster bleibt, wo es ist:** Kein Drop – Link, Datei, Bild, Text, egal wo im Fenster – navigiert den
   WebView, öffnet etwas oder landet ungefragt in einem Eingabefeld.

## Regeln

- **Alles im Drag ist feindlich.** Es kommt von einer beliebigen Webseite: jede Zeichenkette vor der Verarbeitung
  begrenzen (Grenzen im Design festlegen), HTML nie in das lebende Dokument und nie in `innerHTML`, beim Lesen des
  HTML wird nichts geladen und nichts ausgeführt (kein `<img>`, kein Skript, kein Handler), der Titel erscheint nur
  als Text. Nichts davon wird geloggt.
- **Die URL prüft Rust**, das Fenster nie. Neue oder erweiterte Commands über `JobsApi` (+ `FakeJobsApi`), DTOs auf
  beiden Seiten synchron, Commands `async`.
- **Ein Drop macht nie eine Datei zur Quelle.** `file://`, Pfade, gezogene Dateien, `javascript:` und `data:`
  werden übergangen und nie angefasst – die Regel aus 003 bleibt unberührt.
- **Kein Netz ohne Zutun** (`CLAUDE.md` §4). Ob das Loslassen ein solches Zutun ist, entscheidet Frage 5; ohne
  ausdrückliche Entscheidung dafür bleibt es bei „nein“.
- **Ziehen ist ein Zusatz, kein einziger Weg:** „Aus Zwischenablage einfügen“ bleibt der Weg mit der Tastatur.
- Die Videoliste bleibt eine GuiExpert Table; neue Zeilen kommen über den vorhandenen Weg (`swapRows`). Texte aus
  den Katalogen (en + de), Farben aus den Tokens (hell und dunkel).
- Ändert sich `dragDropEnabled`, steht das mit Begründung in `docs/architecture.md`. Die CSP bleibt, wie sie ist.

## Entscheidungsfragen (im Design beantworten)

1. **Welcher Weg?** HTML5-Drag-and-drop mit `dragDropEnabled: false`, Tauris Ereignis (kennt nur Pfade) oder ein
   eigener nativer Handler? Was geht mit dem Abschalten verloren (heute nutzt niemand Tauris Drop-Ereignis – aber
   ein späteres „Videodateien aufs Fenster ziehen“ bräuchte Pfade aus Rust)? Windows (WebView2) und Linux
   (WebKitGTK): nachlesen, als ungetestet nennen.
2. **Wo ist das Ziel?** Das ganze Fenster oder nur die Videoliste? Was geschieht über einem Eingabefeld der
   Tabelle und über dem Editor (deren Vorgabe wäre: die URL als Text einsetzen)?
3. **Wer liest den Titel heraus?** Das Fenster (z. B. `DOMParser` – prüfen und belegen, dass dabei nichts lädt und
   nichts läuft) und schickt Paare aus URL und Titel, oder Rust aus den rohen Zeichenketten (ein HTML-Parser wäre
   eine neue Abhängigkeit)?
4. **Welche Quelle für den Titel, in welcher Reihenfolge, und wann ist ein Fund zu schlecht?** Messen mit Safari,
   Chrome und Firefox an YouTube: Titel-Link, Vorschaubild auf der Startseite und in der Seitenleiste, Adresszeile,
   Tab, Lesezeichen. Tabelle „Browser × Quelle → Typen im Drag → erratener Titel“ ins Design.
5. **Titel aus dem Netz, wenn der Drag keinen bringt?** Ist das Loslassen ein Zutun des Nutzers im Sinn von
   `CLAUDE.md` §4, sodass „Namen vorschlagen“ für die neuen Zeilen von selbst laufen darf? Empfehlung mit
   Begründung; Vorgabe: nein.
6. **Namenskonflikt:** Der erratene Name steht schon in der Liste oder der Ordner gehört einem anderen Video –
   der Prüfung überlassen (die Zeile zeigt den Fehler) oder einen freien Namen bilden?
7. **Dieselbe URL?** Ein auf YouTube gezogener Link trägt oft Zusätze (`&list=`, `&pp=`, `&t=`). „Der Ordner gehört
   uns“ hängt an derselben URL im Manifest – dasselbe Video, einmal getippt und einmal gezogen, wäre
   `target_exists`. Hier aufräumen, so lassen wie beim Einfügen, oder als eigener Punkt nach `TODO.md`?
8. **Zweite Linie gegen Navigation:** Reicht `preventDefault` im ganzen Fenster, oder gehört dazu ein
   Navigations-Handler in Rust, der nur die eigene Herkunft zulässt? Heute gibt es keinen (`lib.rs`).

## Tests

- **Rust:** die Funktion, die aus den Daten eines Drops Zeilen macht – `text/uri-list` mit Kommentarzeilen (`#`)
  und CRLF, mehrere Links, Doppelte, Grenze, fremde Schemata (`file:`, `javascript:`, `data:`), Zugangsdaten, zu
  lang, Steuerzeichen; Titel → Targetname (Umlaute, Emoji, nur Satzzeichen → leer, Titel = URL → leer, Laufzeit →
  leer), zu große Eingaben; `command_rules`.
- **Angular, rein:** Lesen eines nachgestellten `DataTransfer` – jeder Typ da oder nicht, Firefox mit
  `text/x-moz-url`, HTML mit Anker, mit Bild und `alt`, mit Skript und `onerror` (nichts läuft, nichts lädt), zu
  groß. Der Drag einer Datei gilt nicht als Link.
- **Angular, Store und Komponente:** Drop legt Zeilen mit Namen an, vorhandene nicht doppelt, leere Zeilen weichen,
  Meldung; nichts während eines Jobs und bei offenem Dialog; Fehler der Fassade; der Hinweis erscheint bei
  `dragenter` und verschwindet bei `dragleave` (auch über verschachtelten Elementen), nach dem Drop und nach `Esc`;
  **jeder** Drop im Fenster wird abgefangen; Kataloge.
- **Im Browser mit nachgestelltem Backend:** nachgestellter Drop mit `DataTransfer`, hell und dunkel ansehen.
- **Im echten Fenster:** Nur dort zeigt sich, ob der WebView den Drop bekommt und was die Browser mitgeben. Kann
  Claude das Fenster nicht bedienen (`TODO.md` §1), früh Marc um den Versuch bitten und die Liste der Versuche
  (Frage 4) mitgeben.

## Akzeptanzkriterien

1. Ein Link aus Safari, Chrome und Firefox, auf das Fenster gezogen, steht als neue Zeile mit normalisierter URL
   in der Liste.
2. Bringt der Browser einen Titel mit, ist der Targetname gefüllt und gültig; sonst ist er leer, und „Namen
   vorschlagen“ arbeitet wie bisher.
3. Mehrere Links auf einmal und derselbe Link zweimal verhalten sich wie beim Einfügen; die Meldung nennt
   übernommen und übergangen.
4. Text ohne Adresse, eine Datei, ein Bild, ein `javascript:`-Link: keine Zeile, eine Meldung, das Fenster zeigt
   weiter die App.
5. Während eines Jobs und bei offenem Dialog wird nichts übernommen.
6. Beim Loslassen startet kein Programm und geht nichts ins Netz.
7. `pnpm check` grün.

## Review (Phase 6, separater Agent)

Schwerpunkte: Daten des Drags als feindliche Eingabe (Größen, HTML, nichts geladen oder ausgeführt), kein Weg von
einem Drop zu einem Dateipfad, Navigation des WebViews, kein Netz ohne Zutun.

## Nicht in diesem Prompt

- Videodateien oder Ordner auf das Fenster ziehen; `.webloc`- und `.url`-Dateien aus dem Finder.
- Zeilen durch Ziehen umsortieren; etwas aus der App herausziehen.
- Playlists und Kanäle in einzelne Videos auflösen.
