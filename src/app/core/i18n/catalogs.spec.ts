import { afterEach, describe, expect, it } from 'vitest';
import { CATALOGS, setLanguage } from './i18n';
import '../../app-texts';
import '../error/app-error-texts';
import '../../features/result/result-texts';
import '../../features/settings/settings-texts';
import '../../features/tool-status/tool-status-texts';
import '../../features/videos/videos-texts';
import '../../shared/copy-line/copy-line-texts';

/**
 * Every catalog (`*-texts.ts`) must be imported above – a new one is added here, so its
 * German part is checked. Taken from Files and Folders (design 015).
 */
const CATALOG_COUNT = 7;

/** Same in both languages on purpose (names, symbols, technical terms). */
const SAME = new Set([
  'Keyframe Notes',
  'yt-dlp',
  'ffmpeg',
  'whisper-cli',
  'Videos',
  'Start',
  'URL',
  'Download',
  'Slides',
  '#',
  'Details',
]);

const SAMPLE_ARGS: unknown[] = [2, 'x', 3, 4];

function walk(path: string, en: unknown, de: unknown, problems: string[], same: string[]): void {
  if (typeof en === 'string') {
    if (typeof de !== 'string' || (de.trim() === '' && en.trim() !== '')) {
      problems.push(`${path}: missing or empty`);
    } else if (de === en && !SAME.has(en) && /[a-z]{3}/i.test(en)) {
      same.push(`${path}: "${en}"`);
    }
  } else if (typeof en === 'function') {
    if (typeof de !== 'function') {
      problems.push(`${path}: not a function`);
      return;
    }
    if (de.length !== (en as (...a: unknown[]) => unknown).length) {
      problems.push(`${path}: ${de.length} instead of ${en.length} parameters`);
    }
    let a: unknown;
    let b: unknown;
    try {
      a = (en as (...x: unknown[]) => unknown)(...SAMPLE_ARGS);
      b = (de as (...x: unknown[]) => unknown)(...SAMPLE_ARGS);
    } catch {
      return; // the sample arguments do not fit this function's types
    }
    if (typeof a === 'string' && (typeof b !== 'string' || b === '')) {
      problems.push(`${path}(): no text`);
    }
  } else if (en && typeof en === 'object') {
    if (!de || typeof de !== 'object') {
      problems.push(`${path}: missing object`);
      return;
    }
    const ek = Object.keys(en).sort();
    const dk = Object.keys(de).sort();
    for (const k of ek) {
      walk(
        `${path}.${k}`,
        (en as Record<string, unknown>)[k],
        (de as Record<string, unknown>)[k],
        problems,
        same,
      );
    }
    for (const k of dk.filter((k) => !ek.includes(k))) {
      problems.push(`${path}.${k}: only in German`);
    }
  }
}

describe('translation catalogs', () => {
  afterEach(() => setLanguage('en'));

  it('registers all catalogs', () => {
    const names = [...CATALOGS.keys()].filter((n) => !n.startsWith('test.'));
    expect(names.length).toBe(CATALOG_COUNT);
  });

  it('German has every key of English, with the same signatures, and translates the texts', () => {
    const problems: string[] = [];
    const same: string[] = [];
    for (const [name, { en, tr }] of CATALOGS) {
      if (name.startsWith('test.')) continue;
      walk(name, en, tr['de'], problems, same);
    }
    expect(problems).toEqual([]);
    expect(same).toEqual([]);
  });
});
