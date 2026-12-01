import { translatable } from '../i18n/i18n';
import { APP_ERROR_TEXTS_DE } from './app-error-texts.de';

const EN = {
  not_found: 'The file or folder does not exist.',
  permission_denied: 'Access was denied.',
  io: 'Reading or writing failed.',
  internal: 'Something went wrong inside the app.',
  no_backend: 'The desktop backend is not available (opened in a browser?).',
  unknown: 'An unknown error occurred.',
};

export type AppErrorTexts = typeof EN;
export const APP_ERROR_TEXTS = translatable('appError', EN, { de: APP_ERROR_TEXTS_DE });
