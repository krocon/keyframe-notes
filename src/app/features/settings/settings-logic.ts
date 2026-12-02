// The search (`fold`, `matches`, hits grouped by section) follows Files and Folders
// (`src/app/features/settings/settings-logic.ts`, same author, MIT); here a section is a
// list of rows of the dialog instead of keys of a schema.
import { INSTALL_HINTS } from '../../core/tools/install-hints';
import { SETTINGS_TEXTS } from './settings-texts';

/** The tabs of the settings dialog, in their order. */
export const SECTION_IDS = ['general', 'tools', 'whisper', 'slides', 'ai', 'rules'] as const;
export type SectionId = (typeof SECTION_IDS)[number];

/** One row of the dialog: a control with its label and help, or a line of help alone. */
export type RowKey =
  | 'uiLanguage'
  | 'maxHeight'
  | 'toolsHint'
  | 'ytDlpPath'
  | 'ffmpegPath'
  | 'jsRuntimePath'
  | 'whisperHint'
  | 'whisperInstall'
  | 'whisperPath'
  | 'whisperModels'
  | 'whisperModel'
  | 'changeThreshold'
  | 'minDwellSeconds'
  | 'sameThreshold'
  | 'maxSlides'
  | 'mergeGrowing'
  | 'provider'
  | 'model'
  | 'aiLanguage'
  | 'images'
  | 'fallbacks'
  | 'key'
  | 'rules';

export interface Section {
  readonly id: SectionId;
  readonly rows: readonly RowKey[];
}

export const SECTIONS: readonly Section[] = [
  { id: 'general', rows: ['uiLanguage', 'maxHeight'] },
  { id: 'tools', rows: ['toolsHint', 'ytDlpPath', 'ffmpegPath', 'jsRuntimePath'] },
  {
    id: 'whisper',
    rows: ['whisperHint', 'whisperInstall', 'whisperPath', 'whisperModels', 'whisperModel'],
  },
  {
    id: 'slides',
    rows: ['changeThreshold', 'minDwellSeconds', 'sameThreshold', 'maxSlides', 'mergeGrowing'],
  },
  { id: 'ai', rows: ['provider', 'model', 'aiLanguage', 'images', 'fallbacks', 'key'] },
  { id: 'rules', rows: ['rules'] },
];

/** Lower case without diacritics (`Größe` → `grosse`, `ä` → `a`). */
export function fold(text: string): string {
  return text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').replace(/ß/g, 'ss');
}

/** Every word of the query occurs in the text (diacritics and case ignored). */
export function matches(query: string, text: string): boolean {
  const words = fold(query).split(/\s+/).filter(Boolean);
  const hay = fold(text);
  return words.every((w) => hay.includes(w));
}

/** What the search reads of a row, in the current language: label, help, values to choose. */
export function rowText(key: RowKey): string {
  const t = SETTINGS_TEXTS;
  const h = INSTALL_HINTS;
  switch (key) {
    case 'uiLanguage':
      return [t.uiLanguage, ...Object.values(t.uiLanguages)].join(' ');
    case 'whisperInstall':
      return `${t.whisperInstall} ${h.whisperMac}`;
    case 'whisperModels':
      return `${t.whisperModels} ${h.whisperModelsUrl}`;
    case 'whisperModel':
      return [
        t.whisperModel,
        t.whisperChoose,
        t.whisperRemove,
        t.whisperModelHint(h.whisperModel, h.whisperSmallModel),
      ].join(' ');
    case 'maxSlides':
      return t.maxSlides;
    case 'provider':
      return [t.provider, ...Object.values(t.providers)].join(' ');
    case 'aiLanguage':
      return [t.aiLanguage, ...Object.values(t.aiLanguages)].join(' ');
    case 'key':
      return [t.key, t.keyStored, t.keyMissing, t.keyPlaceholder, t.keyDelete].join(' ');
    case 'rules':
      return `${t.rules} ${t.rulesHint}`;
    default:
      return t[key];
  }
}

/** The name of a section as the search reads it: the tab, and what a program is called. */
function sectionText(id: SectionId): string {
  const name = SETTINGS_TEXTS.tabs[id];
  return id === 'whisper' ? `${name} whisper whisper.cpp` : name;
}

export interface SearchHit {
  readonly id: SectionId;
  readonly rows: readonly RowKey[];
}

/**
 * The rows a query finds, grouped by section. A query that names the section finds all of
 * its rows. An empty query finds nothing – the dialog then shows everything.
 */
export function searchSettings(query: string): SearchHit[] {
  if (!query.trim()) {
    return [];
  }
  const out: SearchHit[] = [];
  for (const s of SECTIONS) {
    const rows = matches(query, sectionText(s.id))
      ? s.rows
      : s.rows.filter((r) => matches(query, rowText(r)));
    if (rows.length > 0) {
      out.push({ id: s.id, rows });
    }
  }
  return out;
}

export function hitCount(hits: readonly SearchHit[]): number {
  return hits.reduce((n, h) => n + h.rows.length, 0);
}
