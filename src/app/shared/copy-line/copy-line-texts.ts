import { translatable } from '../../core/i18n/i18n';
import { COPY_LINE_TEXTS_DE } from './copy-line-texts.de';

const EN = {
  copy: 'Copy',
  copyThis: (text: string) => `Copy: ${text}`,
  copied: 'Copied.',
  refused: 'The clipboard refused. Select the line and copy it yourself.',
};

export type CopyLineTexts = typeof EN;
export const COPY_LINE_TEXTS = translatable('copyLine', EN, { de: COPY_LINE_TEXTS_DE });
