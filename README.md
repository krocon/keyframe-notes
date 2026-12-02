# Keyframe Notes

Desktop-App, die aus YouTube-Videos – oder aus Videodateien auf dem eigenen Rechner – **einen Ordner mit normalen
Dateien** macht. Man gibt mehrere URLs oder Dateien an und für jede einen Targetnamen; im TARGET-Ordner entsteht je Video ein Unterordner mit

- dem **Video**,
- den **Slides** (Standbilder der wichtigen Seiten),
- dem **Sprechtext** und einer **Mitschrift** (je Slide das Bild und der Text bis zum nächsten Slide),
- einer **Zusammenfassung** und
- einem **Prompt, mit dem eine KI ein neues Video in derselben Art produzieren kann**.

Lokal, ohne Konto: Alles außer Zusammenfassung und Nachbau-Prompt entsteht ohne KI. Stack: Tauri 2 + Angular 22 +
Rust; Tabellen sind [GuiExpert Tables](https://github.com/guiexperttable/mono), Textfelder `editlicious-editor`.

## Stand

Umgesetzt sind der erste Durchstich (Prompt 001), der Sprechtext per Whisper (002), lokale Videodateien (003),
das Durchsehen und Bearbeiten des Ergebnisses (004), die Bildsprache per KI (005) und Links per Ziehen (007):

- ✅ Liste der Videos: URL und Targetname je Zeile, Prüfung ohne Netz (ungültige URL, doppelter Name, fremder
  Ordner), „Aus Zwischenablage einfügen“, „Namen vorschlagen“
- ✅ **Links aus dem Browser ins Fenster ziehen:** Jeder Link wird eine Zeile; bringt der Browser den Titel mit
  (Safari: beim Titel-Link eines Videos), ist der Targetname schon vorgeschlagen – ohne Netz. Aus der Adresszeile
  kommt nur die Adresse, dort hilft „Namen vorschlagen“. Im echten Fenster bisher nur mit Safari gemessen
- ✅ Pipeline je Video: nachsehen, laden (höchstens 1080p), Sprechtext aus den YouTube-Untertiteln, Slides,
  Mitschrift – mit Fortschritt, Abbruch und Fortsetzen
- ✅ Ergebnis im Fenster: Slides als Tabelle, Mitschrift, Sprechtext, Zusammenfassung, Nachbau-Prompt
- ✅ KI wahlweise: aus (die Anfragen liegen als Dateien bereit), Anthropic-API oder die lokale Claude-CLI – beide
  bekommen auf Wunsch auch Bilder der Slides; vorher fragt ein Dialog, was wohin geht
- ✅ **Anmeldung über Browser-Cookies:** Verlangt YouTube eine Anmeldung („Sign in to confirm you’re not a bot“),
  wählt man unter „Cookies aus Browser“ den Browser, in dem man angemeldet ist; yt-dlp liest dann dessen Cookies.
  Die Wahl wird nicht gespeichert. Unter macOS braucht die App dafür den **Festplattenvollzugriff**
  (Systemeinstellungen › Datenschutz & Sicherheit) – das Fenster sagt es und öffnet die Seite
- ✅ Videos ohne Untertitel: Sprechtext lokal mit **whisper.cpp** (`whisper-cli`) und einem Modell des Nutzers –
  mit Wortzeiten, damit die Mitschrift einen Satz am Seitenwechsel teilt. Bisher nur mit nachgestelltem Programm
  getestet (auf dem Entwicklungsrechner ist kein `whisper-cli` installiert)
- ✅ **Videodateien dieses Rechners** als Quelle („Dateien hinzufügen…“): ohne Netz und ohne yt-dlp; das Video
  wird in den Ordner kopiert (auf APFS als Klon ohne Platzbedarf), der Sprechtext kommt von Whisper
- ✅ **Slides durchsehen:** Raster mit vielen kleinen Bildern, einzelne Slides aussortieren (nichts wird gelöscht);
  Mitschrift, Kennzahlen und die Bilder für die KI folgen dem, was bleibt
- ✅ **Texte bearbeiten:** Mitschrift, Zusammenfassung und Nachbau-Prompt im Editor ändern und speichern – oder,
  ohne KI-Anbieter, die Antwort einer anderen KI einfügen. Was von Hand gespeichert ist, überschreibt kein Lauf
- ✅ **Bildsprache per KI:** Die KI sieht alle Slides als kleine Bilder, sagt, was Folie, Titel oder Sprecherbild
  ist, und nennt die wichtigen Seiten; aus ihnen entsteht `visual-style.md`. Sprecherbilder sortiert man mit einem
  Knopf aus – die KI selbst sortiert nie. Am Testvideo mit der Claude-CLI gelaufen: 90 Slides, 6 Sprecherbilder
- ✅ **Pakete:** `.app` und `.dmg` für macOS lassen sich bauen (eigenes Icon, Lizenztexte aller Bestandteile im
  Paket); die Einstellungen für Windows und Linux und die Workflows dafür liegen als Vorlagen bereit
  ([`docs/release.md`](docs/release.md), [`docs/ci/`](docs/ci/README.md))
- ⏳ Als Nächstes: Übergabe an `videoserien` – siehe [`prompts/README.md`](prompts/README.md)

Geprüft auf macOS mit yt-dlp 2026.11.23 und ffmpeg 9.1. Die Pakete für Windows und Linux baut der Release-Workflow
auf GitHub (0.2.0: alle drei Systeme grün) – gestartet hat sie dort noch niemand.

### Der Ordner je Video

```
TARGET/<targetname>/
  keyframe-notes.json     Manifest: Quelle (URL – oder der Pfad der Videodatei, mit Benutzername; vor dem
                          Weitergeben des Ordners ansehen), Titel, Dauer, Stufen mit Zustand, Werkzeugversionen
  video.<ext>             das Video
  subtitles.<spur>.vtt    die Untertitel, wie YouTube sie liefert
  transcript.json / .md   Sprechtext in Segmenten (bei Whisper mit der Zeit jedes Worts) / in Absätzen
  slides/NNNN_hh-mm-ss.jpg, slides/slides.json   (aussortierte Slides sind dort mit „excluded“ markiert)
  slides/thumbs/…         Vorschaubilder (480 px) für Tabelle und Raster
  notes.md                je Slide das Bild und der Text bis zum nächsten Slide
  summary.md              Zusammenfassung (KI)
  visual-style.md         Bildsprache: Seitentypen, Aufbau, Farben, Typografie (KI, aus den wichtigen Seiten)
  remake-prompt.md        Prompt für ein neues Video in derselben Art (KI)
  ai/*.request.md         was an die KI geschickt wurde – oder würde
```

## Installation

Es gibt noch **kein veröffentlichtes Release**. Wer ein Paket baut oder bekommt (`.dmg`, später `-setup.exe`,
`.msi`, `.deb`, `.rpm`, `.AppImage`):

| System | Mindestens | Paket |
|---|---|---|
| macOS | 12 | `.dmg` – App nach „Programme“ ziehen |
| Windows | 10/11 x64 | `-setup.exe` (ohne Admin-Rechte) oder `.msi` |
| Linux | WebKitGTK 4.1 (Ubuntu 22.04+, Debian 12+, Fedora 36+) | `.deb`, `.rpm`, `.AppImage` |

Die Pakete sind **nicht signiert**. macOS: beim ersten Start Rechtsklick auf die App → „Öffnen“; meldet macOS, die
App sei „beschädigt“, hilft `xattr -dr com.apple.quarantine "/Applications/Keyframe Notes.app"`. Windows:
SmartScreen → „Weitere Informationen“ → „Trotzdem ausführen“.

yt-dlp, ffmpeg und whisper.cpp sind **nicht im Paket** – siehe „Voraussetzungen“. Die Lizenztexte aller
Bestandteile der App stehen in [`THIRD-PARTY-NOTICES.txt`](THIRD-PARTY-NOTICES.txt) und liegen jedem Paket bei.

## Voraussetzungen

- Zum Bauen: Node ≥ 22.22.3, pnpm 10, Rust stable ≥ 1.93
- Zum Benutzen: `yt-dlp` und `ffmpeg` mit `ffprobe` (macOS: `brew install yt-dlp ffmpeg`), empfohlen `deno`. Für Videodateien
  des eigenen Rechners genügt ffmpeg. Keyframe Notes sucht diese
  Programme nur – es lädt, installiert und aktualisiert sie nie.
- Optional, für Videos ohne Untertitel: `whisper-cli` aus whisper.cpp (macOS: `brew install whisper-cpp`) und eine
  Modelldatei `ggml-*.bin`, die man selbst lädt (https://huggingface.co/ggerganov/whisper.cpp/tree/main, empfohlen
  `ggml-large-v3-turbo.bin`, rund 1,6 GB) und in den Einstellungen unter „Spracherkennung“ wählt. Befehl und Adresse
  stehen dort und im Werkzeugstatus auch zum Kopieren – die App führt nichts davon selbst aus.

## Befehle

```bash
pnpm install
pnpm tauri dev      # App starten (Dev-Server auf Port 1421 + Fenster)
pnpm check          # Version, Skript-Tests, Format, Lint, Frontend-Tests, Build, Rust fmt/clippy/Tests, Notices
pnpm tauri:build:mac  # .app und .dmg unter src-tauri/target/release/bundle/
```

Weitere Befehle, Layout und Regeln: [`CLAUDE.md`](CLAUDE.md). Entscheidungen und Abhängigkeiten:
[`docs/architecture.md`](docs/architecture.md). Prompts und ihre Reihenfolge: [`prompts/README.md`](prompts/README.md).

## Lizenz

MIT © 2026 Marc Kronberg
