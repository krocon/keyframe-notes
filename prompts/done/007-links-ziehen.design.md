# Design 007: Links aus dem Browser ins Fenster ziehen

> **Status:** freigegeben von Marc am 01.12.2026 („freigabe“) · **Auftrag:** [007-links-ziehen.md](007-links-ziehen.md) ·
> **Branch:** `feat/links-ziehen` (von `main` @ `363a0bc`; `pnpm check` dort grün)
> Messungen vom 01.12.2026 auf Marcs Mac (macOS 27.2.1, Tauri 2.13.0, wry 0.58.2).
> Die Drop-Sonde (M3) lief am 01.12.2026 für **Safari** (3 von 17 Schritten); Chrome, Firefox und die Drops ohne
> Annahme sind nicht gemessen und werden in Phase 4 im echten Fenster nachgeholt.

## Entscheidungen

| | Frage | Entscheidung |
|---|---|---|
| E1 | Welcher Weg | **HTML5-Drag-and-drop**, dafür `dragDropEnabled: false` am Fenster `main`. Tauris Ereignis kennt nur Dateipfade (M1) und taugt für Links nicht; ein eigener nativer Handler hieße drei Plattform-Implementierungen statt eines Web-Standards. Verloren geht Tauris `tauri://drag-drop` – das nutzt hier niemand (kein Treffer im Quelltext). Ein späteres „Videodateien aufs Fenster ziehen“ müsste den Schalter zurückdrehen oder die Pfade anders aus Rust holen; das steht dann in dessen Design. Windows: Laut Tauri-Doku ist genau dieser Schalter nötig, damit HTML5-Drag-and-drop in WebView2 geht. Linux: wry hängt seine GTK-Signale nur bei eingeschaltetem Handler an. Beides gelesen, nicht gestartet |
| E2 | Wo ist das Ziel | **Das ganze Fenster.** Ein Satz Listener am `document` fängt jeden Drag von außen (`dragenter`/`dragover`/`drop` mit `preventDefault`): Nichts landet in einem Eingabefeld oder im Editor, nichts navigiert. Ein Drag, der **im Fenster** begann (`dragstart` gesehen, bis `dragend`), bleibt unberührt – Text im Editor verschieben geht weiter |
| E3 | Wer liest den Titel | **Das Fenster**, mit `DOMParser` – gemessen: lädt und startet nichts (M2). Es schickt Rohdaten an einen neuen Command; **Rust** prüft jede URL, bereinigt jeden Titel und bildet den Namen. Rust als HTML-Leser wäre eine neue direkte Abhängigkeit (`html5ever`/`kuchikiki` stecken über Tauri schon im Baum) für eine Aufgabe, die der WebView nachweislich harmlos löst |
| E4 | Quellen für den Titel | Der Reihe nach: **1.** `text/x-moz-url` (URL, Zeile darunter Titel), **2.** `text/html`: je `a[href]` der Text des Ankers, sonst sein `title`, sonst `aria-label`, sonst das `alt` eines Bildes darin. Ein Titel gilt nur für **dieselbe** URL (nach `check_one` gleich). Verworfen wird, was leer ist, selbst eine Adresse ist, keinen Buchstaben enthält (`12:34`) oder keinen gültigen Namen ergibt. Gemessen (M3): Safari liefert beim Titel-Link Text **und** `title` – beide der Videotitel; aus der Adresszeile kommt **kein** Titel, der Name bleibt dort leer. Nichts wird gekappt („ - YouTube“ kam in keiner Messung vor). Punkt 1 (Firefox) ist ungemessen und bleibt, weil er nichts kostet |
| E5 | Netz beim Loslassen | **Nein.** `CLAUDE.md` §4 nennt zwei Knöpfe; ein Drag kann ein Versehen sein, und „Namen vorschlagen“ startet yt-dlp gegen YouTube. Fehlt neuen Zeilen der Name, sagt es die Meldung und nennt den Knopf |
| E6 | Namenskonflikt | **Der Prüfung überlassen.** Die Zeile zeigt „doppelt“ bzw. `target_exists` wie nach dem Tippen. Ein selbst gebildeter freier Name würde aus „derselbe Name = fortsetzen“ still einen zweiten Ordner machen |
| E7 | Dieselbe URL mit Zusätzen | **Nicht hier.** Der Drop verhält sich wie das Einfügen (gleich = nach `check_one` gleich). `&list=`, `&pp=`, `&t=`, `&si=` betreffen jeden Weg in die Liste und die Frage „gehört der Ordner uns“ – eigener Punkt in `TODO.md` (zusammen mit der offenen Host-Frage aus Review 001 #3) |
| E8 | Zweite Linie gegen Navigation | **Ja, beides.** `preventDefault` im Fenster **und** ein Navigations-Wächter in Rust (`tauri::plugin::Builder::on_navigation`, in 2.13.0 vorhanden), der nur die eigene Herkunft zulässt. Der Wächter gilt auch für alles, was nichts mit Drops zu tun hat |
| E9 | Phasen | 2 (Rust), 3 (Frontend), 4–6 zusammen |

## Messungen

**M1 – Warum heute nichts ankommt (gelesen):** `tauri-runtime-wry-2.13.0/src/lib.rs` hängt bei
`drag_drop_handler_enabled` einen Handler an, der immer `true` zurückgibt; `wry-0.58.2/src/wkwebview/drag_drop.rs`
ruft dann nie `super` – WKWebView sieht den Drop nicht. `collect_paths` nimmt nur `isFileURL`.

**M2 – `DOMParser` und feindliches HTML (gemessen):** `.work/drop/domparser.swift`, ein WKWebView ohne Fenster,
jede Anfrage läuft über ein eigenes Schema und wird gezählt. Das HTML enthält `<script>` (inline und `src`), `<img>`
mit `onerror`/`onload`, `<link>`, `@import`, `<iframe>`, `<video poster autoplay>`, `<svg onload>`, `<object>`,
`<input autofocus onfocus>`, `<details ontoggle>`, `<meta refresh>`.

| Weg | gestartete Handler | Anfragen |
|---|---|---|
| `new DOMParser().parseFromString(html, 'text/html')` | 0 | 0 |
| `<template>.innerHTML = html` | 0 | 0 |
| Gegenprobe: `innerHTML` im lebenden Dokument (ohne `meta refresh`) | 3 (`ontoggle`, 2 × `onerror`) | 9 |

Aus dem geparsten Dokument lesbar: `href`, Text, `title`, `alt`. Dazu die CSP des Pakets als weitere Schranke
(kein Inline-Skript, Bilder nur `'self'`/`data:`/`knslide:`); im Dev-Modus gibt es keine CSP – dort trägt M2 allein.
Nicht gemessen: WebView2 (Windows), WebKitGTK (Linux).

**M3 – Was die Browser mitgeben (gemessen für Safari):** `.work/drop/probe.swift` öffnet ein Fenster mit einem
blanken WKWebView (= `dragDropEnabled: false`) und führt durch 17 Schritte; notiert werden die Typen bei
`dragenter` und beim Drop und die Daten je Typ (Dateipfade geschwärzt) – nach `.work/drop/probe.log`, nichts
verlässt den Rechner. Marc hat am 01.12.2026 die ersten drei Schritte gemacht. Ein zweiter Start der Sonde hat das
Log des ersten überschrieben (seitdem wächst es nur noch); die Werte des ersten Laufs stehen hier, der zweite liegt
in `.work/drop/probe.run2.log`.

| Browser | Quelle | Typen (bei `dragenter` = beim Drop) | URL | erratener Titel |
|---|---|---|---|---|
| Safari | Titel-Link (Playlist-Seite) | `text/uri-list`, `text/html`, `text/plain` | `…/watch?v=…&list=WL&index=1&t=12s&pp=…` | der Videotitel: Text des `<a>` und sein `title` |
| Safari | Vorschaubild | kein Drop notiert („Weiter“ ohne Drop) | – | – |
| Safari | Adresszeile | `text/plain`, `text/uri-list` | `…/watch?v=…&list=WL&index=1&t=12s` | keiner |
| Safari | 2. Lauf, ein Drop – notiert unter „Titel-Link“, nach der URL eher die Adresszeile | `text/plain`, `text/uri-list` | `…/watch?v=…&list=WL&index=1&t=12s` | keiner |
| Chrome, Firefox | alle | *nicht gemessen* | | |
| – | Text, Bild, Datei; Feld ohne Annahme | *nicht gemessen* | | |

Was daraus folgt:

- **Der Drop kommt an**, sobald Tauris Handler aus dem Weg ist, und die Typen sind schon bei `dragenter` bekannt.
- Das HTML ist ein einzelner Anker mit `href` (dieselbe URL wie in `text/uri-list`, nach dem Auflösen von `&amp;`)
  und einer langen `style`-Angabe von Safari: 609 Zeichen – weit unter der Grenze von 128 KiB.
- **E7 ist kein Randfall:** Dieselbe Seite gibt für dasselbe Video zwei verschiedene URLs her (Link mit `&pp=…`,
  Adresszeile ohne). Zieht man beide, stehen zwei Zeilen in der Liste; ein fertiger Ordner des einen ist für die
  andere `target_exists`. Das bleibt wie entschieden ein eigener Punkt, gehört aber oben in `TODO.md`.
- Ob ein Drop, den niemand annimmt, den WebView navigiert, ist **nicht gemessen**. E8 baut beide Sicherungen
  ohnehin; in Phase 4 wird im echten Fenster geprüft, dass nichts navigiert.

## Verträge

### Rust: `urls::parse_dropped` und der Command

```rust
// keep in sync: src/app/core/jobs/jobs.models.ts
pub struct DropInput   { uri_list: String, plain: String, named: Vec<NamedLink> }   // deny_unknown_fields
pub struct NamedLink   { url: String, title: String }
pub struct DroppedLink { url: String, title: String, suggested_name: String }
pub struct DroppedLinks { links: Vec<DroppedLink>, skipped: usize }
```

| Schritt | Regel |
|---|---|
| Größe | zusammen höchstens `MAX_TEXT` (256 KiB), `named` höchstens 50 → sonst `too_many` (kein neuer Fehlercode) |
| URLs | Zeilen von `uri_list` ohne Kommentarzeilen (`#`), CRLF verträglich; ergibt das **keine** gültige URL, die Zeilen von `plain` (nur ganze Zeilen, wie beim Einfügen). Jede durch `check_one`; ohne Doppelte; höchstens `MAX_URLS`; alles andere zählt `skipped` |
| Titel | der erste Eintrag aus `named`, dessen URL nach `check_one` dieselbe ist und dessen Titel besteht: `text::clean_line(…, 300)`, nicht leer, keine Adresse, mindestens ein Buchstabe, `target::suggest_name` nicht leer. Sonst `title` und `suggested_name` leer |
| Nie | ein Zugriff auf Platte, Netz oder `PickedFiles`: `file:`, `javascript:`, `data:` scheitern an `check_one` (`Scheme`) und werden nur gezählt |

`parse_dropped_links(drop: DropInput) -> Result<DroppedLinks, AppError>` – `async`, rein, ohne Zustand.

### Rust: Navigations-Wächter

`lib.rs`: ein Inline-Plugin `stay` mit `on_navigation(|_, url| stays_in_app(url))`. `stays_in_app` ist eine reine
Funktion: erlaubt `tauri://localhost`, `http(s)://tauri.localhost` und – nur im Dev-Build – die `devUrl`
(`http://localhost:1421`); sonst nichts. In Phase 2 am echten Fenster prüfen, dass Bilder (`knslide:`), Worker und
WASM des Editors davon unberührt bleiben (das sind keine Navigationen); schlägt das fehl, kommt der Befund hierher.

### TypeScript

```ts
// jobs.models.ts – keep in sync: Rust urls.rs
interface DropInput { readonly uriList: string; readonly plain: string;
                      readonly named: readonly { url: string; title: string }[]; }
interface DroppedLink { readonly url: string; readonly title: string; readonly suggestedName: string; }
interface DroppedLinks { readonly links: readonly DroppedLink[]; readonly skipped: number; }
// JobsApi
abstract parseDroppedLinks(drop: DropInput): Promise<DroppedLinks>;
```

| Baustein | Aufgabe |
|---|---|
| `features/videos/drop-data.ts` (rein) | `readDrop(source)`: liest `text/uri-list`, `text/plain` (je auf 64 KiB gekürzt), `text/x-moz-url` und `text/html` (über 128 KiB: nicht gelesen) → `DropInput`; Anker über `DOMParser`, höchstens 50 Paare, Titel auf 500 Zeichen. `dragKind(types)`: `'files'` \| `'data'`. Kennt nur `{ types, getData }` – in jsdom testbar |
| `features/videos/link-drop.ts` (Komponente, einmal in `app.ts`) | die Listener am `document`, der Hinweis über dem Fenster; ruft den Store. Keine Logik über URLs |
| `VideosStore.dropLinks(input)` | wie `paste()`: nichts bei `processing()`; Fassade fragen; Zeilen, deren URL schon in der Liste steht, zählen als übergangen; neue Zeilen mit `targetName = suggestedName` und `title`; leere Zeilen weichen; Meldung; `check()` |
| `VideosStore.dropRefused(kind)` | Meldung für Dateien bzw. für „nichts darin“ – ohne Aufruf an Rust |

**Gesperrt** ist das Fenster, solange `store.processing()` gilt oder ein `dialog[open]` im Dokument steht (es gibt
genau eine Dialog-Komponente, `shared/dialog/modal.ts`). Dann: `dropEffect = 'none'`, kein Hinweis, kein Drop –
`preventDefault` bleibt, damit auch dann nichts navigiert. *(Nach dem Review: der Hinweis sagt „Gerade wird nichts
angenommen“, s. Befund 3.)*

**Kein Hängenbleiben des Hinweises:** Zähler über `dragenter`/`dragleave`; zurück auf null bei `drop`, bei
`dragend` und wenn das Fenster den Fokus verliert. `Esc` beendet einen Drag im System – im Fenster kommt dann
`dragleave` an.

### Oberfläche

```
┌──────────────────────────────────────────────────────────────┐
│ ┌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌┐ │   Hinweis: fest über dem ganzen Fenster,
│ ╎  Werkzeuge · Einstellungen                               ╎ │   gestrichelter Rahmen in der Akzentfarbe,
│ ╎  Videoliste                                              ╎ │   leicht getönt, `pointer-events: none`,
│ ╎            ⤓  Loslassen: Der Link wird eine neue Zeile   ╎ │   `aria-hidden` (rein sichtbar).
│ ╎  Ergebnis                                                ╎ │
│ └╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌┘ │
└──────────────────────────────────────────────────────────────┘
```

Das Ergebnis steht in der vorhandenen Statuszeile der Videoliste (`role="status"`, `aria-live="polite"`); die neue
Zeile wird ausgewählt. Fokus-Reihenfolge und Tastaturweg ändern sich nicht: „Aus Zwischenablage einfügen“ bleibt.
Neue Tokens nur, wenn die Akzentfarbe für Rahmen und Tönung nicht reicht (dann hell **und** dunkel).

### Texte (`videos-texts.ts` + `.de.ts`)

| Schlüssel | Deutsch |
|---|---|
| `dropHint` | Loslassen: Der Link wird eine neue Zeile |
| `dropped(taken, skipped)` | „1 Link übernommen“ / „3 Links übernommen, 2 übergangen“ |
| `dropNoNames(n)` | Name fehlt bei 1 Zeile – „Namen vorschlagen“ holt den Titel |
| `dropKnown(n)` | Der Link steht schon in der Liste. |
| `dropNothing` | Darin steckt keine Web-Adresse. |
| `dropFiles` | Videodateien kommen über „Dateien hinzufügen…“ in die Liste. |

## Tests

- **Rust (`urls.rs`):** `uri_list` mit `#`-Zeilen und CRLF; mehrere, doppelte, über der Grenze; `file:`,
  `javascript:`, `data:`, Zugangsdaten, zu lang, Steuerzeichen; `plain` nur als Ersatz; Titel nur bei derselben
  URL; Titel mit Umlauten und Emoji, nur Satzzeichen, gleich der URL, `12:34`, Bidi-Zeichen, 10 000 Zeichen; zu
  große Eingabe und zu viele Paare → `too_many`. `stays_in_app` für jede erlaubte und einige fremde Adressen.
  `command_rules` bleibt grün.
- **Angular, rein (`drop-data.spec.ts`):** jeder Typ da oder nicht; Firefox mit `text/x-moz-url`; HTML mit Anker,
  mit Bild und `alt`, mit `title`; HTML mit `<script>` und `onerror` (ein Zähler am `window` bleibt 0); zu großes
  HTML wird nicht gelesen; 60 Anker → 50; `Files` → `'files'`.
- **Angular, Store:** Zeilen mit Namen und Titel, vorhandene URL nicht doppelt, leere Zeilen weichen, Meldungen
  (übernommen, übergangen, Name fehlt, nichts darin, Dateien), nichts bei `processing()`, Fehler der Fassade.
- **Angular, Komponente:** Hinweis bei `dragenter`, weg bei `dragleave` über verschachtelten Elementen, nach `drop`,
  nach `dragend`; `preventDefault` bei jedem Drag von außen, auch gesperrt; ein Drag von innen bleibt unberührt;
  bei offenem Dialog kein Aufruf des Stores. `catalogs.spec.ts`.
- **Browser mit nachgestelltem Backend:** nachgestellter Drop (`new DataTransfer()` – in WebKit gemessen: geht),
  hell und dunkel.
- **Echtes Fenster:** Akzeptanzkriterien 1–6 mit den drei Browsern. Kann ich das Fenster nicht bedienen
  (`TODO.md` §1), bitte ich Marc um genau diese Versuche.

## Was Marc entscheidet

1. Freigabe des Entwurfs. Chrome und Firefox prüfe ich mit dir in Phase 4 im echten Fenster.
2. E5: kein Netz beim Loslassen. E7: URL-Zusätze nicht hier, sondern nach `TODO.md`.
3. E2: das ganze Fenster als Ziel, Felder und Editor nehmen von außen nichts an.

## Fortschritt

- [x] Phase 1: Bestand gelesen, M1/M2 gemessen, Sonde gebaut und selbst getestet, Entwurf geschrieben.
- [x] M3 für Safari (Marc, 01.12.2026), E4 eingetragen. Chrome, Firefox, Drops ohne Annahme: Phase 4.
- [x] Freigabe (Marc, 01.12.2026)
- [x] Phase 2 Rust (`e55263b`): `urls::parse_dropped` (+ `drop_title`, `is_address`), Command
      `parse_dropped_links`, `navigation::stays_in_app` mit dem Inline-Plugin `stay`, `dragDropEnabled: false`.
      211 Rust-Tests grün, clippy sauber.
- [x] Phase 3 Frontend (`ac4a41b`): `drop-data.ts`, `LinkDrop`, `VideosStore.dropLinks`, Fassade, Fake, Texte
      en/de. 133 Frontend-Tests grün.
- [x] Phase 4, im Browser mit nachgestelltem Backend (01.12.2026, 1200 × 800, hell und dunkel): Hinweis über dem
      ganzen Fenster; Drop des gemessenen Safari-Links auf ein Eingabefeld der Tabelle → neue Zeile mit Namen, das
      Feld bleibt leer; Adresszeile → Zeile ohne Namen und der Hinweis auf „Namen vorschlagen“; derselbe Link noch
      einmal → „steht schon in der Liste“; Text → „keine Web-Adresse“; feindliches Markup → 0 Handler, 0 Anfragen;
      bei offenem Einstellungsdialog kein Hinweis, keine Zeile, nichts im Dialog.
- [x] Phase 4, echtes Fenster: Die Debug-App (`pnpm tauri build --debug --bundles app`) lädt mit dem
      Navigations-Wächter wie zuvor (Werkzeuge gefunden, Zielordner da) – gesehen am 01.12.2026.
      Der Build nach dem Review startet (Prozess und Fenster da), ein Bild davon gab es nicht mehr: der
      Bildschirm war gesperrt.
      **Nicht geprüft:** ein echter Drag aus einem Browser auf dieses Fenster, Chrome und Firefox überhaupt, und ob
      ein nicht angenommener Drop navigieren würde (`TODO.md` §1). Aus einem Browser kann ich nicht ziehen.
- [x] Phasen 5–6: Doku, `pnpm check`, unabhängiges Review (unten).

## Abweichungen vom Entwurf

- **`readDrop` schickt je Anker alle Funde** (Text, `title`, `aria-label`, `alt`) statt des ersten: Welcher taugt,
  sagt Rust – so greift „sonst“ auch dann, wenn der Text nur eine Laufzeit ist. Gleiche Paare nur einmal.
- **Eine Adresse wird nie gekürzt** (ein Stück davon wäre eine andere Adresse): `text/uri-list` und `text/plain`
  verlieren über der Grenze ganze Zeilen, ein `href` über 4096 Zeichen gilt nicht.
- **`hasFiles` statt `dragKind`:** Ein Drag mit Dateien wird trotzdem gelesen (ein Bild von einer Webseite bringt
  Datei **und** Adresse mit); die Meldung zu Dateien kommt nur, wenn kein Link darin war.
- **`LinkDrop` gibt den Drag nicht weiter** (`stopPropagation` in der Capture-Phase) – `preventDefault` allein
  hielte einen Editor mit eigenem `drop` nicht ab. Ein Drag von innen, der nie endet (sein Element verschwand),
  gilt nur bis zum nächsten Mausdruck als „von innen“.
- **Neuer Text `dropKnown`** („Der Link steht schon in der Liste.“) – das Einfügen sagt in diesem Fall „keine
  Web-Adresse“, was nicht stimmt.
- **`parse_dropped` antwortet `None`**, wenn der Drop zu groß ist; der Command macht daraus `too_many`.
- Gesperrt wird wie beim Einfügen bei `processing()` – ein laufendes „Namen vorschlagen“ sperrt nicht.
- Nach dem Review: höchstens **20 Links je Drop** (`MAX_DROP_LINKS`), die Liste höchstens 200 Zeilen; der Hinweis
  erscheint nur bei einem Drag, der ein Link sein kann, und sagt „Gerade wird nichts angenommen“, wenn gesperrt
  ist (Text `dropLocked`; dazu `listFull`); die Grenzen des Fensters sind 32 Ki Zeichen je Text und 16 Ki Zeichen
  für alle Paare.

## Externes Review (01.12.2026) – Befunde und was daraus wurde

Ein Agent, der den Code nicht geschrieben hat, las `363a0bc..ac4a41b` gegen `CLAUDE.md` §4, den Auftrag und diesen
Entwurf, dazu die Quellen von Tauri 2.13.0 und wry 0.58.2. **Kein kritischer Befund:** Markup erreicht das Dokument
nie, ein Drop nennt nie eine Datei, der Wächter hält den geprüften Tricks stand (Groß/Klein, Port, Benutzerteil,
Punkt am Ende, `%2e`, Backslash). Im echten Fenster lief dabei nichts.

| # | Befund | Entscheidung | Test |
|---|---|---|---|
| 1 | Ein Drop kann die Liste über 200 Zeilen füllen; `check_rows` lehnt dann jede Prüfung ab, nichts startet mehr, und die Seite bestimmt, wie viele Zeilen der Drag **eines** Links trägt | **behoben:** höchstens 20 Links je Drop (Rust), die Liste nimmt nur, was bis 200 noch passt – auch beim Einfügen; sonst „Die Liste ist voll“ | `urls::one_drop_cannot_fill_the_list` (rot gesehen), `videos.store.spec` |
| 2 | Ein Titel, der mitten in einem Emoji gekürzt wird (oder ein halbes Zeichen im Text), lässt den ganzen Drop scheitern: Rusts JSON-Leser lehnt die Anfrage ab (vom Review gemessen) | **behoben:** halbe Zeichen werden U+FFFD, gekürzt wird nie in einem Zeichen | `drop-data.spec` |
| 3 | `dropEffect = 'none'` wirkt auf macOS nicht: wry macht ohne eigenen Handler aus „nichts“ ein „kopieren“ (`drag_drop.rs`) – der Mauszeiger kann „jetzt nicht“ nicht zeigen | **behoben:** der Hinweis sagt es selbst („Gerade wird nichts angenommen“, ohne Akzentfarbe). Ziel 5 des Auftrags gilt damit über den Hinweis, nicht über den Zeiger | `link-drop.spec` |
| 4 | Ein Element, das unter dem Zeiger neu gezeichnet wird (Fortschrittszelle), meldet sein Verlassen nie: der Zähler bleibt hängen, der Hinweis später auch | **behoben:** Ein Drag, von dem 700 ms nichts kam, ist weg (`HINT_TIMEOUT_MS`); der Zähler ist nur noch für das schnelle Verschwinden da | `link-drop.spec` |
| 5 | „Drag von innen“ blieb gesetzt, wenn dessen Element verschwand; der nächste Drag von außen wäre dann nicht abgefangen worden | **behoben:** 1,5 s ohne Lebenszeichen, und er gilt als beendet (`INNER_TIMEOUT_MS`) | `link-drop.spec` |
| 6 | Grenzen im Fenster in Zeichen, in Rust in Bytes: ein großer Text in CJK endete mit „zu viel“ statt mit „keine Web-Adresse“; `MAX_HREF` 4096 neben 2048 in Rust | **behoben:** 32 Ki + 32 Ki + 16 Ki Zeichen bleiben mit drei Bytes je Zeichen unter 256 KiB; `MAX_HREF` 2048 | `drop-data.spec` |
| 7 | Ein Bild von einer Webseite bringt vermutlich Datei **und** Adresse mit und würde eine Zeile – Kriterium 4 sagt „ein Bild: keine Zeile“; beim Vorschaubild in einem Link will man die Zeile aber | **offen, erst messen:** was Safari, Chrome und Firefox bei Bild und Vorschaubild mitgeben (`TODO.md` §1). Bis dahin: Die Adresse zählt, wie in „Abweichungen“ beschrieben | – |
| 8 | Der Text eines Ankers schlägt `title`; „12:34 LIVE“ auf einem Vorschaubild hat einen Buchstaben und gewönne gegen den echten Titel | **offen, erst messen** (wie 7) | – |
| 9 | Wächter: `http(s)://tauri.localhost` ist auch auf macOS erlaubt; unlesbare Adressen lässt Tauri selbst durch (`unwrap_or(true)`); unter Windows prüft wry nur den Hauptrahmen | **so gelassen:** dieselbe Regel auf jedem System ist einfacher zu prüfen; die App hat keine iframes; die anderen beiden liegen in Tauri/wry | – |
| 11 | Der Hinweis versprach auch bei Dateien und bloßem Text eine Zeile | **behoben:** nur bei `text/uri-list` oder `text/x-moz-url`; abgefangen wird weiter jeder Drag | `link-drop.spec`, `drop-data.spec` |

Die Tests zu 2–6 und 11 entstanden vor der Korrektur, liefen aber erst danach (ohne die neuen Exporte übersetzen sie
nicht); rot gesehen ist nur der zu 1.
