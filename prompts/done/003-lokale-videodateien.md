# Prompt 003: Lokale Videodateien als Quelle

> **Slug:** `lokale-dateien` · **Branch:** `feat/lokale-dateien` · **Braucht:** 001, 002 (Sprechtext per Whisper) ·
> **Umfang:** M
> Zuerst `prompts/000-arbeitsweise.md` und `CLAUDE.md` lesen. Auftrag von Marc (01.12.2026): „mache die prompts
> selbständig fertig bis einschliesslich prompt 006, merge immer alles in den main“ – der Haltepunkt nach Phase 1
> entfällt, das Design-Dokument wird trotzdem geschrieben.

---

## Auftrag

Eine Zeile der Liste kann statt einer YouTube-URL eine **Videodatei auf diesem Rechner** nennen. Daraus entsteht
derselbe Ordner wie aus einer URL – **ohne Netz und ohne yt-dlp**: Das Video wird in den Ordner kopiert, Slides und
Mitschrift entstehen wie bisher, der Sprechtext kommt von Whisper (Prompt 002).

## Ausgangslage

- Eine Zeile ist heute `{ id, url, targetName }`; `urls::check_one` lässt nur http/https zu. Das Manifest nennt die
  Quelle als `source.url`, und „der Ordner gehört uns“ heißt: Manifest mit derselben URL.
- Die Stufe `probe` fragt yt-dlp, `download` lädt mit yt-dlp. Ohne yt-dlp startet nichts (`programs_from`,
  `ToolsStore.ready`).
- ffmpeg 9.1 liegt auf Marcs Mac, `ffprobe` daneben. Testdatei: `.work/video/video.webm` (24,5 min, VP9 + Opus).

## Ziel

1. **Dateien wählen:** Knopf „Dateien hinzufügen…“ öffnet den Dateidialog des Systems (in Rust, Mehrfachauswahl,
   nur Videoendungen). Jede Datei wird eine Zeile; der Targetname ist aus dem Dateinamen vorgeschlagen.
2. **Nur gewählte Dateien:** Das Fenster kann keinen Pfad erfinden. Rust merkt sich, welche Dateien in dieser
   Sitzung über den Dialog kamen, und nimmt nur diese als Quelle an.
3. **Pipeline:** `probe` liest Dauer, Größe und Bildrate mit `ffprobe` (liegt neben ffmpeg); `download` kopiert
   die Datei als `video.<ext>` in den Ordner (mit Fortschritt und Abbruch, auf APFS als Klon ohne Platzbedarf);
   der Rest läuft wie bei einer URL. Sprechtext: nur über Whisper, sonst `missing`.
4. **Ohne yt-dlp:** Sind alle Zeilen eines Laufs Dateien, darf yt-dlp fehlen.
5. **Fortsetzen:** Dieselbe Datei mit demselben Targetnamen setzt fort; eine andere Datei oder eine URL im selben
   Ordner ist `target_exists`.

## Regeln

- ffmpeg und ffprobe lesen eine Datei, die aus dem Netz stammen kann: Eingaben bekommen `-protocol_whitelist file`,
  und angenommen werden nur Endungen echter Videocontainer – nie Playlists oder Skripte.
- Die Quelldatei wird nie verändert, verschoben oder gelöscht.
- Der Pfad einer Quelldatei steht im Manifest des eigenen Ordners (als `file://`-Adresse) – sonst nirgends, nie in
  einer KI-Anfrage.

## Entscheidungsfragen (im Design beantworten)

1. Wie kommt eine Datei in die Liste (Dialog, Tippen, Ziehen)? Wie stellt Rust sicher, dass nur gewählte Dateien
   gelesen werden?
2. Kopieren, klonen, verlinken oder an Ort und Stelle lassen?
3. Wie steht eine Datei im Manifest, damit „derselbe Ordner“ weiter über die Quelle entschieden wird?
4. Woher kommen Titel und Sprache?
5. `ffprobe`: suchen, neben ffmpeg erwarten oder ohne auskommen?
6. Untertiteldateien neben dem Video (`.vtt`/`.srt`) – jetzt oder später?

## Tests

- Rust rein: Quelle prüfen (URL, gewählte Datei, nicht gewählte Datei, fehlende Datei, falsche Endung, Ordner,
  Link), `file://`-Adresse hin und zurück (Leerzeichen, Umlaute), ffprobe-Argumente und -Ausgabe feindlich lesen,
  Kopie mit Abbruch.
- Rust mit Fake-Programmen: Lauf mit einer Datei schreibt alle Artefakte und ruft yt-dlp nie auf; ohne yt-dlp läuft
  ein Job nur aus Dateien; Abbruch während der Kopie hinterlässt kein halbes Video; zweiter Start setzt fort;
  andere Datei im selben Ordner → `target_exists`; die Quelldatei bleibt unverändert.
- Rust ignoriert, echte Programme: `real_file` mit `KN_E2E_TARGET` und der Testdatei (ffprobe, ffmpeg).
- Angular: „Dateien hinzufügen“, Zeilen aus Dateien, Start ohne yt-dlp nur mit Dateien, Texte, Kataloge.

## Akzeptanzkriterien

1. „Dateien hinzufügen…“ → gewählte Videos stehen als Zeilen mit vorgeschlagenem Targetnamen in der Liste.
2. Start ohne Netz: Ordner mit Video, Slides, Mitschrift; mit Whisper auch Sprechtext und KI-Stufen.
3. Ein Pfad, der nicht über den Dialog kam, wird nicht gelesen.
4. Abbrechen während der Kopie: kein halbes Video; neuer Start setzt fort.
5. Fehlt yt-dlp, laufen Dateien trotzdem; URLs melden, was fehlt.
6. `pnpm check` grün.

## Nicht in diesem Prompt

- Dateien auf das Fenster ziehen, Ordner mit vielen Videos auf einmal, Untertiteldateien neben dem Video.
- Audio-Dateien ohne Bild.
