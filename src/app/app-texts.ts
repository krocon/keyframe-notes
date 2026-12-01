import { translatable } from './core/i18n/i18n';
import { APP_TEXTS_DE } from './app-texts.de';

const EN = {
  /** The product name – the same in every language. */
  title: 'Keyframe Notes',
};

export type AppTexts = typeof EN;
export const APP_TEXTS = translatable('app', EN, { de: APP_TEXTS_DE });
