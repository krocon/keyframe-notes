import { DropInput, NamedLink } from '../../core/jobs/jobs.models';

/**
 * What a drag from a browser carries, read for Rust (design 007). Everything in a drag is
 * text from some web page: it is bounded here, judged in Rust (`urls::parse_dropped`), and
 * its markup never touches the document of the window – it is parsed into a document of its
 * own, in which nothing loads and nothing runs (measured in WebKit: design 007, M2).
 */

/** What a drag shows of itself: a `DataTransfer` in the window, a plain object in a test. */
export interface DragData {
  readonly types: readonly string[];
  getData(type: string): string;
}

/**
 * Characters of `text/uri-list` and of `text/plain` that are looked at. The limits here are
 * in UTF-16 units, Rust's (`urls::MAX_DROP_BYTES`, 256 KiB) in bytes: a unit weighs at most
 * three bytes, so two texts and the pairs (`MAX_NAMED_CHARS`) always stay below it.
 */
export const MAX_DROP_TEXT = 32 * 1024;
/** Markup beyond this is not parsed at all. */
export const MAX_DROP_HTML = 128 * 1024;
/** Rust `urls::MAX_NAMED`. */
export const MAX_NAMED = 50;
/** Characters of all pairs of address and title together. */
export const MAX_NAMED_CHARS = 16 * 1024;
export const MAX_TITLE = 500;
/** Rust `urls::MAX_URL_BYTES`: a longer address is none. */
const MAX_HREF = 2048;

/**
 * The drag may hold a link – all that can be known while it hovers (a drag shows its types,
 * not its data, before the drop). A file from the Finder and a piece of text do not.
 */
export function looksLikeLink(data: Pick<DragData, 'types'>): boolean {
  return data.types.includes('text/uri-list') || data.types.includes('text/x-moz-url');
}

/** The drag carries files (from the Finder, or a picture of a web page). */
export function hasFiles(data: Pick<DragData, 'types'>): boolean {
  return data.types.includes('Files');
}

function get(data: DragData, type: string): string {
  if (!data.types.includes(type)) {
    return '';
  }
  try {
    const value: unknown = data.getData(type);
    return typeof value === 'string' ? wellFormed(value) : '';
  } catch {
    return '';
  }
}

/**
 * Half a character (a surrogate without its partner) becomes U+FFFD: JSON carries it as an
 * escape that Rust's reader refuses – the whole drop would fail on it.
 */
function wellFormed(text: string): string {
  if (!/[\uD800-\uDFFF]/.test(text)) {
    return text;
  }
  let out = '';
  // a string is walked by code points; a lone surrogate comes as a "character" of its own
  for (const c of text) {
    out += c.length === 1 && c >= '\uD800' && c <= '\uDFFF' ? '\uFFFD' : c;
  }
  return out;
}

/** At most `max` units, never ending inside a character. */
function cut(text: string, max: number): string {
  if (text.length <= max) {
    return text;
  }
  const last = text.charCodeAt(max - 1);
  return text.slice(0, last >= 0xd800 && last <= 0xdbff ? max - 1 : max);
}

/** At most `max` characters, and only whole lines – half a URL would be another URL. */
function wholeLines(text: string, max: number): string {
  if (text.length <= max) {
    return text;
  }
  const end = text.lastIndexOf('\n', max);
  return end < 0 ? '' : text.slice(0, end);
}

/** Firefox: the address, below it its title, and so on. */
function* fromMozUrl(text: string): Generator<NamedLink> {
  const lines = wholeLines(text, MAX_DROP_TEXT).split(/\r?\n/);
  for (let i = 0; i + 1 < lines.length; i += 2) {
    yield { url: lines[i], title: lines[i + 1] };
  }
}

/**
 * The anchors of the markup, each with every guess it holds for a title, the best first:
 * its text, its `title`, its `aria-label`, the `alt` of a picture in it. Which guess holds
 * up is for Rust to say.
 */
function* fromHtml(html: string): Generator<NamedLink> {
  if (html === '' || html.length > MAX_DROP_HTML || typeof DOMParser === 'undefined') {
    return;
  }
  let doc: Document;
  try {
    doc = new DOMParser().parseFromString(html, 'text/html');
  } catch {
    return;
  }
  for (const a of doc.querySelectorAll('a[href]')) {
    const url = a.getAttribute('href') ?? '';
    for (const title of [
      a.textContent,
      a.getAttribute('title'),
      a.getAttribute('aria-label'),
      a.querySelector('img[alt]')?.getAttribute('alt'),
    ]) {
      yield { url, title: title ?? '' };
    }
  }
}

/** Reads a drag – only inside its `drop` event, a drag keeps its data to itself before. */
export function readDrop(data: DragData): DropInput {
  const named: NamedLink[] = [];
  const seen = new Set<string>();
  let chars = 0;
  const pairs = [
    () => fromMozUrl(get(data, 'text/x-moz-url')),
    () => fromHtml(get(data, 'text/html')),
  ];
  const uriList = wholeLines(get(data, 'text/uri-list'), MAX_DROP_TEXT);
  const plain = wholeLines(get(data, 'text/plain'), MAX_DROP_TEXT);
  outer: for (const source of pairs) {
    for (const pair of source()) {
      const url = wellFormed(pair.url).trim();
      const title = cut(wellFormed(pair.title).trim(), MAX_TITLE);
      const key = `${url}\n${title}`;
      if (url === '' || url.length > MAX_HREF || title === '' || seen.has(key)) {
        continue;
      }
      if (chars + url.length + title.length > MAX_NAMED_CHARS) {
        break outer;
      }
      seen.add(key);
      chars += url.length + title.length;
      named.push({ url, title });
      if (named.length === MAX_NAMED) {
        break outer;
      }
    }
  }
  return { uriList, plain, named };
}
