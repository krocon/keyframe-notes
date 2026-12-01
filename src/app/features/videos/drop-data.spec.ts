import { describe, expect, it } from 'vitest';
import {
  DragData,
  hasFiles,
  looksLikeLink,
  MAX_DROP_HTML,
  MAX_DROP_TEXT,
  MAX_NAMED,
  MAX_TITLE,
  readDrop,
} from './drop-data';

/** A drag as a browser hands it over. */
function drag(data: Record<string, string>, extra: string[] = []): DragData & { asked: string[] } {
  const asked: string[] = [];
  return {
    types: [...Object.keys(data), ...extra],
    asked,
    getData: (type) => {
      asked.push(type);
      return data[type] ?? '';
    },
  };
}

const URL = 'https://www.youtube.com/watch?v=abc&list=WL&index=1';

describe('readDrop', () => {
  it('reads a link dragged from Safari: the address, and the title from the anchor', () => {
    // measured (design 007, M3): the title is the text of the anchor and its `title`
    const html =
      `<a class="yt-simple-endpoint" id="video-title" href="${URL.replaceAll('&', '&amp;')}" ` +
      `title="Unser Haus in 3D" style="font-size: medium;">Unser Haus in 3D</a>`;
    expect(readDrop(drag({ 'text/uri-list': URL, 'text/html': html, 'text/plain': URL }))).toEqual({
      uriList: URL,
      plain: URL,
      // the text and the `title` say the same: one pair
      named: [{ url: URL, title: 'Unser Haus in 3D' }],
    });
  });

  it('reads a drag from the address bar: the address and nothing to guess from', () => {
    expect(readDrop(drag({ 'text/plain': URL, 'text/uri-list': URL }))).toEqual({
      uriList: URL,
      plain: URL,
      named: [],
    });
  });

  it('asks only for the types the drag has', () => {
    const d = drag({ 'text/plain': 'x' });
    expect(readDrop(d)).toEqual({ uriList: '', plain: 'x', named: [] });
    expect(d.asked).toEqual(['text/plain']);
    expect(readDrop(drag({}))).toEqual({ uriList: '', plain: '', named: [] });
  });

  it('reads the pairs of Firefox before anything from the markup', () => {
    const d = drag({
      'text/x-moz-url': `${URL}\r\nTitel aus Firefox\nhttps://b.example/\nZweiter\nhttps://c.example/`,
      'text/html': `<a href="${URL}">Titel aus dem Anker</a>`,
      'text/uri-list': URL,
    });
    expect(readDrop(d).named).toEqual([
      { url: URL, title: 'Titel aus Firefox' },
      { url: 'https://b.example/', title: 'Zweiter' },
      { url: URL, title: 'Titel aus dem Anker' },
    ]);
  });

  it('offers every guess an anchor holds, the text first', () => {
    const html =
      '<div><a href=" https://a.example/1 " title="Aus title" aria-label="Aus aria-label">' +
      '<img src="https://a.example/t.jpg" alt="Aus alt"><span> 12:34 </span></a>' +
      '<a href="/relativ">Relativ</a><a>ohne href</a><a href="">leer</a>' +
      '<a href="https://a.example/2"><img alt="Nur ein Bild"></a></div>';
    expect(readDrop(drag({ 'text/html': html })).named).toEqual([
      { url: 'https://a.example/1', title: '12:34' },
      { url: 'https://a.example/1', title: 'Aus title' },
      { url: 'https://a.example/1', title: 'Aus aria-label' },
      { url: 'https://a.example/1', title: 'Aus alt' },
      // Rust refuses what is no URL – the window does not judge
      { url: '/relativ', title: 'Relativ' },
      { url: 'https://a.example/2', title: 'Nur ein Bild' },
    ]);
  });

  it('runs and loads nothing of hostile markup', () => {
    const w = window as unknown as { knDropHit?: number };
    w.knDropHit = 0;
    const html =
      '<a href="https://a.example/">Titel<img src="https://a.example/x.png" ' +
      'onerror="window.knDropHit++" onload="window.knDropHit++"></a>' +
      '<script>window.knDropHit++</script><svg onload="window.knDropHit++"></svg>' +
      '<iframe src="https://a.example/"></iframe>';
    const before = document.querySelectorAll('*').length;
    expect(readDrop(drag({ 'text/html': html })).named).toEqual([
      { url: 'https://a.example/', title: 'Titel' },
    ]);
    expect(w.knDropHit).toBe(0);
    // nothing of it reached the document of the window
    expect(document.querySelectorAll('*').length).toBe(before);
    expect(document.querySelector('iframe, script[src], img')).toBeNull();
    delete w.knDropHit;
  });

  it('bounds everything before it goes anywhere', () => {
    // a list that is too long loses whole lines, never half a URL
    const line = 'https://a.example/' + 'x'.repeat(982);
    const list = Array.from({ length: 100 }, () => line).join('\n');
    expect(list.length).toBeGreaterThan(MAX_DROP_TEXT);
    const read = readDrop(drag({ 'text/uri-list': list, 'text/plain': list }));
    for (const text of [read.uriList, read.plain]) {
      expect(text.length).toBeLessThanOrEqual(MAX_DROP_TEXT);
      expect(text.split('\n').every((l) => l === line)).toBe(true);
      expect(text.split('\n').length).toBe(32);
    }
    // one endless line is nothing
    expect(
      readDrop(drag({ 'text/uri-list': 'https://a.example/' + 'x'.repeat(MAX_DROP_TEXT) })).uriList,
    ).toBe('');
    // markup beyond the limit is not parsed at all
    const big = `<a href="https://a.example/">Titel</a><!--${'x'.repeat(MAX_DROP_HTML)}-->`;
    expect(readDrop(drag({ 'text/html': big })).named).toEqual([]);
    // many anchors, long titles, long addresses
    const many = Array.from(
      { length: 80 },
      (_, i) => `<a href="https://a.example/${i}">T${i}</a>`,
    ).join('');
    const named = readDrop(drag({ 'text/html': many })).named;
    expect(named).toHaveLength(MAX_NAMED);
    expect(named[49]).toEqual({ url: 'https://a.example/49', title: 'T49' });
    const long = readDrop(
      drag({
        'text/html':
          `<a href="https://a.example/1">${'t'.repeat(5000)}</a>` +
          // an address is never cut – a part of it would be another address
          `<a href="https://a.example/${'y'.repeat(5000)}">Titel</a>`,
      }),
    ).named;
    expect(long).toEqual([{ url: 'https://a.example/1', title: 't'.repeat(MAX_TITLE) }]);
  });

  it('never sends half a character (review 007 #2)', () => {
    // a title cut inside an emoji, a lone surrogate in a text: Rust's JSON reader refuses both
    const wellFormed = (s: string) =>
      !/[\uD800-\uDFFF]/.test(s.replace(/[\uD800-\uDBFF][\uDC00-\uDFFF]/g, ''));
    const title = 'a'.repeat(MAX_TITLE - 1) + '😀 und mehr';
    const read = readDrop(
      drag({
        'text/html': `<a href="https://a.example/">${title}</a>`,
        'text/uri-list': 'https://a.example/\uD83D',
        'text/plain': '\uDE00 https://a.example/ 😀',
        'text/x-moz-url': 'https://b.example/\nTitel \uD83D',
      }),
    );
    expect(read.named.map((n) => n.title)).toEqual(['Titel \uFFFD', 'a'.repeat(MAX_TITLE - 1)]);
    expect(read.uriList).toBe('https://a.example/\uFFFD');
    expect(read.plain).toBe('\uFFFD https://a.example/ 😀');
    for (const text of [read.uriList, read.plain, ...read.named.flatMap((n) => [n.url, n.title])]) {
      expect(wellFormed(text)).toBe(true);
    }
  });

  it('stays below what Rust takes, whatever the characters weigh (review 007 #6)', () => {
    // CJK text: three bytes a character
    const line = '字'.repeat(999);
    const text = Array.from({ length: 80 }, () => line).join('\n');
    const anchors = Array.from(
      { length: 60 },
      (_, i) => `<a href="https://a.example/${i}/${'字'.repeat(600)}">${'題'.repeat(600)}</a>`,
    ).join('');
    const read = readDrop(
      drag({ 'text/uri-list': text, 'text/plain': text, 'text/html': anchors }),
    );
    const bytes = (s: string) => new TextEncoder().encode(s).length;
    const total =
      bytes(read.uriList) +
      bytes(read.plain) +
      read.named.reduce((n, p) => n + bytes(p.url) + bytes(p.title), 0);
    expect(total).toBeLessThanOrEqual(256 * 1024);
    expect(read.named.length).toBeGreaterThan(0);
    // an address longer than Rust reads one is none
    expect(
      readDrop(drag({ 'text/html': `<a href="https://a.example/${'y'.repeat(2100)}">Titel</a>` }))
        .named,
    ).toEqual([]);
  });

  it('survives a drag that throws', () => {
    const broken: DragData = {
      types: ['text/uri-list', 'text/html', 'text/plain'],
      getData: (type) => {
        if (type === 'text/plain') {
          return URL;
        }
        throw new Error('no');
      },
    };
    expect(readDrop(broken)).toEqual({ uriList: '', plain: URL, named: [] });
  });
});

describe('looksLikeLink', () => {
  it('knows by the types alone whether a drag may hold a link', () => {
    expect(looksLikeLink({ types: ['text/uri-list', 'text/html', 'text/plain'] })).toBe(true);
    expect(looksLikeLink({ types: ['text/plain', 'text/uri-list'] })).toBe(true);
    expect(looksLikeLink({ types: ['text/x-moz-url', 'text/plain'] })).toBe(true);
    // a picture of a web page: a file and an address
    expect(looksLikeLink({ types: ['Files', 'text/uri-list'] })).toBe(true);
    expect(looksLikeLink({ types: ['Files'] })).toBe(false);
    expect(looksLikeLink({ types: ['text/plain'] })).toBe(false);
    expect(looksLikeLink({ types: [] })).toBe(false);
  });
});

describe('hasFiles', () => {
  it('knows a drag of files by its types', () => {
    expect(hasFiles({ types: ['Files'] })).toBe(true);
    expect(hasFiles({ types: ['text/uri-list', 'Files'] })).toBe(true);
    expect(hasFiles({ types: ['text/uri-list', 'text/plain'] })).toBe(false);
    expect(hasFiles({ types: [] })).toBe(false);
  });
});
