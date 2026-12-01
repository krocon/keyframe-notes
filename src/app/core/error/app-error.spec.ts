import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n/i18n';
import { APP_ERROR_CODES, describeAppError, errorText, toAppError } from './app-error';
import { APP_ERROR_TEXTS } from './app-error-texts';

describe('AppError', () => {
  afterEach(() => setLanguage('en'));

  it('keeps what Rust sends and maps unknown codes', () => {
    expect(toAppError({ code: 'not_found', message: 'gone', path: '/x' })).toEqual({
      code: 'not_found',
      message: 'gone',
      path: '/x',
    });
    expect(toAppError({ code: 'made_up', message: 7, path: 3 })).toEqual({
      code: 'unknown',
      message: '[object Object]',
      path: null,
    });
    expect(toAppError(new Error('boom'))).toEqual({ code: 'unknown', message: 'boom', path: null });
    expect(toAppError('text').message).toBe('text');
  });

  it('has a text for every code, in both languages', () => {
    for (const code of APP_ERROR_CODES) {
      expect(APP_ERROR_TEXTS[code], code).toBeTruthy();
    }
    const e = toAppError({ code: 'io', message: 'disk on fire', path: null });
    expect(errorText(e)).toBe('Reading or writing failed. (disk on fire)');
    setLanguage('de');
    expect(describeAppError(e)).toBe('Lesen oder Schreiben ist fehlgeschlagen.');
  });
});
