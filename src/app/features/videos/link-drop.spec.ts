import { ComponentFixture, TestBed } from '@angular/core/testing';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { JobsApi } from '../../core/jobs/jobs-api';
import { ClipboardApi } from '../../core/os/clipboard';
import { ResultsApi } from '../../core/results/results-api';
import { SettingsApi } from '../../core/settings/settings-api';
import { DEFAULT_SETTINGS } from '../../core/settings/settings.models';
import { SettingsStore } from '../../core/settings/settings.store';
import { ToolsApi } from '../../core/tools/tools-api';
import { ToolsStore } from '../../core/tools/tools.store';
import { FakeClipboardApi } from '../../../testing/fake-clipboard-api';
import { FakeJobsApi } from '../../../testing/fake-jobs-api';
import { FakeResultsApi } from '../../../testing/fake-results-api';
import { FakeSettingsApi } from '../../../testing/fake-settings-api';
import { FakeToolsApi, report } from '../../../testing/fake-tools-api';
import { LinkDrop } from './link-drop';
import { VideosStore } from './videos.store';

const URL = 'https://www.youtube.com/watch?v=abc';
const LINK = {
  'text/uri-list': URL,
  'text/html': `<a href="${URL}">Ein Vortrag</a>`,
  'text/plain': URL,
};

interface Fired {
  readonly event: Event;
  readonly effect: () => string;
}

/** A drag event as the web view sends it, with what the drag carries. */
function fire(
  type: string,
  target: EventTarget,
  data: Record<string, string> = LINK,
  extra: string[] = [],
): Fired {
  const event = new Event(type, { bubbles: true, cancelable: true });
  const transfer = {
    types: [...Object.keys(data), ...extra],
    getData: (t: string) => data[t] ?? '',
    dropEffect: 'unset',
  };
  Object.defineProperty(event, 'dataTransfer', { value: transfer });
  target.dispatchEvent(event);
  return { event, effect: () => transfer.dropEffect };
}

describe('LinkDrop', () => {
  let jobs: FakeJobsApi;
  let fixture: ComponentFixture<LinkDrop>;
  let store: VideosStore;
  let field: HTMLInputElement;
  /** What an element of the page itself still got to see. */
  let seen: string[];

  const tick = () => new Promise<void>((r) => setTimeout(r));
  const hint = () => (fixture.nativeElement as HTMLElement).querySelector('.hint');
  async function shown(): Promise<Element | null> {
    await fixture.whenStable();
    return hint();
  }

  beforeEach(async () => {
    jobs = new FakeJobsApi();
    const settings = new FakeSettingsApi();
    settings.file = { settings: { ...DEFAULT_SETTINGS, target: { dir: '/target' } }, problems: [] };
    const tools = new FakeToolsApi();
    TestBed.configureTestingModule({
      providers: [
        { provide: JobsApi, useValue: jobs },
        { provide: ClipboardApi, useValue: new FakeClipboardApi() },
        { provide: SettingsApi, useValue: settings },
        { provide: ResultsApi, useValue: new FakeResultsApi() },
        { provide: ToolsApi, useValue: tools },
      ],
    });
    await TestBed.inject(SettingsStore).load();
    const refreshed = TestBed.inject(ToolsStore).refresh();
    tools.calls[0].resolve(report());
    await refreshed;
    store = TestBed.inject(VideosStore);
    fixture = TestBed.createComponent(LinkDrop);
    await fixture.whenStable();
    // something of the page a drop could land in
    field = document.createElement('input');
    document.body.append(field);
    seen = [];
    for (const type of ['dragenter', 'dragover', 'dragleave', 'drop']) {
      field.addEventListener(type, () => seen.push(type));
    }
  });

  afterEach(() => {
    field.remove();
    document.querySelectorAll('dialog').forEach((d) => d.remove());
  });

  it('shows the hint while a drag from outside is over the window', async () => {
    expect(hint()).toBeNull();
    const enter = fire('dragenter', document.body);
    expect(enter.event.defaultPrevented).toBe(true);
    expect((await shown())?.textContent).toContain('the link becomes a new row');
    expect(hint()?.getAttribute('aria-hidden')).toBe('true');
    const over = fire('dragover', document.body);
    expect(over.event.defaultPrevented).toBe(true);
    expect(over.effect()).toBe('copy');
    // across nested elements: the next one is entered before the last one is left
    fire('dragenter', field);
    fire('dragleave', document.body);
    expect(await shown()).not.toBeNull();
    fire('dragleave', field);
    expect(await shown()).toBeNull();
  });

  it('turns a dropped link into a row and lets nothing of the page have the drop', async () => {
    jobs.dropped = {
      links: [{ url: URL, title: 'Ein Vortrag', suggestedName: 'ein-vortrag' }],
      skipped: 0,
    };
    fire('dragenter', field);
    fire('dragover', field);
    expect(await shown()).not.toBeNull();
    const drop = fire('drop', field);
    expect(drop.event.defaultPrevented).toBe(true);
    expect(await shown()).toBeNull();
    await tick();
    expect(jobs.drops).toEqual([
      { uriList: URL, plain: URL, named: [{ url: URL, title: 'Ein Vortrag' }] },
    ]);
    expect(store.rows().map((r) => [r.url, r.targetName])).toEqual([[URL, 'ein-vortrag']]);
    expect(store.message()).toBe('1 link added');
    // the field never saw the drag: nothing was put into it
    expect(seen).toEqual([]);
    expect(field.value).toBe('');
  });

  it('says so when files or plain text were dropped, and still keeps the drop', async () => {
    const files = fire('drop', document.body, {}, ['Files']);
    expect(files.event.defaultPrevented).toBe(true);
    await tick();
    expect(store.message()).toBe('Video files come in through "Add files…".');
    const text = fire('drop', document.body, { 'text/plain': 'nur Text' });
    expect(text.event.defaultPrevented).toBe(true);
    await tick();
    expect(store.message()).toBe('What was dropped holds no web address.');
    expect(store.rows()[0].url).toBe('');
  });

  it('takes nothing while videos are processed – and still lets nothing through', async () => {
    const id = store.rows()[0].id;
    store.setUrl(id, 'https://a.example');
    store.setName(id, 'name');
    jobs.answer();
    await tick();
    await store.start();
    expect(store.processing()).toBe(true);
    const enter = fire('dragenter', document.body);
    const over = fire('dragover', document.body);
    expect(enter.event.defaultPrevented).toBe(true);
    expect(over.event.defaultPrevented).toBe(true);
    expect(over.effect()).toBe('none');
    expect(await shown()).toBeNull();
    const drop = fire('drop', field);
    expect(drop.event.defaultPrevented).toBe(true);
    await tick();
    expect(jobs.drops).toEqual([]);
    expect(store.rows()).toHaveLength(1);
    expect(seen).toEqual([]);
  });

  it('takes nothing while a dialog is open', async () => {
    const dialog = document.createElement('dialog');
    dialog.setAttribute('open', '');
    document.body.append(dialog);
    const over = fire('dragover', dialog);
    expect(over.event.defaultPrevented).toBe(true);
    expect(over.effect()).toBe('none');
    fire('dragenter', dialog);
    expect(await shown()).toBeNull();
    fire('drop', dialog);
    await tick();
    expect(jobs.drops).toEqual([]);
    // closed again: the window takes links
    dialog.remove();
    expect(fire('dragover', document.body).effect()).toBe('copy');
    expect(await shown()).not.toBeNull();
  });

  it('leaves a drag alone that began inside the window', async () => {
    fire('dragstart', field);
    const moves = ['dragenter', 'dragover', 'drop'].map((type) => fire(type, field));
    expect(moves.map((m) => m.event.defaultPrevented)).toEqual([false, false, false]);
    expect(moves[1].effect()).toBe('unset');
    expect(seen).toEqual(['dragenter', 'dragover', 'drop']);
    expect(await shown()).toBeNull();
    await tick();
    expect(jobs.drops).toEqual([]);
    // it ended: the next drag comes from outside again
    fire('dragend', field);
    expect(fire('dragover', document.body).event.defaultPrevented).toBe(true);
    // a drag inside that never ended (its element went away) does not open the window for good
    fire('dragstart', field);
    field.dispatchEvent(new Event('mousedown', { bubbles: true }));
    expect(fire('dragover', document.body).event.defaultPrevented).toBe(true);
  });

  it('never leaves the hint behind', async () => {
    fire('dragenter', document.body);
    expect(await shown()).not.toBeNull();
    window.dispatchEvent(new Event('blur'));
    expect(await shown()).toBeNull();
    fire('dragenter', document.body);
    expect(await shown()).not.toBeNull();
    fire('dragend', document.body);
    expect(await shown()).toBeNull();
    // a lock that comes while the drag hovers takes the hint away
    fire('dragover', document.body);
    expect(await shown()).not.toBeNull();
    const dialog = document.createElement('dialog');
    dialog.setAttribute('open', '');
    document.body.append(dialog);
    fire('dragover', document.body);
    expect(await shown()).toBeNull();
  });

  it('stops listening when it is gone', () => {
    fixture.destroy();
    expect(fire('dragover', document.body).event.defaultPrevented).toBe(false);
    expect(fire('drop', field).event.defaultPrevented).toBe(false);
    expect(seen).toEqual(['drop']);
  });
});
