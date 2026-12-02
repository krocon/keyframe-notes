import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../../core/i18n/i18n';
import { fillInput, markStatus } from './video-table';
import { VideoTableRow } from './video-table-model';

const ROW: VideoTableRow = {
  id: 'r7',
  n: 2,
  url: 'https://www.youtube.com/watch?v=a',
  file: false,
  targetName: 'talk',
  duration: '',
  title: '',
  status: 'ready',
  detail: '',
  kind: 'ready',
  percent: null,
};

describe('fillInput', () => {
  afterEach(() => {
    document.body.replaceChildren();
    setLanguage('en');
  });

  function input(): HTMLInputElement {
    const el = document.createElement('input');
    document.body.appendChild(el);
    return el;
  }

  it('fills a new input: text, row, field and what a screen reader hears', () => {
    const el = input();
    fillInput(el, ROW, 'url', false);
    expect(el.value).toBe('https://www.youtube.com/watch?v=a');
    expect(el.dataset['row']).toBe('r7');
    expect(el.dataset['field']).toBe('url');
    expect(el.getAttribute('aria-label')).toBe('URL or file of row 2');
    expect(el.readOnly).toBe(false);
    expect(el.hasAttribute('title')).toBe(false);
    const name = input();
    fillInput(name, ROW, 'targetName', true);
    expect(name.value).toBe('talk');
    expect(name.readOnly).toBe(true); // a job runs
  });

  it('leaves the text and the caret of the input that is typed in alone', () => {
    const el = input();
    fillInput(el, ROW, 'targetName', false);
    el.focus();
    el.setSelectionRange(2, 2);
    let written = 0;
    const proto = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!;
    Object.defineProperty(el, 'value', {
      configurable: true,
      get: () => proto.get!.call(el),
      set: (v) => {
        written++;
        proto.set!.call(el, v);
      },
    });
    // the row says what the input shows already: nothing is written
    fillInput(el, { ...ROW, status: 'checked' }, 'targetName', false);
    expect(written).toBe(0);
    expect([el.selectionStart, el.selectionEnd]).toEqual([2, 2]);
    expect(document.activeElement).toBe(el);
  });

  it('takes a text that came from elsewhere and keeps the caret where it was', () => {
    const el = input();
    fillInput(el, ROW, 'targetName', false);
    el.focus();
    el.setSelectionRange(1, 3);
    fillInput(el, { ...ROW, targetName: 'a-suggested-name' }, 'targetName', false);
    expect(el.value).toBe('a-suggested-name');
    expect([el.selectionStart, el.selectionEnd]).toEqual([1, 3]);
  });

  it('shows the title of the video as tooltip of its address – and forgets it with the address', () => {
    const el = input();
    fillInput(el, { ...ROW, title: 'A talk' }, 'url', false);
    expect(el.title).toBe('A talk');
    fillInput(el, { ...ROW, url: 'https://www.youtube.com/watch?v=b' }, 'url', false);
    expect(el.hasAttribute('title')).toBe(false);
    // the name of the folder has no tooltip
    fillInput(el, { ...ROW, title: 'A talk' }, 'targetName', false);
    expect(el.hasAttribute('title')).toBe(false);
  });

  it('shows a picked file as a path to look at, never to type over', () => {
    const el = input();
    const file = { ...ROW, url: '/Users/ü/Movies/talk.mp4', file: true, title: 'ignored' };
    fillInput(el, file, 'url', false);
    expect(el.readOnly).toBe(true);
    expect(el.title).toBe('/Users/ü/Movies/talk.mp4');
    expect(el.classList.contains('kn-input-file')).toBe(true);
    // its name can be typed
    const name = input();
    fillInput(name, file, 'targetName', false);
    expect(name.readOnly).toBe(false);
    expect(name.classList.contains('kn-input-file')).toBe(false);
  });
});

describe('markStatus', () => {
  it('shows what the program said as a tooltip of a failure – and takes it away again', () => {
    const cell = document.createElement('div');
    const said = 'ERROR: [youtube] abc: Sign in to confirm you’re not a bot.';
    markStatus(cell, { ...ROW, kind: 'error', status: 'Looking up: …', detail: said });
    expect(cell.title).toBe(said);
    expect(cell.classList.contains('kn-status-error')).toBe(true);
    // the same cell, the next run: nothing of the failure stays
    markStatus(cell, { ...ROW, kind: 'running', status: 'Looking up' });
    expect(cell.hasAttribute('title')).toBe(false);
    expect(cell.classList.contains('kn-status-error')).toBe(false);
    expect(cell.classList.contains('kn-status-running')).toBe(true);
  });
});
