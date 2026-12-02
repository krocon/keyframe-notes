import type { Translation } from '../../core/i18n/i18n';
import type { ResultTexts } from './result-texts';

export const RESULT_TEXTS_DE: Translation<ResultTexts> = {
  heading: 'Ergebnis',
  programSaid: 'Das hat das Programm gemeldet:',
  headingOf: (name: string) => `Ergebnis: ${name}`,
  tabs: {
    slides: 'Slides',
    notes: 'Mitschrift',
    transcript: 'Sprechtext',
    summary: 'Zusammenfassung',
    visualStyle: 'Bildsprache',
    remakePrompt: 'Nachbau-Prompt',
  },
  tabList: 'Teile des Ergebnisses',
  nothingSelected: 'Wähle eine Zeile der Liste, um zu sehen, was in ihrem Ordner liegt.',
  nothingYet: 'Für diese Zeile gibt es noch keinen Ordner. „Start“ legt ihn an.',
  loading: 'Lese …',
  colTime: 'Zeit',
  colPicture: 'Bild',
  colText: 'Text bis zum nächsten Slide',
  slideAlt: (n: number) => `Slide ${n}`,
  slideExcludedAlt: (n: number) => `Slide ${n}, aussortiert`,
  slidesView: 'Darstellung der Slides',
  viewTable: 'Tabelle',
  viewGrid: 'Raster',
  slidesCount: (kept: number, all: number, out: number) =>
    out ? `${kept} von ${all} · ${out} aussortiert` : `${all} Slides`,
  gridHint:
    'Pfeiltasten bewegen, Enter oder Doppelklick sortiert einen Slide aus – oder nimmt ihn wieder auf. Gelöscht wird nichts.',
  keySlide: 'wichtige Seite',
  speaker: 'Sprecher',
  excludeSpeakers: (n: number) =>
    n === 1 ? 'Das Sprecherbild aussortieren' : `Die ${n} Sprecherbilder aussortieren`,
  takeSpeakersBack: (n: number) =>
    n === 1 ? 'Das Sprecherbild wieder aufnehmen' : `Die ${n} Sprecherbilder wieder aufnehmen`,
  exclude: 'Aussortieren',
  include: 'Wieder aufnehmen',
  notesEdited: 'Die Mitschrift wurde von Hand bearbeitet und folgt den Slides nicht mehr.',
  rewriteNotes: 'Mitschrift neu schreiben',
  rewriteAsk: 'Die bearbeitete Mitschrift ersetzen?',
  rewriteYes: 'Ja, neu schreiben',
  rewriteNo: 'Nein',
  edit: 'Bearbeiten',
  paste: 'Antwort einfügen',
  pasteHint: 'Schreibe den Text hier oder füge die Antwort einer KI deiner Wahl ein.',
  save: 'Speichern',
  discard: 'Verwerfen',
  editedByHand: 'von Hand bearbeitet – kein Lauf überschreibt das',
  release: 'Wieder den Läufen überlassen',
  lockedByJob: 'Ein Job läuft – bis er endet, lässt sich nichts ändern.',
  noSlides: 'Keine Slides.',
  numbers: (slides: number, words: number, wpm: string) =>
    `${slides} Slides · ${words} Wörter · ${wpm} Wörter je Minute`,
  copy: 'Kopieren',
  copied: 'Kopiert.',
  request:
    'Das ist die Anfrage an die KI. Kopiere sie in eine KI deiner Wahl oder wähle in den Einstellungen einen Anbieter.',
  states: {
    pending: 'Noch nicht erzeugt.',
    running: 'Wird gerade erzeugt …',
    missing: 'Dafür fehlt die Grundlage.',
    skipped: 'Übersprungen, weil etwas fehlt, das dafür nötig ist.',
    needsAi: 'Es ist kein KI-Anbieter eingeschaltet.',
    failed: 'Das hat nicht geklappt.',
  },
  reasons: {
    no_subtitles:
      'Das Video hat keine Untertitel in seiner eigenen Sprache. Mit whisper-cli und einem Modell (Einstellungen: Spracherkennung) erkennt die App den Sprechtext selbst. Wie man beides bekommt, steht dort.',
    no_subtitles_local:
      'Zu einer Videodatei dieses Rechners gibt es keine Untertitel. Mit whisper-cli und einem Modell (Einstellungen: Spracherkennung) erkennt die App den Sprechtext selbst. Wie man beides bekommt, steht dort.',
    no_audio: 'Das Video hat keine Tonspur.',
    no_speech: 'Die Spracherkennung hat im Video keine Sprache gehört.',
    no_transcript: 'Es gibt keinen Sprechtext.',
    no_video: 'Das Video wurde nicht geladen.',
    no_slides: 'Es gibt keine Slides.',
    images_off: 'Das Mitschicken der Slides als Bilder ist in den Einstellungen abgeschaltet.',
    no_images: 'Dieser KI-Anbieter nimmt keine Bilder an.',
    no_provider: 'Es ist kein KI-Anbieter eingestellt.',
    no_probe: 'Das Video konnte nicht nachgesehen werden.',
  },
};
