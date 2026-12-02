import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../../core/i18n/i18n';
import { RowCheck } from '../../core/jobs/jobs.models';
import {
  applyEvent,
  checkFits,
  clock,
  counts,
  isBlank,
  newRow,
  rowPercent,
  rowStatus,
  startable,
  toInput,
  VideoRow,
} from './videos-logic';

function check(over: Partial<RowCheck> = {}): RowCheck {
  return {
    id: 'r1',
    url: 'https://a.example/',
    kind: 'url',
    urlReason: null,
    targetReason: null,
    targetState: 'new',
    ok: true,
    ...over,
  };
}

const row = (over: Partial<VideoRow> = {}): VideoRow => ({
  ...newRow('r1', 'https://a.example', 'name'),
  ...over,
});

describe('videos-logic', () => {
  afterEach(() => setLanguage('en'));

  it('tells blank, ready and invalid rows apart', () => {
    expect(rowStatus(newRow('r1'))).toEqual({ kind: 'blank', text: '' });
    expect(isBlank(newRow('r1', '  ', ''))).toBe(true);
    expect(rowStatus(row())).toEqual({ kind: 'blank', text: '' });
    expect(rowStatus(row({ check: check() }))).toEqual({ kind: 'ready', text: 'ready' });
    expect(rowStatus(row({ check: check({ targetState: 'resume' }) })).text).toBe(
      'exists – will go on',
    );
    const invalid = (over: Partial<RowCheck>) =>
      rowStatus(row({ check: check({ ok: false, ...over }) }));
    expect(invalid({ urlReason: 'scheme' })).toEqual({
      kind: 'invalid',
      text: 'only http and https',
    });
    expect(invalid({ urlReason: 'invalid' }).text).toBe('URL is invalid');
    expect(invalid({ urlReason: 'empty' }).text).toBe('URL is missing');
    expect(invalid({ targetReason: { name: 'empty' } }).text).toBe('target name is missing');
    expect(invalid({ targetReason: { name: 'character' } }).text).toBe(
      'target name is not a folder name',
    );
    expect(invalid({ targetReason: 'duplicate' }).text).toBe('target name is used twice');
    expect(invalid({ targetReason: 'exists', targetState: 'foreign' }).text).toBe(
      'folder exists and is not ours',
    );
    expect(invalid({ targetReason: 'dirMissing' }).text).toBe('target folder is missing');
    // the URL is named first
    expect(invalid({ urlReason: 'invalid', targetReason: 'duplicate' }).text).toBe(
      'URL is invalid',
    );
    setLanguage('de');
    expect(invalid({ urlReason: 'invalid' }).text).toBe('URL ungültig');
  });

  it('follows a job through its events', () => {
    let r = row({ check: check(), inJob: true });
    expect(rowStatus(r)).toEqual({ kind: 'waiting', text: 'waiting' });
    r = applyEvent(r, {
      type: 'row',
      rowId: 'r1',
      stage: 'probe',
      state: 'running',
      title: 'Titel',
      durationSeconds: 1468,
    });
    expect(r.title).toBe('Titel');
    expect(rowStatus(r)).toEqual({ kind: 'running', text: 'Looking up' });
    expect(rowPercent(r)).toBe(-1);
    r = applyEvent(r, { type: 'row', rowId: 'r1', stage: 'probe', state: 'done' });
    r = applyEvent(r, {
      type: 'row',
      rowId: 'r1',
      stage: 'download',
      state: 'running',
      progress: { fraction: 0.617 },
    });
    expect(rowStatus(r).text).toBe('Download');
    expect(rowPercent(r)).toBe(62);
    r = applyEvent(r, { type: 'row', rowId: 'r1', stage: 'download', state: 'running' });
    expect(rowPercent(r)).toBe(62);
    r = applyEvent(r, { type: 'row', rowId: 'r1', stage: 'download', state: 'done' });
    expect(rowPercent(r)).toBeNull();
    for (const stage of ['transcript', 'slides', 'notes'] as const) {
      r = applyEvent(r, { type: 'row', rowId: 'r1', stage, state: 'done' });
    }
    r = applyEvent(r, { type: 'row', rowId: 'r1', stage: 'summary', state: 'needsAi' });
    r = applyEvent(r, { type: 'row', rowId: 'r1', stage: 'remakePrompt', state: 'needsAi' });
    expect(rowStatus({ ...r, inJob: false })).toEqual({
      kind: 'needsAi',
      text: 'done – AI requests are ready',
    });
    const done = {
      ...r,
      inJob: false,
      stages: { ...r.stages, summary: 'done', remakePrompt: 'done' },
    } as VideoRow;
    expect(rowStatus(done)).toEqual({ kind: 'done', text: 'done' });
    // the texts are written, but the request about the pictures still waits for an AI
    const pictures = { ...done, stages: { ...done.stages, visualStyle: 'needsAi' } } as VideoRow;
    expect(rowStatus(pictures).kind).toBe('needsAi');
    expect(clock(r.durationSeconds)).toBe('24:28');
  });

  it('keeps the first error of a run and says where it happened', () => {
    let r = row({ check: check(), inJob: true });
    r = applyEvent(r, {
      type: 'row',
      rowId: 'r1',
      stage: 'download',
      state: 'failed',
      error: { code: 'download_failed', message: 'ERROR: x', path: null },
    });
    r = applyEvent(r, {
      type: 'row',
      rowId: 'r1',
      stage: 'summary',
      state: 'failed',
      error: { code: 'ai_failed', message: 'y', path: null },
    });
    expect(rowStatus(r)).toEqual({
      kind: 'error',
      text: 'Download: The video could not be loaded.',
      detail: 'ERROR: x',
    });
    // a sign-in wall says what helps; what yt-dlp said stays one hover away
    const wall = applyEvent(row({ check: check(), inJob: true }), {
      type: 'row',
      rowId: 'r1',
      stage: 'probe',
      state: 'failed',
      error: { code: 'sign_in_required', message: 'ERROR: Sign in to confirm', path: null },
    });
    expect(rowStatus(wall)).toEqual({
      kind: 'error',
      text:
        'Looking up: The site asks for a sign-in. Choose your browser under ' +
        '"Cookies from browser" and start again.',
      detail: 'ERROR: Sign in to confirm',
    });
    // nothing technical to add: no tooltip
    const bare = applyEvent(row({ check: check(), inJob: true }), {
      type: 'row',
      rowId: 'r1',
      stage: 'probe',
      state: 'failed',
      error: { code: 'download_failed', message: ' ', path: null },
    });
    expect(rowStatus(bare).detail).toBeUndefined();
    expect(rowStatus(row({ cancelled: true })).kind).toBe('cancelled');
  });

  it('takes a proposed name only for a row without one', () => {
    const e = {
      type: 'row',
      rowId: 'r1',
      stage: 'probe',
      state: 'done',
      suggestedName: 'neu',
    } as const;
    expect(applyEvent(row({ targetName: '', check: check() }), e).targetName).toBe('neu');
    expect(applyEvent(row({ targetName: '', check: check() }), e).check).toBeNull();
    expect(applyEvent(row({ targetName: 'meins' }), e).targetName).toBe('meins');
  });

  it('counts and picks what a start would run', () => {
    const rows = [
      row({ id: 'a', check: check() }),
      row({ id: 'b', check: check({ ok: false, urlReason: 'invalid' }) }),
      row({ id: 'c' }),
      newRow('d'),
    ];
    expect(counts(rows)).toEqual({ videos: 3, invalid: 1 });
    expect(startable(rows).map((r) => r.id)).toEqual(['a']);
    expect(toInput(row({ url: '  https://a.example  ' }))).toEqual({
      id: 'r1',
      url: 'https://a.example',
      targetName: 'name',
    });
    expect(checkFits(row(), { id: 'r1', url: 'https://a.example', targetName: 'name' })).toBe(true);
    expect(checkFits(row(), { id: 'r1', url: 'https://a.example', targetName: 'anders' })).toBe(
      false,
    );
  });

  it('formats durations', () => {
    expect(clock(0)).toBe('00:00');
    expect(clock(4025.9)).toBe('1:07:05');
    expect(clock(null)).toBe('');
    expect(clock(Number.NaN)).toBe('');
  });
});
