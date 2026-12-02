import type { Translation } from '../i18n/i18n';
import type { AppErrorTexts } from './app-error-texts';

export const APP_ERROR_TEXTS_DE: Translation<AppErrorTexts> = {
  not_found: 'Die Datei oder der Ordner existiert nicht.',
  permission_denied: 'Der Zugriff wurde verweigert.',
  io: 'Lesen oder Schreiben ist fehlgeschlagen.',
  internal: 'In der App ist etwas schiefgegangen.',
  invalid_url: 'Das ist keine Web-Adresse, die die App laden kann (nur http und https).',
  invalid_target_name: 'Der Targetname ist kein gültiger Ordnername.',
  duplicate_target_name: 'Dieser Targetname kommt zweimal vor.',
  target_exists:
    'Ein Ordner mit diesem Namen existiert und gehört nicht zu diesem Video. Er bleibt unberührt.',
  target_dir_missing: 'Der Zielordner existiert nicht.',
  tool_missing: 'Ein benötigtes Programm wurde nicht gefunden.',
  too_many: 'Zu viel auf einmal.',
  job_busy: 'Ein anderer Lauf ist noch nicht beendet.',
  cancelled: 'Abgebrochen.',
  download_failed: 'Das Video konnte nicht geladen werden.',
  sign_in_required:
    'Die Seite verlangt eine Anmeldung. Unter „Cookies aus Browser“ den eigenen Browser wählen und neu starten.',
  cookies_unreadable:
    'yt-dlp konnte die Cookies des Browsers nicht lesen. Ist er installiert – und darf diese App die Daten anderer Apps lesen (macOS: Festplattenvollzugriff)?',
  subtitles_failed: 'Die Untertitel konnten nicht geladen oder gelesen werden.',
  transcribe_failed: 'Die Spracherkennung auf diesem Rechner hat nicht funktioniert.',
  slides_failed: 'Die Slides konnten nicht erzeugt werden.',
  manifest_invalid:
    'Die Datei keyframe-notes.json im Ordner ist nicht lesbar. Es wurde nichts verändert.',
  manifest_newer: 'Der Ordner wurde von einer neueren Version der App geschrieben.',
  invalid_settings: 'Die Einstellungen sind nicht gültig.',
  keychain_unavailable: 'Der Schlüsselbund des Systems ist nicht benutzbar.',
  ai_key_missing: 'Für den KI-Anbieter ist kein API-Schlüssel hinterlegt.',
  ai_failed: 'Der KI-Anbieter hat keine brauchbare Antwort geliefert.',
  ai_refused: 'Die KI hat die Anfrage abgelehnt.',
  ai_truncated: 'Die Antwort der KI wurde abgeschnitten.',
  ai_too_large: 'Der Sprechtext ist zu lang für eine Anfrage.',
  ai_unsafe_cli:
    'Die Claude-CLI bietet Werkzeuge an, obwohl sie ohne gestartet wurde. Sie wurde nicht benutzt.',
  no_backend: 'Das Desktop-Backend ist nicht erreichbar (im Browser geöffnet?).',
  unknown: 'Ein unbekannter Fehler ist aufgetreten.',
};
