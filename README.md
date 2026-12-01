# Keyframe Notes

Desktop-App, die aus YouTube-Videos **einen Ordner mit normalen Dateien** macht. Man gibt mehrere URLs an und für
jede einen Targetnamen; im TARGET-Ordner entsteht je Video ein Unterordner mit

- dem **Video**,
- den **Slides** (Standbilder der wichtigen Seiten),
- dem **Sprechtext** und einer **Mitschrift** (je Slide das Bild und der Text bis zum nächsten Slide),
- einer **Zusammenfassung** und
- einem **Prompt, mit dem eine KI ein neues Video in derselben Art produzieren kann**.

Lokal, ohne Konto: Alles außer Zusammenfassung und Nachbau-Prompt entsteht ohne KI. Stack: Tauri 2 + Angular 22 +
Rust; Tabellen sind [GuiExpert Tables](https://github.com/guiexperttable/mono), Textfelder `editlicious-editor`.

## Stand

Das Projekt ist frisch aufgesetzt (Prompt 001, Phase 1a):

- ✅ Fenster mit Titel und Version
- ✅ Status der externen Werkzeuge: yt-dlp, ffmpeg und eine JavaScript-Laufzeit (deno oder node) – gefunden?,
  Version, Pfad; fehlt eines, nennt die App, was fehlt und in welchen Ordnern sie gesucht hat
- ⏳ Liste der Videos, Pipeline (Download, Untertitel, Slides, Mitschrift), KI-Stufen, Einstellungen – Entwurf in
  `prompts/001-projekt-und-durchstich.design.md` (Branch `feat/durchstich`)

## Voraussetzungen

- Node ≥ 22.22.3, pnpm 10, Rust stable ≥ 1.93
- `yt-dlp` und `ffmpeg` (macOS: `brew install yt-dlp ffmpeg`), empfohlen `deno`. Keyframe Notes sucht diese
  Programme nur – es lädt, installiert und aktualisiert sie nie.

## Befehle

```bash
pnpm install
pnpm tauri dev      # App starten (Dev-Server auf Port 1421 + Fenster)
pnpm check          # Version, Skript-Tests, Format, Lint, Frontend-Tests, Build, Rust fmt/clippy/Tests
```

Weitere Befehle, Layout und Regeln: [`CLAUDE.md`](CLAUDE.md). Entscheidungen und Abhängigkeiten:
[`docs/architecture.md`](docs/architecture.md). Prompts und ihre Reihenfolge: [`prompts/README.md`](prompts/README.md).

## Lizenz

MIT © 2026 Marc Kronberg
