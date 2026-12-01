# Prompt 000: Gemeinsame Arbeitsweise für alle Feature-Prompts

> Gilt für alle Prompts in `prompts/` (Index und Reihenfolge: `prompts/README.md`). Jeder Feature-Prompt verweist
> hierher und beschreibt nur, was für sein Feature dazukommt. **Zuerst diese Datei lesen, dann den Feature-Prompt.**
> Bei Widersprüchen gilt diese Datei, außer der Feature-Prompt weicht ausdrücklich ab.
> Übernommen aus Files and Folders (`prompts/000-arbeitsweise.md`), gekürzt und angepasst.

---

## 1. Vor dem Start

- `CLAUDE.md` vollständig lesen, dazu `docs/architecture.md` und das Design-Dokument des Vorgänger-Prompts
  (Abschnitte „Verträge“ und „Fortschritt“).
- **Abhängigkeiten prüfen:** Jeder Prompt nennt oben, welche Prompts vorher umgesetzt sein sollten
  (`prompts/README.md` → Status). Fehlt etwas: anhalten und fragen.
- Prüfen, ob es schon einen Stand gibt (Branch `feat/<slug>`, Design-Dokument, abgehakte Definition of Done).
- Toolchain prüfen (`node -v` ≥ 22.22.3, `pnpm -v`, `cargo -V`, dazu `yt-dlp --version`, `ffmpeg -version`),
  `pnpm install`, einmal `pnpm check` – rote Checks vor dem Start sind ein eigener Befund, nicht stillschweigend
  „mitreparieren“.
- Branch **`feat/<slug>`** von `main`. Commits nach jeder grünen Phase (Conventional Commits). **Kein Push, kein
  Release, kein Force-Push** ohne ausdrückliche Anweisung.
- Taskliste mit einem Eintrag je Phase führen.

## 2. Phasen

| Phase | Ergebnis | Haltepunkt |
|---|---|---|
| 1 | Design-Dokument `prompts/NNN-<slug>.design.md` | 🛑 Freigabe abwarten |
| 2 | Rust: Specs zuerst (rot), dann Implementierung (grün) | Commit |
| 3 | Frontend: Specs zuerst, dann Implementierung | Commit |
| 4 | Ende-zu-Ende in der echten App | |
| 5 | Doku | Commit |
| 6 | Abschlussprüfung + Bericht | |

Kleine Features dürfen Phasen zusammenlegen (in Phase 1 entscheiden und im Design-Dokument festhalten). Reine
Frontend-Features lassen Phase 2 aus.

### Phase 1 – Bestand prüfen und entwerfen 🛑

- Die im Prompt genannten Code-Stellen lesen: eigenes Repo, die Vorlage in Files and Folders und – bei
  Tabellen-Themen – die GuiExpert Table im Mono-Repo (`CLAUDE.md` §5). Tabelle „Baustein → wofür → passt / fehlt /
  muss erweitert werden“.
- Für jede Entscheidungsfrage im Prompt: Optionen, Empfehlung, Begründung. **Was sich messen lässt, wird gemessen**
  (am echten Video, mit den echten Programmen) – Messwerte mit Befehl ins Design-Dokument.
- Fakten über externe Programme und Dienste (Optionen von yt-dlp und ffmpeg, API eines KI-Anbieters) in der
  installierten Version bzw. der aktuellen Dokumentation nachlesen, nichts aus dem Gedächtnis.
- **Verträge zuerst:** Rust-Commands (Name, Parameter, Rückgabe, Fehlercodes, Events/Channels) und die passenden
  TS-Typen; Dateiformate mit Schema-Version; UI-Skizze (ASCII reicht) mit Fokus-Reihenfolge und ARIA-Rollen.
- Tests planen: welche Fälle in Rust, welche im Frontend, welche nur Ende-zu-Ende.
- Ergebnis als `prompts/NNN-<slug>.design.md` (Kopf: Status, Datum, Entscheidungen; unten Abschnitt „Fortschritt“
  für Sitzungswechsel). **Danach anhalten** und bestätigen lassen.

### Phase 2 – Rust

- Logik in reinen Modulen ohne Tauri (testbar), Command-Schicht dünn (`commands.rs` bzw. `commands/<bereich>.rs` –
  neue Dateien in `SOURCES` des Tests `command_rules` eintragen).
- Tests mit `tempfile`: Normalfall, Unicode/Leerzeichen/Umlaute, fehlende Rechte (als root nicht prüfbar → bedingt
  testen), Abbruch mitten in der Operation, kaputte und zu große Eingaben. Externe Programme als Fake-Skripte.
  Plattformspezifisches mit `#[cfg(...)]`; Pfade über `std::path` – keine Separator-Annahmen.
- Lange Arbeit: Job mit Fortschritt (`tauri::ipc::Channel`), Abbruch-Token, nie auf dem Async-Runtime-Thread
  blockieren. Was auf die Platte schreibt, wird in Rust validiert (Targetname, fremder Ordner, …).
- `cargo fmt`, `cargo clippy --all-targets -D warnings`, `cargo test` grün → Commit.

### Phase 3 – Frontend

- Backend nur über die typisierte Fassade (`app/core/...Api`), Fake-Implementierung für Tests in `src/testing/`.
- Zustand mit Signals in Stores; `OnPush`, zoneless. Veraltete Antworten verwerfen (Request-Sequenz).
- Tabellen sind GuiExpert Tables, mehrzeilige Texte `<editlicious-editor>` über den Wrapper `shared/text-view/`.
- **Barrierefreiheit:** sichtbarer Fokus, jede Funktion per Tastatur, Dialoge mit `role="dialog"`/`aria-modal`,
  Fokusfalle und Rückgabe des Fokus, Live-Region für Statusmeldungen, Kontraste in hell und dunkel.
- Texte aus Katalogen (en + de). Alles aus dem Netz ist Nutzerdaten: nie unescaped in `innerHTML`.
- Styling nur über Tokens aus `src/styles.css` (neue Tokens dort für hell **und** dunkel ergänzen).
- `pnpm format:check`, `pnpm lint`, `pnpm test`, `pnpm build` grün → Commit.

### Phase 4 – Ende-zu-Ende

- Die App wirklich starten (`pnpm tauri dev`) und jedes Akzeptanzkriterium des Prompts durchspielen – mit einem
  TARGET-Ordner unter `.work/`, Targetnamen mit Umlauten, Leerzeichen und Emoji, und einem bereits vorhandenen
  fremden Ordner.
- Nie in echten Nutzerdaten arbeiten. Was ins Netz geht (yt-dlp, KI-Anbieter), nur mit den im Prompt genannten
  Testvideos und nur so oft wie nötig.
- Nicht Prüfbares (andere Plattformen, KI ohne Schlüssel) im Bericht ausdrücklich nennen.

### Phase 5 – Doku

- `docs/architecture.md` (Entscheidungen, Herkunft übernommener Bausteine, neue Abhängigkeiten mit Begründung, CSP),
  README („Stand“), `CLAUDE.md`, wenn sich Regeln, Befehle oder Layout geändert haben, `TODO.md`.
- Im Prompt-Index `prompts/README.md` den Status abhaken; Design-Dokument „Fortschritt“ abschließen.
- **Fertige Prompts nach `prompts/done/` verschieben** (Auftrag, `*.design.md` und zugehörige Bilder; `git mv`, Links
  im Index auf `done/` umstellen) – in `prompts/` liegen nur offene Prompts.

### Phase 6 – Abschlussprüfung

```bash
pnpm check
pnpm tauri build --debug --no-bundle
```

Danach Ende-zu-Ende-Durchlauf (Phase 4) wiederholen. Bei allem Sicherheitsrelevanten (externe Programme, Pfade,
Netz, KI-Anfragen, Schlüssel): Review durch einen separaten Agenten, der den Code nicht geschrieben hat
(Schwerpunkte nennt der Feature-Prompt).

**Abschlussbericht** (kurz, konkret): Was wurde geändert? Welche Dateien? Welche Befehle liefen tatsächlich? Welche
Checks grün? Welche Probleme/Einschränkungen (inkl. nicht getesteter Plattformen)? Nächster Schritt? Commits (Hash +
Titel). Gefundene Lücken in der GuiExpert Table oder in editlicious mit Vorschlag für deren Repo.

## 3. Definition of Done (zusätzlich zu der des Feature-Prompts)

- [ ] Design-Dokument freigegeben 🛑
- [ ] Rust- und Frontend-Specs grün, `pnpm check` grün, Debug-Build der App gebaut
- [ ] Akzeptanzkriterien Ende-zu-Ende geprüft
- [ ] Tastaturbedienung und Fokus geprüft, hell und dunkel angesehen
- [ ] Doku aktuell, Prompt-Status abgehakt
- [ ] Commits auf `feat/<slug>`, kein Push/Release ohne Anweisung
