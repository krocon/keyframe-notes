import { describe, expect, it } from 'vitest';
import { fold, hitCount, matches, searchSettings, SECTION_IDS, SECTIONS } from './settings-logic';

describe('settings-logic', () => {
  it('folds case and diacritics', () => {
    expect(fold('Größe ÄÖÜ é')).toBe('grosse aou e');
    expect(matches('SCHLUSSEL api', 'API-Schlüssel')).toBe(true);
    expect(matches('api nope', 'API-Schlüssel')).toBe(false);
  });

  it('has every tab once and no row twice', () => {
    expect(SECTIONS.map((s) => s.id)).toEqual([...SECTION_IDS]);
    const rows = SECTIONS.flatMap((s) => s.rows);
    expect(new Set(rows).size).toBe(rows.length);
  });

  it('finds nothing for an empty query', () => {
    expect(searchSettings('')).toEqual([]);
    expect(searchSettings('   ')).toEqual([]);
  });

  it('finds a row by its label, its help or a value to choose', () => {
    expect(searchSettings('api key')).toEqual([{ id: 'ai', rows: ['key'] }]);
    expect(searchSettings('keychain')).toEqual([{ id: 'ai', rows: ['key'] }]);
    expect(searchSettings('claude cli')).toEqual([{ id: 'ai', rows: ['provider'] }]);
    expect(searchSettings('homebrew')).toEqual([{ id: 'whisper', rows: ['whisperInstall'] }]);
    expect(searchSettings('ggml-small')).toEqual([{ id: 'whisper', rows: ['whisperModel'] }]);
    expect(searchSettings('markdown')).toEqual([{ id: 'rules', rows: ['rules'] }]);
  });

  it('finds rows in several sections and counts them', () => {
    const hits = searchSettings('language');
    expect(hits).toEqual([
      { id: 'general', rows: ['uiLanguage'] },
      { id: 'whisper', rows: ['whisperModel'] },
      { id: 'ai', rows: ['aiLanguage'] },
    ]);
    expect(hitCount(hits)).toBe(3);
  });

  it('finds a whole section by its name', () => {
    expect(searchSettings('whisper')).toEqual([SECTIONS[2]]);
    expect(searchSettings('slides')[0]).toEqual(SECTIONS[3]);
    expect(searchSettings('xyzzy')).toEqual([]);
  });
});
