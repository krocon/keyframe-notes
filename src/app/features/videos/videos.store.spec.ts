import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';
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
import { FakeToolsApi, MISSING, report } from '../../../testing/fake-tools-api';
import { MAX_ROWS } from '../../core/jobs/jobs.models';
import { rowStatus } from './videos-logic';
import { VideosStore } from './videos.store';

describe('VideosStore', () => {
  let jobs: FakeJobsApi;
  let clipboard: FakeClipboardApi;
  let settingsApi: FakeSettingsApi;
  let results: FakeResultsApi;
  let tools: FakeToolsApi;
  let store: VideosStore;

  /** Lets pending promises run. */
  const tick = () => new Promise<void>((r) => setTimeout(r));

  async function setup(target = '/target', toolsReport = report()): Promise<void> {
    jobs = new FakeJobsApi();
    clipboard = new FakeClipboardApi();
    settingsApi = new FakeSettingsApi();
    results = new FakeResultsApi();
    tools = new FakeToolsApi();
    settingsApi.file = { settings: { ...DEFAULT_SETTINGS, target: { dir: target } }, problems: [] };
    TestBed.configureTestingModule({
      providers: [
        { provide: JobsApi, useValue: jobs },
        { provide: ClipboardApi, useValue: clipboard },
        { provide: SettingsApi, useValue: settingsApi },
        { provide: ResultsApi, useValue: results },
        { provide: ToolsApi, useValue: tools },
      ],
    });
    await TestBed.inject(SettingsStore).load();
    const toolsStore = TestBed.inject(ToolsStore);
    const refreshed = toolsStore.refresh();
    tools.calls[0].resolve(toolsReport);
    await refreshed;
    store = TestBed.inject(VideosStore);
  }

  /** Fills the first row and answers its check. */
  async function oneGoodRow(): Promise<string> {
    const id = store.rows()[0].id;
    store.setUrl(id, 'https://a.example');
    store.setName(id, 'name');
    jobs.answer();
    await tick();
    return id;
  }

  beforeEach(() => setup());

  it('starts with one blank row that asks nobody', () => {
    expect(store.rows()).toHaveLength(1);
    expect(store.counts()).toEqual({ videos: 0, invalid: 0 });
    expect(store.canStart()).toBe(false);
    expect(jobs.checks).toHaveLength(0);
    expect(clipboard.reads).toBe(0);
  });

  it('checks a row after every change and shows what Rust says', async () => {
    const id = store.rows()[0].id;
    store.setUrl(id, 'htps://kaputt');
    expect(jobs.checks[0].targetDir).toBe('/target');
    expect(jobs.checks[0].rows).toEqual([{ id, url: 'htps://kaputt', targetName: '' }]);
    jobs.answer({ [id]: { ok: false, url: null, urlReason: 'scheme' } });
    await tick();
    expect(rowStatus(store.rows()[0])).toEqual({ kind: 'invalid', text: 'only http and https' });
    expect(store.counts()).toEqual({ videos: 1, invalid: 1 });
    expect(store.canStart()).toBe(false);
  });

  it('drops the answer of a check that a newer one overtook', async () => {
    const id = store.rows()[0].id;
    store.setUrl(id, 'https://a.example');
    store.setName(id, 'neu');
    // the second check is answered first, then the stale first one arrives
    jobs.checks[1].resolve([
      {
        id,
        url: 'https://a.example/',
        kind: 'url',
        urlReason: null,
        targetReason: null,
        targetState: 'new',
        ok: true,
      },
    ]);
    await tick();
    jobs.checks[0].resolve([
      {
        id,
        url: 'https://a.example/',
        kind: 'url',
        urlReason: null,
        targetReason: { name: 'empty' },
        targetState: null,
        ok: false,
      },
    ]);
    await tick();
    expect(rowStatus(store.rows()[0]).kind).toBe('ready');
    // an answer for a row that was edited meanwhile does not fit any more
    store.setName(id, 'wieder anders');
    const stale = jobs.checks[2];
    store.setName(id, 'final');
    jobs.answer();
    await tick();
    stale.resolve([
      {
        id,
        url: null,
        kind: null,
        urlReason: 'invalid',
        targetReason: null,
        targetState: null,
        ok: false,
      },
    ]);
    await tick();
    expect(store.rows()[0].check?.ok).toBe(true);
  });

  it('pastes the URLs of the clipboard as rows – only on the button', async () => {
    clipboard.text = 'egal';
    jobs.lines = { urls: ['https://a.example/1', 'https://b.example/2'], skipped: 3 };
    await store.paste();
    expect(clipboard.reads).toBe(1);
    expect(store.rows().map((r) => r.url)).toEqual(['https://a.example/1', 'https://b.example/2']);
    expect(store.message()).toBe('2 URLs added, 3 lines skipped');
    expect(jobs.checks).toHaveLength(1);
    // pasting the same again adds nothing
    await store.paste();
    expect(store.rows()).toHaveLength(2);
    expect(store.message()).toBe('The clipboard holds no web address.');
    clipboard.refuse = true;
    await store.paste();
    expect(store.message()).toBe('The clipboard could not be read.');
  });

  it('takes the links dropped on the window as rows, named after their titles', async () => {
    jobs.dropped = {
      links: [
        { url: 'https://a.example/1', title: 'Erster Vortrag', suggestedName: 'erster-vortrag' },
        { url: 'https://b.example/2', title: '', suggestedName: '' },
      ],
      skipped: 1,
    };
    const drop = { uriList: 'https://a.example/1\nhttps://b.example/2\nx', plain: '', named: [] };
    await store.dropLinks(drop);
    expect(jobs.drops).toEqual([drop]);
    // the blank row gave way
    expect(store.rows().map((r) => [r.url, r.targetName, r.title, r.file])).toEqual([
      ['https://a.example/1', 'erster-vortrag', 'Erster Vortrag', false],
      ['https://b.example/2', '', null, false],
    ]);
    expect(store.message()).toBe(
      '2 links added, 1 skipped · no name for 1 row – "Suggest names" fetches the title',
    );
    expect(store.selectedId()).toBe(store.rows()[0].id);
    // Rust checks the new rows like typed ones
    expect(jobs.checks).toHaveLength(1);
    expect(jobs.checks[0].rows.map((r) => r.targetName)).toEqual(['erster-vortrag', '']);
    // nothing went to the network
    expect(jobs.started).toHaveLength(0);

    // the same again adds nothing; one more link is one more row
    await store.dropLinks(drop);
    expect(store.rows()).toHaveLength(2);
    expect(store.message()).toBe('The links are in the list already.');
    jobs.dropped = {
      links: [
        { url: 'https://a.example/1', title: 'Erster Vortrag', suggestedName: 'erster-vortrag' },
        { url: 'https://c.example/3', title: 'Dritter', suggestedName: 'dritter' },
      ],
      skipped: 0,
    };
    await store.dropLinks(drop);
    expect(store.rows().map((r) => r.targetName)).toEqual(['erster-vortrag', '', 'dritter']);
    expect(store.message()).toBe('1 link added, 1 skipped');
    expect(store.selectedId()).toBe(store.rows()[2].id);
  });

  it('never lets the list grow beyond what Rust checks at once (review 007 #1)', async () => {
    const link = (i: number) => ({ url: `https://e.example/${i}`, title: '', suggestedName: '' });
    // 195 rows are there; a drop of 20 links and a paste of 20 URLs find room for five
    jobs.lines = {
      urls: Array.from({ length: 195 }, (_, i) => `https://p.example/${i}`),
      skipped: 0,
    };
    await store.paste();
    expect(store.rows()).toHaveLength(195);
    jobs.dropped = { links: Array.from({ length: 20 }, (_, i) => link(i)), skipped: 1 };
    await store.dropLinks({ uriList: 'x', plain: '', named: [] });
    expect(store.rows()).toHaveLength(MAX_ROWS);
    expect(store.rows()[199].url).toBe('https://e.example/4');
    expect(store.message()).toContain('5 links added, 16 skipped');
    // full: nothing more comes in, by drop or by paste
    await store.dropLinks({ uriList: 'x', plain: '', named: [] });
    expect(store.rows()).toHaveLength(MAX_ROWS);
    expect(store.message()).toBe('The list is full (200 rows).');
    jobs.lines = { urls: ['https://q.example/1'], skipped: 0 };
    await store.paste();
    expect(store.rows()).toHaveLength(MAX_ROWS);
    expect(store.message()).toBe('The list is full (200 rows).');
  });

  it('says what a drop without a link was', async () => {
    jobs.dropped = { links: [], skipped: 2 };
    await store.dropLinks({ uriList: '', plain: 'nur Text\nmehr Text', named: [] });
    expect(store.message()).toBe('What was dropped holds no web address.');
    await store.dropLinks({ uriList: 'file:///x', plain: '', named: [] }, true);
    expect(store.message()).toBe('Video files come in through "Add files…".');
    expect(jobs.drops).toHaveLength(2);
    // a drag without any text is not sent to Rust at all – titles alone make no row
    await store.dropLinks({
      uriList: ' ',
      plain: '',
      named: [{ url: 'https://a.example/', title: 'T' }],
    });
    expect(store.message()).toBe('What was dropped holds no web address.');
    await store.dropLinks({ uriList: '', plain: '', named: [] }, true);
    expect(store.message()).toBe('Video files come in through "Add files…".');
    expect(jobs.drops).toHaveLength(2);
    expect(store.rows()).toHaveLength(1);
    expect(store.rows()[0].url).toBe('');
    // what Rust refuses is shown, nothing is added
    jobs.dropError = { code: 'too_many', message: 'What was dropped is too much', path: null };
    await store.dropLinks({ uriList: 'x', plain: '', named: [] });
    expect(store.message()).toContain('too');
    expect(store.rows()).toHaveLength(1);
  });

  it('takes no drop while videos are processed', async () => {
    await oneGoodRow();
    await store.start();
    expect(store.processing()).toBe(true);
    jobs.dropped = {
      links: [{ url: 'https://z.example/', title: 'Z', suggestedName: 'z' }],
      skipped: 0,
    };
    await store.dropLinks({ uriList: 'https://z.example/', plain: '', named: [] });
    expect(jobs.drops).toHaveLength(0);
    expect(store.rows()).toHaveLength(1);
  });

  it('starts only the rows that are fine and follows the job', async () => {
    const good = await oneGoodRow();
    store.addRow();
    const bad = store.rows()[1].id;
    store.setUrl(bad, 'x');
    jobs.answer({ [bad]: { ok: false, url: null, urlReason: 'invalid' } });
    await tick();
    expect(store.canStart()).toBe(true);
    await store.start();
    expect(jobs.started[0].spec).toEqual({
      kind: 'process',
      targetDir: '/target',
      rows: [{ id: good, url: 'https://a.example', targetName: 'name' }],
      cookiesBrowser: null,
    });
    expect(store.busy()).toBe(true);
    expect(store.canStart()).toBe(false);
    expect(rowStatus(store.rows()[0]).kind).toBe('waiting');
    expect(rowStatus(store.rows()[1]).kind).toBe('invalid');
    // while it runs the list cannot be changed
    store.setUrl(good, 'https://other.example');
    store.removeRow(good);
    expect(store.rows()[0].url).toBe('https://a.example');
    jobs.emit({
      type: 'row',
      rowId: good,
      stage: 'download',
      state: 'running',
      progress: { fraction: 0.5 },
    });
    expect(rowStatus(store.rows()[0])).toEqual({ kind: 'running', text: 'Download' });
    for (const stage of ['probe', 'download', 'transcript', 'slides', 'notes'] as const) {
      jobs.emit({ type: 'row', rowId: good, stage, state: 'done' });
    }
    jobs.emit({ type: 'row', rowId: good, stage: 'summary', state: 'needsAi' });
    jobs.emit({ type: 'row', rowId: good, stage: 'remakePrompt', state: 'needsAi' });
    const revision = store.revision();
    jobs.emit({ type: 'done', state: 'done' });
    expect(store.busy()).toBe(false);
    expect(store.message()).toBe('Finished.');
    expect(store.revision()).toBe(revision + 1);
    expect(rowStatus(store.rows()[0]).kind).toBe('needsAi');
    // the list is checked again: the folder exists now
    jobs.answer({ [good]: { targetState: 'resume' } });
    await tick();
    expect(store.rows()[0].check?.targetState).toBe('resume');
    expect(rowStatus(store.rows()[0]).kind).toBe('needsAi');
  });

  it('cancels through the id of the job and says how to go on', async () => {
    const id = await oneGoodRow();
    await store.start();
    jobs.emit({ type: 'row', rowId: id, stage: 'probe', state: 'done' });
    await store.cancel();
    expect(jobs.cancelled).toEqual([1]);
    jobs.emit({ type: 'done', state: 'cancelled' });
    expect(store.message()).toBe('Cancelled. A new start goes on where it stopped.');
    expect(rowStatus(store.rows()[0]).kind).toBe('cancelled');
  });

  it('reports a job that could not start', async () => {
    await oneGoodRow();
    jobs.startError = { code: 'job_busy', message: 'A job runs already', path: null };
    await store.start();
    expect(store.busy()).toBe(false);
    expect(store.message()).toContain('Could not start. Another job is still running.');
    jobs.startError = null;
    await store.start();
    jobs.emit({
      type: 'done',
      state: 'failed',
      error: { code: 'tool_missing', message: 'yt-dlp was not found', path: null },
    });
    expect(store.message()).toBe(
      'Could not start. A program that is needed was not found. (yt-dlp was not found)',
    );
  });

  it('asks before the first request to an AI provider and remembers the answer', async () => {
    await oneGoodRow();
    const s = TestBed.inject(SettingsStore);
    await s.save({ ...s.settings(), ai: { ...s.settings().ai, provider: 'anthropic' } });
    await store.start();
    expect(store.consentFor()).toBe('anthropic');
    expect(jobs.started).toHaveLength(0);
    await store.answerConsent(false);
    expect(store.consentFor()).toBeNull();
    expect(jobs.started).toHaveLength(0);
    await store.start();
    await store.answerConsent(true);
    expect(s.settings().ai.consent).toEqual(['anthropic']);
    expect(jobs.started).toHaveLength(1);
    jobs.emit({ type: 'done', state: 'done' });
    // confirmed once: no dialog again
    await store.start();
    expect(store.consentFor()).toBeNull();
    expect(jobs.started).toHaveLength(2);
  });

  it('asks again when pictures are sent that the consent did not cover', async () => {
    await oneGoodRow();
    const s = TestBed.inject(SettingsStore);
    await s.save({
      ...s.settings(),
      ai: { ...s.settings().ai, provider: 'claudeCli', images: false },
    });
    await store.start();
    await store.answerConsent(true);
    expect(s.settings().ai).toMatchObject({ consent: ['claudeCli'], consentImages: false });
    expect(jobs.started).toHaveLength(1);
    jobs.emit({ type: 'done', state: 'done' });
    // the slides go along as pictures from now on: the dialog never said so
    await s.save({ ...s.settings(), ai: { ...s.settings().ai, images: true } });
    await store.start();
    expect(store.consentFor()).toBe('claudeCli');
    expect(jobs.started).toHaveLength(1);
    await store.answerConsent(true);
    expect(s.settings().ai).toMatchObject({ consent: ['claudeCli'], consentImages: true });
    expect(jobs.started).toHaveLength(2);
    jobs.emit({ type: 'done', state: 'done' });
    // off and on again: what was confirmed with pictures stays confirmed
    await s.save({ ...s.settings(), ai: { ...s.settings().ai, images: false } });
    await s.save({ ...s.settings(), ai: { ...s.settings().ai, images: true } });
    await store.start();
    expect(store.consentFor()).toBeNull();
    expect(jobs.started).toHaveLength(3);
  });

  it('hands the chosen browser to every job that goes to the network – not while one runs', async () => {
    expect(store.cookiesBrowser()).toBeNull();
    store.setCookiesBrowser('chrome');
    const id = store.rows()[0].id;
    store.setUrl(id, 'https://a.example');
    jobs.answer({ [id]: { ok: false, targetReason: { name: 'empty' } } });
    await tick();
    await store.suggestNames();
    expect(jobs.started[0].spec).toMatchObject({ kind: 'suggestNames', cookiesBrowser: 'chrome' });
    // a running job keeps what it was started with
    store.setCookiesBrowser(null);
    expect(store.cookiesBrowser()).toBe('chrome');
    jobs.emit({ type: 'done', state: 'done' });
    store.setCookiesBrowser('firefox');
    store.setName(id, 'name');
    jobs.answer();
    await tick();
    await store.start();
    expect(jobs.started[1].spec).toMatchObject({ kind: 'process', cookiesBrowser: 'firefox' });
  });

  it('proposes names from the titles for rows without a name', async () => {
    const id = store.rows()[0].id;
    store.setUrl(id, 'https://a.example');
    jobs.answer({ [id]: { ok: false, targetReason: { name: 'empty' } } });
    await tick();
    await store.suggestNames();
    expect(jobs.started[0].spec).toEqual({
      kind: 'suggestNames',
      rows: [{ id, url: 'https://a.example' }],
      cookiesBrowser: null,
    });
    jobs.emit({
      type: 'row',
      rowId: id,
      stage: 'probe',
      state: 'done',
      title: 'Ein Titel',
      durationSeconds: 60,
      suggestedName: 'ein-titel',
    });
    jobs.emit({ type: 'done', state: 'done' });
    expect(store.rows()[0].targetName).toBe('ein-titel');
    expect(store.rows()[0].title).toBe('Ein Titel');
    expect(store.message()).toBeNull();
    jobs.answer();
    await tick();
    expect(rowStatus(store.rows()[0])).toEqual({ kind: 'ready', text: 'ready' });
    // nothing to ask for when every row has a name
    await store.suggestNames();
    expect(jobs.started).toHaveLength(1);
  });

  it('needs a target folder and the tools', async () => {
    TestBed.resetTestingModule();
    await setup('');
    await oneGoodRow();
    expect(store.canStart()).toBe(false);
    expect(store.startHint()).toBe('Choose a target folder first.');
    await store.pickTarget();
    expect(store.targetDir()).toBe('/chosen');
    jobs.answer();
    await tick();
    expect(store.canStart()).toBe(true);
    expect(store.startHint()).toBeNull();
    TestBed.resetTestingModule();
    await setup('/target', report({ ffmpeg: MISSING }));
    await oneGoodRow();
    expect(store.canStart()).toBe(false);
    expect(store.canSuggest()).toBe(false);
    expect(store.startHint()).toContain('ffmpeg is missing');
  });

  it('adds the video files of the dialog as rows whose source cannot be typed over', async () => {
    const id = await oneGoodRow();
    jobs.picked = [
      { path: '/Videos/Mein Vortrag.mp4 ', title: 'Mein Vortrag', suggestedName: 'mein-vortrag' },
      { path: '/Videos/b.mkv', title: 'b', suggestedName: 'b' },
    ];
    await store.addFiles();
    expect(store.rows().map((r) => [r.url, r.file, r.targetName, r.title])).toEqual([
      ['https://a.example', false, 'name', null],
      ['/Videos/Mein Vortrag.mp4 ', true, 'mein-vortrag', 'Mein Vortrag'],
      ['/Videos/b.mkv', true, 'b', 'b'],
    ]);
    expect(store.message()).toBe('2 files added');
    // Rust gets the text of a file exactly as it handed it out – blanks and all
    expect(jobs.checks.at(-1)?.rows[1].url).toBe('/Videos/Mein Vortrag.mp4 ');
    const file = store.rows()[1].id;
    store.setUrl(file, 'https://evil.example');
    expect(store.rows()[1].url).toBe('/Videos/Mein Vortrag.mp4 ');
    // the name of a file row is a name like any other
    store.setName(file, 'vortrag');
    expect(store.rows()[1].targetName).toBe('vortrag');
    // the same files again: nothing twice
    jobs.picked = [jobs.picked[1], { path: '/Videos/c.mov', title: 'c', suggestedName: 'c' }];
    await store.addFiles();
    expect(store.rows()).toHaveLength(4);
    expect(store.message()).toBe('1 file added, 1 already in the list');
    // a dialog that was closed changes nothing
    jobs.picked = [];
    await store.addFiles();
    expect(store.rows()).toHaveLength(4);
    expect(store.message()).toBe('1 file added, 1 already in the list');
    // what Rust did not take is said, not swallowed
    jobs.pickedSkipped = 2;
    await store.addFiles();
    expect(store.message()).toBe(
      '0 files added · 2 not taken (no video file, or too many at once)',
    );
    jobs.pickedSkipped = 0;
    // names are only asked for where there is a URL
    store.setName(id, '');
    store.setName(file, '');
    jobs.answer();
    await tick();
    await store.suggestNames();
    expect(jobs.started[0].spec).toEqual({
      kind: 'suggestNames',
      rows: [{ id, url: 'https://a.example' }],
      cookiesBrowser: null,
    });
  });

  it('starts video files without yt-dlp – a URL still needs it', async () => {
    TestBed.resetTestingModule();
    await setup('/target', report({ ytDlp: MISSING }));
    jobs.picked = [{ path: '/Videos/a.mp4', title: 'a', suggestedName: 'a' }];
    await store.addFiles();
    const file = store.rows()[0].id;
    jobs.answer({ [file]: { kind: 'file', url: 'file:///Videos/a.mp4' } });
    await tick();
    expect(store.canStart()).toBe(true);
    expect(store.canSuggest()).toBe(false);
    expect(store.startHint()).toBeNull();
    // a URL joins the list: now yt-dlp is missed
    store.addRow();
    const url = store.rows()[1].id;
    store.setUrl(url, 'https://a.example');
    store.setName(url, 'netz');
    jobs.answer({ [file]: { kind: 'file' } });
    await tick();
    expect(store.canStart()).toBe(false);
    expect(store.startHint()).toContain('yt-dlp');
    store.removeRow(url);
    jobs.answer({ [file]: { kind: 'file' } });
    await tick();
    await store.start();
    expect(jobs.started[0].spec).toEqual({
      kind: 'process',
      targetDir: '/target',
      rows: [{ id: file, url: '/Videos/a.mp4', targetName: 'a' }],
      cookiesBrowser: null,
    });
    // a file that is gone says so at its row
    jobs.emit({ type: 'done', state: 'done' });
    jobs.answer({ [file]: { ok: false, url: null, kind: null, urlReason: 'fileMissing' } });
    await tick();
    expect(rowStatus(store.rows()[0])).toEqual({ kind: 'invalid', text: 'file is missing' });
  });

  it('adds, removes and selects rows and shows the folder of the selected one', async () => {
    const first = await oneGoodRow();
    store.addRow();
    expect(store.rows()).toHaveLength(2);
    expect(store.selectedId()).toBe(store.rows()[1].id);
    store.select(first);
    await store.showFolder();
    expect(results.shown).toEqual([{ targetDir: '/target', targetName: 'name' }]);
    store.removeRow(first);
    expect(store.selected()).toBeNull();
    store.removeRow(store.rows()[0].id);
    expect(store.rows()).toHaveLength(1);
    expect(store.rows()[0].url).toBe('');
    await store.showFolder();
    expect(results.shown[1]).toEqual({ targetDir: '/target', targetName: null });
  });
});
