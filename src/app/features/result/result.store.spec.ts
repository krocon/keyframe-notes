import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import { JobsApi } from '../../core/jobs/jobs-api';
import { ClipboardApi } from '../../core/os/clipboard';
import { ResultsApi } from '../../core/results/results-api';
import { SettingsApi } from '../../core/settings/settings-api';
import { DEFAULT_SETTINGS } from '../../core/settings/settings.models';
import { SettingsStore } from '../../core/settings/settings.store';
import { ToolsApi } from '../../core/tools/tools-api';
import { FakeClipboardApi } from '../../../testing/fake-clipboard-api';
import { FakeJobsApi } from '../../../testing/fake-jobs-api';
import { FakeResultsApi, result } from '../../../testing/fake-results-api';
import { FakeSettingsApi } from '../../../testing/fake-settings-api';
import { FakeToolsApi, report } from '../../../testing/fake-tools-api';
import { ToolsStore } from '../../core/tools/tools.store';
import { VideosStore } from '../videos/videos.store';
import { ResultStore } from './result.store';

describe('ResultStore', () => {
  let api: FakeResultsApi;
  let jobs: FakeJobsApi;
  let videos: VideosStore;
  let store: ResultStore;

  const tick = () => new Promise<void>((r) => setTimeout(r));
  /** Runs the effects and lets pending promises settle. */
  async function settle(): Promise<void> {
    TestBed.tick();
    await tick();
    TestBed.tick();
  }

  beforeEach(async () => {
    api = new FakeResultsApi();
    jobs = new FakeJobsApi();
    const tools = new FakeToolsApi();
    const settings = new FakeSettingsApi();
    settings.file = { settings: { ...DEFAULT_SETTINGS, target: { dir: '/target' } }, problems: [] };
    TestBed.configureTestingModule({
      providers: [
        { provide: ResultsApi, useValue: api },
        { provide: JobsApi, useValue: jobs },
        { provide: SettingsApi, useValue: settings },
        { provide: ClipboardApi, useValue: new FakeClipboardApi() },
        { provide: ToolsApi, useValue: tools },
      ],
    });
    await TestBed.inject(SettingsStore).load();
    const refreshed = TestBed.inject(ToolsStore).refresh();
    tools.calls[0].resolve(report());
    await refreshed;
    videos = TestBed.inject(VideosStore);
    store = TestBed.inject(ResultStore);
    await settle();
  });

  /** A second row with a name, selected. */
  function selectNamed(name: string): string {
    videos.addRow();
    const id = videos.rows()[videos.rows().length - 1].id;
    videos.setName(id, name);
    return id;
  }

  it('shows nothing without a selected row with a name', async () => {
    expect(store.state()).toBe('none');
    expect(api.loads).toHaveLength(0);
    videos.select(videos.rows()[0].id);
    await settle();
    expect(store.state()).toBe('none');
    expect(api.loads).toHaveLength(0);
  });

  it('reads the folder of the selected row by its name', async () => {
    selectNamed('  name ü ');
    await settle();
    expect(store.state()).toBe('loading');
    expect(api.loads[0]).toMatchObject({ targetDir: '/target', targetName: 'name ü' });
    api.loads[0].resolve(result({ targetName: 'name ü' }));
    await settle();
    expect(store.state()).toBe('ready');
    expect(store.name()).toBe('name ü');
    expect(store.result()?.slides).toHaveLength(2);
  });

  it('tells a folder that is not there yet from an error', async () => {
    selectNamed('neu');
    await settle();
    api.loads[0].resolve(null);
    await settle();
    expect(store.state()).toBe('missing');
    selectNamed('kaputt');
    await settle();
    api.loads[1].reject({ code: 'manifest_invalid', message: 'x', path: null });
    await settle();
    expect(store.state()).toBe('error');
    expect(store.error()?.code).toBe('manifest_invalid');
  });

  it('drops the answer for a row that is no longer selected', async () => {
    selectNamed('erstes');
    await settle();
    selectNamed('zweites');
    await settle();
    api.loads[1].resolve(result({ targetName: 'zweites', title: 'Zwei' }));
    await settle();
    api.loads[0].resolve(result({ targetName: 'erstes', title: 'Eins' }));
    await settle();
    expect(store.result()?.title).toBe('Zwei');
  });

  it('reads again when a job got further', async () => {
    const id = selectNamed('name');
    await settle();
    api.loads[0].resolve(null);
    await settle();
    videos.setUrl(id, 'https://a.example');
    jobs.answer();
    await settle();
    await videos.start();
    jobs.emit({ type: 'row', rowId: id, stage: 'probe', state: 'done' });
    await settle();
    expect(api.loads).toHaveLength(2);
    api.loads[1].resolve(result({ slides: [] }));
    await settle();
    expect(store.state()).toBe('ready');
    // what is on screen stays while the same folder is read again
    jobs.emit({ type: 'done', state: 'done' });
    await settle();
    expect(api.loads).toHaveLength(3);
    expect(store.state()).toBe('ready');
  });

  it('shows a text, the request in its place, or why there is none', async () => {
    selectNamed('name');
    await settle();
    const needsAi = result();
    api.loads[0].resolve({
      ...needsAi,
      artefacts: ['notes', 'summaryRequest'],
      stages: {
        ...needsAi.stages,
        transcript: { state: 'missing', reason: 'no_subtitles' },
        summary: { state: 'needsAi' },
        remakePrompt: { state: 'failed', error: 'ai_refused' },
      },
    });
    await settle();
    expect(api.reads).toHaveLength(0);
    store.selectTab('notes');
    await settle();
    expect(store.panel()).toEqual({ kind: 'loading' });
    expect(api.reads[0]).toMatchObject({ targetName: 'name', kind: 'notes' });
    api.reads[0].resolve('# Mitschrift');
    await settle();
    expect(store.panel()).toEqual({
      kind: 'text',
      text: '# Mitschrift',
      isRequest: false,
      note: null,
    });
    store.selectTab('transcript');
    await settle();
    expect(store.panel()).toEqual({
      kind: 'message',
      text: 'There is nothing to make this from. The video has no subtitles in its own language. With whisper-cli and a model (settings: speech recognition) the app recognises the speech itself.',
    });
    // no summary, but the request for it: that is shown, with a note
    store.selectTab('summary');
    await settle();
    expect(api.reads[1].kind).toBe('summaryRequest');
    api.reads[1].resolve('# System');
    await settle();
    const panel = store.panel();
    expect(panel.kind === 'text' && panel.isRequest).toBe(true);
    expect(panel.kind === 'text' && panel.note).toContain('No AI provider is switched on.');
    store.selectTab('remakePrompt');
    await settle();
    expect(store.panel()).toEqual({
      kind: 'message',
      text: 'This did not work. The AI declined the request.',
    });
    // a text that cannot be read
    store.selectTab('notes');
    await settle();
    api.reads[2].reject({ code: 'not_found', message: 'gone', path: null });
    await settle();
    expect(store.panel()).toEqual({ kind: 'message', text: 'The file or folder does not exist.' });
  });
});
