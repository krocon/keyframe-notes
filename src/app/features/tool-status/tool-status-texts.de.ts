import type { Translation } from '../../core/i18n/i18n';
import type { ToolStatusTexts } from './tool-status-texts';

export const TOOL_STATUS_TEXTS_DE: Translation<ToolStatusTexts> = {
  heading: 'Externe Werkzeuge',
  details: 'Details',
  less: 'Weniger',
  searchAgain: 'Erneut suchen',
  searching: 'Suche yt-dlp, ffmpeg und eine JavaScript-Laufzeit …',
  names: {
    ytDlp: 'yt-dlp',
    ffmpeg: 'ffmpeg',
    jsRuntime: 'JavaScript-Laufzeit',
    whisper: 'whisper-cli',
  },
  optionalMissing: 'nicht gefunden – optional, nur für Videos ohne Untertitel',
  missing: 'nicht gefunden',
  missingConfigured: 'am Pfad aus den Einstellungen nicht gefunden',
  failed: 'gefunden, antwortet aber nicht',
  tooOld: (version: string) => `${version} ist zu alt`,
  outdated:
    'Dieses yt-dlp ist älter als 90 Tage. Webseiten ändern sich, eine Aktualisierung ist ratsam.',
  cannotStart: (names: string) => `Ohne diese Programme kann nichts starten: ${names}.`,
  searchedIn: 'Gesucht wurde in diesen Ordnern:',
  install:
    'Keyframe Notes lädt und aktualisiert diese Programme nie. Bitte selbst installieren, dann „Erneut suchen“ wählen. Auf macOS mit Homebrew:',
  whisperInstall:
    'whisper-cli (whisper.cpp) ist nur für Videos ohne Untertitel nötig. Keyframe Notes installiert auch das nicht; woher die nötige Modelldatei kommt, steht in den Einstellungen. Auf macOS mit Homebrew:',
};
