# Design 003: Lokale Videodateien als Quelle

> **Status:** freigegeben durch Marcs Auftrag vom 01.12.2026 („selbständig fertig machen“) · **Auftrag:**
> [003-lokale-videodateien.md](003-lokale-videodateien.md) · **Branch:** `feat/lokale-dateien`
> Messungen vom 01.12.2026 auf Marcs Mac mit ffmpeg/ffprobe 9.1 und `.work/video/video.webm`.

## Entscheidungen

| | Frage | Entscheidung |
|---|---|---|
| E1 | Weg in die Liste | Nur **„Dateien hinzufügen…“** (`pick_video_files`, Dialog in Rust, Mehrfachauswahl, Filter auf Videoendungen). Rust merkt sich die gewählten Pfade für die Sitzung (`PickedFiles` im `AppState`); `check_rows` und `start_job` nehmen einen Text nur dann als Datei an, wenn er **genau** ein gemerkter Pfad ist. Tippen oder Einfügen eines Pfads ergibt „URL ist ungültig“. Ziehen aufs Fenster: später |
| E2 | Video im Ordner | **Kopie** als `video.<ext>` – der Ordner soll für sich stehen. Auf macOS zuerst `clonefile` (APFS: sofort, kein Platz), sonst eine Kopie in Stücken mit Fortschritt und Abbruch, über eine Temp-Datei mit Umbenennen |
| E3 | Quelle im Manifest | `source.url` = **`file://`-Adresse** der Datei (`Url::from_file_path`). „Derselbe Ordner“ bleibt der Vergleich von `source.url`; an der Schema-Version ändert sich nichts. Gelesen wird beim Fortsetzen immer der Pfad **aus der Zeile** (aus dem Dialog), nie der aus dem Manifest |
| E4 | Titel, Sprache | Titel = Dateiname ohne Endung (bereinigt). Die Sprache bleibt leer: Die Angabe im Container taugt nicht (die Testdatei nennt `eng`, gesprochen wird Deutsch); Whisper erkennt sie und trägt sie ein (002) |
| E5 | ffprobe | Wird **neben dem gefundenen ffmpeg** erwartet (gleicher Ordner, gleiche Lieferung) – keine eigene Suche, keine eigene Einstellung. Fehlt es, scheitert nur die Zeile mit der Datei (`tool_missing`) |
| E6 | Untertiteldateien | Später. Sprechtext für Dateien kommt nur aus Whisper; ohne Whisper `missing` mit dem Grund `no_subtitles_local` |
| E7 | Phasen | 2 (Rust), 3 (Frontend), 4–6 zusammen |

## Messungen

```
ffprobe -v error -hide_banner -protocol_whitelist file -print_format json
        -show_entries format=duration:format_tags=title:stream=codec_type,width,height,avg_frame_rate:stream_disposition=attached_pic
        -i .work/video/video.webm
→ {"streams":[{"codec_type":"video","width":1920,"height":1080,"avg_frame_rate":"25171/839",…},{"codec_type":"audio",…}],
   "format":{"duration":"1468.461000","tags":{}}}
```

- `-protocol_whitelist file` vor `-i` stört weder `pipe:1` (Analyse: 86 400 Bytes für 3 s) noch das Einzelbild noch
  die Tonspur.
- Eine als `.mp4` getarnte HLS-Playlist (Verweis auf `http://…` bzw. `file:///etc/passwd`) öffnet ffmpeg 9.1 gar
  nicht: „Not detecting m3u8/hls with non standard extension“. Die Whitelist ist die zweite Sicherung.

## Verträge

### Quelle einer Zeile

`RowInput.url` heißt weiter so und trägt entweder eine URL oder den Pfad einer gewählten Datei (opaker Text aus
Rust). `sources::check(raw, picked)`:

| Eingabe | Ergebnis |
|---|---|
| genau ein gemerkter Pfad, Datei da, Endung erlaubt | `Source::File { path, url: file://… }` |
| gemerkter Pfad, Datei fehlt / keine normale Datei | `UrlReason::FileMissing` |
| alles andere | `urls::check_one` wie bisher |

Erlaubte Endungen (ohne Groß/Klein): `mp4 m4v mov mkv webm avi mpg mpeg wmv flv ts mts m2ts 3gp ogv`. Die Datei
darf ein Link sein (der Nutzer hat sie gewählt), muss aber auf eine normale Datei zeigen.

`RowCheck` bekommt `kind: 'url' | 'file' | null`; `UrlReason` den Wert `fileMissing`.

### Commands

| Command | Parameter → Rückgabe |
|---|---|
| `pick_video_files` | – → `PickedFile[]` = `{ path, title, suggestedName }` (leer = abgebrochen; höchstens 200) |
| `check_rows`, `start_job` | wie bisher; kennen die gemerkten Dateien |

### Aufrufe

```
ffprobe  -v error -hide_banner -protocol_whitelist file -format_whitelist <Container> -print_format json
         -show_entries format=duration:stream=codec_type,width,height,avg_frame_rate:stream_disposition=attached_pic
         -i <abs Quelldatei>
ffmpeg   … -protocol_whitelist file -format_whitelist <Container> -i video.<ext> …
         <Container> = matroska,webm,mov,mp4,avi,mpeg,mpegts,asf,flv,ogg; für Slide-Bilder image2
         (alle Eingaben, auch bei Videos von yt-dlp)
```

Ausgabe von ffprobe: höchstens 1 MiB, JSON; genommen wird der erste Video-Stream, der kein Titelbild ist
(`attached_pic == 0`). Ohne Video-Stream: `download_failed` („keine Videodatei“).

### Pipeline bei einer Datei

| Stufe | Was |
|---|---|
| `probe` | ffprobe; `video.title` = Dateiname; `source.videoId` bleibt leer; Extra `local: true` |
| `download` | Kopie nach `video.<ext>` (Endung der Quelle, klein). Extra `copied: "clone" \| "copy"`, `bytes` |
| `transcript` | kein YouTube; Whisper, sonst `missing` / `no_subtitles_local` |
| Rest | unverändert |

„Namen vorschlagen“ überspringt Dateien (ihr Name kommt schon beim Wählen).

### Programme

`Programs.yt_dlp` darf leer sein, wenn kein gestarteter Eintrag eine URL ist: `make_env(needs_yt_dlp)`. Eine URL
ohne yt-dlp scheitert dann wie bisher mit `tool_missing`. Im Fenster: `canStart` verlangt ffmpeg – und yt-dlp nur,
wenn eine startbare Zeile eine URL ist.

## Tests

Wie im Auftrag; die Fake-`ffprobe` ist ein Skript neben der Fake-`ffmpeg`.

## Fortschritt

- [x] Phase 2 Rust: `sources.rs` (Quelle einer Zeile, `PickedFiles`, `file://`), `ffprobe.rs`, `platform/files.rs`
      (Klon, sonst Kopie in Stücken mit Abbruch), Stufen `probe`/`download` für Dateien, `Needs { yt_dlp }`,
      `-protocol_whitelist file` an jeder ffmpeg-Eingabe, Command `pick_video_files`. 171 Rust-Tests grün.
      Abweichung vom Entwurf: Die Kopie läuft durch einen frischen Ordner `.tmp/w-<Zufall>` (Lehre aus dem Review
      002), und ein halbes `video.<ext>` eines abgestürzten Laufs wird vor der Kopie entfernt.
- [x] Phase 3 Frontend: „Dateien hinzufügen…“, Zeilen aus Dateien (Quelle nicht überschreibbar, Text geht
      unverändert zurück an Rust), Start ohne yt-dlp, wenn nur Dateien starten, Texte en/de. 72 Frontend-Tests grün.
- [x] Phase 4, echte Programme (`real_file`, 01.12.2026): `.work/video/video.webm` (447 MB) → Ordner in **71 s**;
      ffprobe: 1468,461 s, 1920 × 1080, 30,001 fps; Kopie als **Klon** (447 777 502 Bytes, sofort); 90 Slides wie
      beim Download; Sprechtext `missing`/`no_subtitles_local` (kein Whisper installiert); die Quelldatei ist
      unverändert (Größe und Änderungszeit). **Nicht gesehen:** der Dateidialog im echten Fenster.
- [x] Phasen 5–6: Doku, unabhängiges Review (unten) eingearbeitet, `pnpm check` grün, Debug-Build gebaut, im
      Browser mit nachgestelltem Backend angesehen („Dateien hinzufügen…“, Dateizeilen, Einstellungen).

## Externes Review (01.12.2026) – Befunde und was daraus wurde

Ein Agent, der den Code nicht geschrieben hat, las die Änderung gegen `CLAUDE.md` §4 und probierte zwei Punkte mit
dem echten ffmpeg/ffprobe 9.1 und `clonefile` aus. Kein kritischer Befund: Das Fenster kann Rust keine Datei lesen,
prüfen oder kopieren lassen, die nicht gewählt wurde. Jeder behobene Punkt bekam zuerst einen roten Test.

| # | Befund | Entscheidung | Test |
|---|---|---|---|
| 1 | Eine gesperrte Quelldatei (`uchg`, nur lesbar): Der Klon erbt Flags und Rechte, lässt sich nicht an seinen Platz schieben und nie wieder löschen | **behoben:** Die Kopie ist eine Datei von uns (`chflags 0`, `rw-r--r--`) | `platform::files::the_copy_of_a_locked_file_is_a_file_of_ours` |
| 2 | Die Endung ist nur ein Name – ffmpeg wählt den Demuxer nach dem Inhalt: Ein `ffconcat`-Skript namens `talk.mp4` oder ein `video.m3u8` aus einem bearbeiteten Manifest liest andere lokale Dateien (`-protocol_whitelist file` verhindert das nicht) | **behoben:** jede Eingabe mit `-format_whitelist` (Container bzw. `image2`; am echten ffmpeg gemessen: Skript und Playlist → „Format not on whitelist“, webm/mp4/mov/avi/ts/mkv/flv laufen); `video.<ext>` gilt nur mit einer Containerendung | `ffmpeg::every_input_is_a_local_file_of_a_known_format`, `pipeline::…a_manifest_cannot_name_a_script_as_the_video` |
| 3 | Fortsetzen nur nach dem Pfad: Wird die Datei unter demselben Namen neu exportiert, gilt der alte Ordner als fertig | **behoben:** `probe` merkt Größe und Änderungszeit; weicht die Datei ab, endet die Zeile mit `target_exists` („The video file changed …“), der alte Ordner bleibt unberührt | `pipeline::a_video_file_that_changed_since_its_folder_was_made_is_not_passed_off_as_done` |
| 4 | Zwischen Prüfung und Kopie wird der Pfad ein Ordner (würde als Ganzes geklont) oder eine Pipe (Öffnen hängt) | **behoben:** direkt vor dem Lesen noch einmal „normale Datei?“ | `platform::files::what_is_no_plain_file_is_not_copied` |
| 5 | Eine verschwundene Datei meldet der Job als „URL ungültig“ | **behoben:** `not_found` mit dem Pfad | `jobs::a_job_of_files_needs_no_yt_dlp_and_only_picked_files_are_read` |
| 6 | `ffprobe` neben ffmpeg: nicht auf „ausführbar“ geprüft; nicht gefunden, wenn ffmpeg ein Link ist | **behoben** | `ffprobe::ffprobe_is_expected_next_to_ffmpeg` |
| 7 | Der Dialog verschluckt Dateien, die nicht genommen werden | **behoben:** `pick_video_files` zählt sie, die Statuszeile sagt es | `sources::only_what_the_dialog_handed_out_is_read`, `videos.store.spec` |
| 8 | Das Fenster rechnete mit seiner eigenen Markierung „Datei“ statt mit dem, was Rust über die Quelle sagt | **behoben** (`check.kind`) | `videos.store.spec` |
| 9 | „Keine Untertitel“ auch bei einer Datei ohne Tonspur | **behoben:** `no_audio`, Whisper wird nicht gestartet | `pipeline::a_video_file_without_sound_says_so…` |
| – | Der absolute Pfad der Quelle (mit Benutzernamen) steht im Manifest des Ordners | **so entschieden** (E3); steht jetzt im README | – |
| – | Kopierfehler nannten immer die Quelldatei | **behoben:** die Meldung des Systems, ohne Pfad | – |
