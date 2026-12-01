import type { Translation } from '../../core/i18n/i18n';
import type { VideosTexts } from './videos-texts';

export const VIDEOS_TEXTS_DE: Translation<VideosTexts> = {
  target: 'Zielordner',
  targetPlaceholder: 'Noch kein Ordner gewählt',
  choose: 'Wählen…',
  heading: 'Videos',
  addRow: 'Zeile hinzufügen',
  paste: 'Aus Zwischenablage einfügen',
  addFiles: 'Dateien hinzufügen…',
  suggest: 'Namen vorschlagen',
  start: 'Start',
  cancel: 'Abbrechen',
  showFolder: 'Ordner zeigen',
  settings: 'Einstellungen',
  colNumber: '#',
  colUrl: 'URL oder Datei',
  colName: 'Targetname',
  colDuration: 'Dauer',
  colStage: 'Stufe',
  colProgress: 'Fortschritt',
  urlOf: (n: number) => `URL oder Datei der Zeile ${n}`,
  nameOf: (n: number) => `Targetname der Zeile ${n}`,
  removeRow: (n: number) => `Zeile ${n} entfernen`,
  noRows: 'Noch keine Videos.',
  summary: (videos: number, invalid: number) =>
    `${videos} ${videos === 1 ? 'Video' : 'Videos'}` + (invalid ? ` · ${invalid} ungültig` : ''),
  pasted: (taken: number, skipped: number) =>
    `${taken} ${taken === 1 ? 'URL' : 'URLs'} eingefügt` +
    (skipped ? `, ${skipped} Zeilen übersprungen` : ''),
  filesAdded: (taken: number, skipped: number) =>
    `${taken} ${taken === 1 ? 'Datei' : 'Dateien'} hinzugefügt` +
    (skipped ? `, ${skipped} schon in der Liste` : ''),
  filesSkipped: (n: number) => `${n} nicht übernommen (keine Videodatei oder zu viele auf einmal)`,
  pasteNothing: 'In der Zwischenablage steht keine Web-Adresse.',
  pasteRefused: 'Die Zwischenablage konnte nicht gelesen werden.',
  dropHint: 'Hier loslassen: Der Link wird eine neue Zeile',
  dropped: (taken: number, skipped: number) =>
    `${taken} ${taken === 1 ? 'Link' : 'Links'} übernommen` +
    (skipped ? `, ${skipped} übergangen` : ''),
  dropNoNames: (n: number) =>
    `Name fehlt bei ${n} ${n === 1 ? 'Zeile' : 'Zeilen'} – „Namen vorschlagen“ holt den Titel`,
  dropKnown: (n: number) =>
    n === 1 ? 'Der Link steht schon in der Liste.' : 'Die Links stehen schon in der Liste.',
  dropNothing: 'Darin steckt keine Web-Adresse.',
  dropFiles: 'Videodateien kommen über „Dateien hinzufügen…“ in die Liste.',
  needTarget: 'Bitte zuerst einen Zielordner wählen.',
  needTools: 'ffmpeg fehlt – oder yt-dlp, das jede URL braucht. Siehe „Externe Werkzeuge“.',
  jobEnd: {
    done: 'Fertig.',
    doneWithErrors: 'Fertig – nicht alles hat geklappt, siehe die Zeilen.',
    cancelled: 'Abgebrochen. Ein neuer Start setzt dort fort.',
    failed: 'Konnte nicht starten.',
  },
  stages: {
    probe: 'Nachsehen',
    download: 'Download',
    transcript: 'Sprechtext',
    slides: 'Slides',
    notes: 'Mitschrift',
    slideReview: 'Slides ansehen',
    summary: 'Zusammenfassung',
    visualStyle: 'Bildsprache',
    remakePrompt: 'Nachbau-Prompt',
  },
  status: {
    ready: 'bereit',
    resume: 'vorhanden – wird fortgesetzt',
    waiting: 'wartet',
    done: 'fertig',
    needsAi: 'fertig – KI-Anfragen liegen bereit',
    cancelled: 'abgebrochen',
    urlEmpty: 'URL fehlt',
    urlInvalid: 'URL ungültig',
    urlScheme: 'nur http und https',
    urlCredentials: 'URL enthält ein Passwort',
    urlTooLong: 'URL ist zu lang',
    fileMissing: 'Datei fehlt',
    nameEmpty: 'Targetname fehlt',
    nameInvalid: 'Targetname ist kein Ordnername',
    nameDuplicate: 'Targetname doppelt',
    targetExists: 'Ordner existiert und gehört nicht dazu',
    targetManifest: 'Ordner nicht lesbar',
    targetDirMissing: 'Zielordner fehlt',
  },
  failedAt: (stage: string, why: string) => `${stage}: ${why}`,
};
