# TODO

Offene Punkte für die nächste Sitzung. Erledigtes wird gestrichen, nicht gesammelt.

## 1. Wartet auf Marc

- **Cookies aus dem Browser mit Festplattenvollzugriff:** App neu bauen, Chrome wählen – die Zeile „Sign-in“ soll
  sagen, dass macOS die Cookies sperrt; „Systemeinstellungen öffnen“ drücken, Keyframe Notes den
  Festplattenvollzugriff geben, App neu starten, das Video vom 02.12.2026 starten. Offen: Kommt dann die Frage
  nach dem Schlüsselbund („Chrome Safe Storage“)? Übersteht die Freigabe einen neuen Build (die App ist nur ad hoc
  signiert)? Gemessen ist bisher: im Terminal läuft yt-dlp mit Chromes Cookies, in der App ohne Vollzugriff nicht.
- **Abnahme im echten Fenster** (Prompt 001, Phase 4): `pnpm tauri dev`, zwei URLs mit zwei Targetnamen, Start,
  Abbrechen während Download und Slides, neuer Start, Ergebnis ansehen, Einstellungen, „Wählen…“ (nativer
  Ordnerdialog), „Ordner zeigen“. Claude konnte das Fenster nicht bedienen (kein Zugriff, keine Bildschirmaufnahme);
  geprüft sind die Oberfläche im Browser mit nachgestelltem Backend und die Pipeline mit den echten Programmen –
  Stand je Kriterium: Design 001, „Stand der Akzeptanzkriterien“.
- **Links ziehen im echten Fenster** (Prompt 007): `pnpm tauri dev` oder die Debug-App, dann aus **Safari, Chrome
  und Firefox** je einen Titel-Link und die Adresse aus der Adresszeile aufs Fenster ziehen; dazu ein Vorschaubild,
  eine Datei aus dem Finder, markierten Text – und ein Drop bei offenem Einstellungsdialog. Erwartet: je Link eine
  Zeile (mit Namen, wenn der Browser den Titel mitgibt), sonst eine Meldung; das Fenster zeigt immer weiter die App.
  Dabei zwei Fragen aus dem Review klären (Design 007, Befunde 7 und 8): Wird ein **Bild** von einer Webseite eine
  Zeile (es bringt wohl Datei und Adresse mit) – und soll es das? Und welchen Titel bekommt ein **Vorschaubild**
  (der Text des Links kann „12:34“ plus ein Abzeichen sein und gewönne gegen den echten Titel)?
  Gemessen ist bisher nur, was Safari mitgibt (`.work/drop/probe`, Design 007 M3); geprüft sind die Logik in Rust,
  das Fenster im Browser mit nachgestelltem Backend und dass die gebaute App mit dem Navigations-Wächter lädt.
- **Anbieter `anthropic`** mit einem echten API-Schlüssel einmal laufen lassen (Bilder, Fallbacks). Getestet ist er
  gegen einen lokalen Testserver.
- **Ein zweites Video mit klassischen, stehenden Folien** für die Slide-Schwellen (Design 001 §9).
- **Whisper echt ausprobieren** (Prompt 002): `brew install whisper-cpp`, ein Modell laden (z. B.
  `ggml-large-v3-turbo.bin`), in den Einstellungen wählen, ein Video ohne Untertitel starten. Bisher lief die
  Erkennung nur gegen ein nachgestelltes `whisper-cli`; die Aufrufe stammen aus dem Quelltext von whisper.cpp 1.9.6.
  Danach: `KN_E2E_TARGET=<Ordner> KN_WHISPER_MODEL=<Datei> cargo test real_run -- --ignored --nocapture`.
  Dabei auch ansehen: Sprachen ohne Leerzeichen (mit `--split-on-word` ist dort ein „Wort“ ein ganzes Segment).
  Und im echten Fenster einmal „Kopieren“ an den Installationshinweisen drücken (Einstellungen, Werkzeugstatus):
  im Browser lehnt die Zwischenablage ab, geprüft ist dort nur der Hinweis für diesen Fall.

- **Claude-CLI und `@datei`** (Review 005, behoben): Bis zum 01.12.2026 konnte ein Untertitel oder Titel mit
  `@/pfad/zu/datei` die CLI eine Datei dieses Rechners öffnen und an ihren Anbieter mitschicken lassen (Anbieter
  `claudeCli`, seit Prompt 001; gemessen mit 2.1.327). Jetzt erreicht kein `@` mehr die CLI. Für Marc: Wer mit
  dem alten Stand fremde Videos über die CLI verarbeitet hat, kann in `ai/*.request.md` der Ordner nach Zeilen
  mit `@/` suchen. Nach jedem Update der CLI neu messen: `cargo test real_mention -- --ignored --nocapture`.
- **Release 0.2.0** (Prompt 006): vorbereitet – Version gesetzt, `.dmg` baut, Notizen mit `pnpm release:notes`.
  Der Tag `v0.2.0` steht (auf `b12c80d`); der Release-Workflow hat am 01.12.2026 Pakete für alle drei Systeme
  gebaut und einen **Entwurf** mit Notizen angelegt. Offen für Marc: ein Windows- und ein Linux-Paket auf einem
  Rechner installieren und starten (dort lief die App noch nie), dann den Entwurf veröffentlichen.

## 2. Prompt 001, Reste

- **Dieselbe YouTube-URL in mehreren Schreibweisen** (Design 007, E7 – gemessen): Der Titel-Link einer Seite trägt
  `&pp=…`, die Adresszeile derselben Seite nicht; dazu kommen `&list=`, `&index=`, `&t=`, `&si=`. Für die Liste
  und für „der Ordner gehört uns“ sind das verschiedene Quellen: zwei Zeilen für ein Video, und der fertige Ordner
  der einen ist für die andere `target_exists`. Betrifft jeden Weg in die Liste (tippen, einfügen, ziehen).
  Entscheiden: Zusätze bekannter Hosts beim Prüfen kappen (welche?), oder das Video an `source.videoId` erkennen.
  Gehört zur offenen Host-Frage aus Review 001 #3.

- **Aus dem Review (Design 001, „Externes Review“), Marcs Entscheidung:** Programmpfade und Zielordner nur noch
  über Dateidialoge in Rust setzen statt als Text aus dem Fenster (#1)? Eine Liste erlaubter Hosts für URLs (#3)?
- Aus dem Review, klein: `run_version` mit sauberer Umgebung (#8); KI-Stufe neu anfragen, wenn sich Sprache,
  Bilder oder Sprechtext geändert haben (#5); Markdown aus Untertiteln in `notes.md` entschärfen (#6).

- Nach der Abnahme: Prompt und Design nach `prompts/done/` verschieben (`git mv`), Index anpassen.
- Review 001 #5 (halb erledigt): Die KI-Texte werden nicht neu angefragt, wenn sich Sprache oder Sprechtext
  ändern. Seit 005 merken sich Bildsprache und Nachbau-Prompt die Erkennung der Slides, die aussortierten und die
  gezeigten Slides (`slidesId`, `excluded`, `shown`); die Zusammenfassung hängt nicht an den Slides.

## 3. Später

- **Pakete (Prompt 006):** Das Icon ist ein erster Entwurf (`src-tauri/icons/source/make-icon.sh`). Offen:
  Signierung und Notarisierung (ohne Zertifikat fragt der Schlüsselbund nach jedem Build erneut), die
  Windows- und Linux-Pakete aus der CI wirklich ausprobieren, `ci.yml` einschalten (Tests auf drei Systemen), Updater.
- **`docs/themes.md`** stammt aus Files and Folders und beschreibt dessen Farbschemata. Hier gibt es bisher nur
  hell/dunkel nach dem System (`src/styles.css`). Entscheiden: Schemata übernehmen (eigener Prompt) oder die Datei
  entfernen.
- **Videoliste, wenn Zeilen kommen oder gehen:** Tippen, Fortschritt, Auswahl und Sperren zeichnen seit dem
  01.12.2026 nur die geänderten Zellen neu (`video-table-model.ts`: `changedCells`; Eingabefelder werden an Ort und
  Stelle angepasst, der Rest läuft über `updateCells()`). „Zeile hinzufügen“ und „Zeile entfernen“ bauen die Liste
  weiter ganz neu (`swapRows`) und stellen Fokus und Cursor von Hand wieder her. Dafür bräuchte es in der Table ein
  Einfügen/Entfernen, das die übrigen Zeilen behält (`appendRows` kann nur anhängen). `SlidePictures` bleibt:
  Aussortieren zeichnet alle Kacheln neu (gemessen: 0 von 15 Kacheln bleiben, alle 15 Bilder bleiben dank Cache).
- Videoliste: Pfeiltasten zwischen den Zeilen und `Entf` für „Zeile entfernen“ (heute: Tab und der Knopf je Zeile).
- Die Liste der Zeilen überlebt keinen Neustart der App (nur der Zielordner wird gemerkt).
- Windows und Linux: Code hinter `cfg`, aber nie gebaut oder gestartet.
