import type { Translation } from '../i18n/i18n';
import type { AppErrorTexts } from './app-error-texts';

export const APP_ERROR_TEXTS_DE: Translation<AppErrorTexts> = {
  not_found: 'Die Datei oder der Ordner existiert nicht.',
  permission_denied: 'Der Zugriff wurde verweigert.',
  io: 'Lesen oder Schreiben ist fehlgeschlagen.',
  internal: 'In der App ist etwas schiefgegangen.',
  no_backend: 'Das Desktop-Backend ist nicht erreichbar (im Browser geöffnet?).',
  unknown: 'Ein unbekannter Fehler ist aufgetreten.',
};
