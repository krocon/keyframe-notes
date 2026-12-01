import type { Translation } from '../../core/i18n/i18n';
import type { CopyLineTexts } from './copy-line-texts';

export const COPY_LINE_TEXTS_DE: Translation<CopyLineTexts> = {
  copy: 'Kopieren',
  copyThis: (text: string) => `Kopieren: ${text}`,
  copied: 'Kopiert.',
  refused: 'Die Zwischenablage hat abgelehnt. Bitte die Zeile markieren und selbst kopieren.',
};
