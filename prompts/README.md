# Prompts

Keyframe Notes entsteht über **Feature-Prompts**. Jeder Prompt ist ein in sich geschlossener Auftrag; gemeinsame
Regeln stehen in [`000-arbeitsweise.md`](000-arbeitsweise.md). Zu jedem Prompt gehört ein Design-Dokument
`NNN-<slug>.design.md` (Phase 1), das vor der Umsetzung freigegeben wird. Fertige Prompts wandern nach `done/`.

## Index

| Nr. | Prompt | Slug / Branch | Braucht | Status |
|---|---|---|---|---|
| 000 | [Gemeinsame Arbeitsweise](000-arbeitsweise.md) | – | – | gilt |
| 001 | [Projekt aufsetzen und erster Durchstich](001-projekt-und-durchstich.md) | `durchstich` / `feat/durchstich` | – | umgesetzt ([Design und Fortschritt](001-projekt-und-durchstich.design.md)) · offen: Abnahme im echten Fenster durch Marc |
| 002 | [Sprechtext lokal mit Whisper](done/002-whisper.md) | `whisper` / `feat/whisper` | 001 | umgesetzt ([Design](done/002-whisper.design.md)) · offen: Lauf mit einem echten `whisper-cli` |
| 003 | [Lokale Videodateien als Quelle](done/003-lokale-videodateien.md) | `lokale-dateien` / `feat/lokale-dateien` | 001, 002 | umgesetzt ([Design](done/003-lokale-videodateien.design.md)) |
| 004 | [Slides durchsehen und Texte bearbeiten](done/004-slides-durchsehen.md) | `slides-durchsehen` / `feat/slides-durchsehen` | 001 | umgesetzt ([Design](done/004-slides-durchsehen.design.md)) |
| 005 | [Bildsprache per KI](done/005-bildsprache.md) | `bildsprache` / `feat/bildsprache` | 001, 004 | umgesetzt ([Design](done/005-bildsprache.design.md)) |
| 006 | [Pakete und Release](done/006-pakete-und-release.md) | `pakete` / `feat/pakete` | 001 | umgesetzt ([Design](done/006-pakete-und-release.design.md)) · `v0.2.0` getaggt, Release-Entwurf mit Paketen aus der CI; offen: veröffentlichen |
| 007 | [Links aus dem Browser ins Fenster ziehen](done/007-links-ziehen.md) | `links-ziehen` / `feat/links-ziehen` | 001, 003 | umgesetzt ([Design](done/007-links-ziehen.design.md)) · offen: Drags aus Chrome und Firefox und der Drop im echten Fenster |

## Nächste Prompts

Noch nicht geschrieben; Reihenfolge = Empfehlung. Jeder setzt 001 voraus.

| Nr. | Thema | Inhalt |
|---|---|---|
| 008 | Übergabe an `videoserien` | Nachbau-Prompt direkt an das Projekt `videoserien` übergeben (Serie anlegen, Konzept-Datei) |
