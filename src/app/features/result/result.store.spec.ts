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
      text: 'There is nothing to make this from. The video has no subtitles in its own language. With whisper-cli and a model (settings: speech recognition) the app recognises the speech itself. The settings say how to get both.',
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
  /** A row `name` is selected and its folder is read. */
  async function ready(over: Parameters<typeof result>[0] = {}): Promise<string> {
    const id = selectNamed('name');
    await settle();
    api.folder = result(over);
    api.loads[api.loads.length - 1].resolve(api.folder);
    await settle();
    return id;
  }

  /** Opens a text tab and answers the read of its text. */
  async function open(
    tab: 'notes' | 'transcript' | 'summary' | 'visualStyle' | 'remakePrompt',
    text: string,
  ) {
    store.selectTab(tab);
    await settle();
    api.reads[api.reads.length - 1].resolve(text);
    await settle();
  }

  it('sorts a slide out and takes it back in – through Rust, by its number', async () => {
    await ready();
    expect(store.keptSlides().map((s) => s.n)).toEqual([1, 2]);
    store.setSlidesView('grid');
    store.setCurrentSlide(store.result()!.slides[1]);
    await store.toggleSlide(store.result()!.slides[1]);
    expect(api.excludedCalls).toEqual([{ numbers: [2], excluded: true }]);
    // the table shows what stays, the grid everything
    expect(store.keptSlides().map((s) => s.n)).toEqual([1]);
    expect(store.result()?.slides).toHaveLength(2);
    expect(store.excludedCount()).toBe(1);
    // the button follows the slide as it is now
    expect(store.currentSlide()?.excluded).toBe(true);
    await store.toggleSlide(store.currentSlide()!);
    expect(api.excludedCalls[1]).toEqual({ numbers: [2], excluded: false });
    expect(store.excludedCount()).toBe(0);
    // Rust says no: nothing changes, and the reason is shown
    api.error = { code: 'job_busy', message: 'A job runs already', path: null };
    await store.toggleSlide(store.result()!.slides[0]);
    expect(store.actionError()).toContain('A job runs already');
    expect(store.keptSlides()).toHaveLength(2);
    expect(store.saving()).toBe(false);
  });

  it('edits a text, keeps the draft per tab and saves it by kind', async () => {
    await ready();
    await open('summary', '## Alt');
    expect(store.editMode()).toBe('edit');
    expect(store.edited()).toBe(false);
    store.startEdit();
    expect(store.draft()).toEqual({ tab: 'summary', start: '## Alt', text: '## Alt' });
    expect(store.editMode()).toBeNull();
    store.setDraft('## Neu');
    // the editor keeps the text it was opened with – the draft is what was typed
    expect(store.draft()).toEqual({ tab: 'summary', start: '## Alt', text: '## Neu' });
    // another tab does not show the draft, and coming back finds it again
    await open('notes', '# Mitschrift');
    expect(store.draft()).toBeNull();
    store.selectTab('summary');
    await settle();
    expect(store.draft()?.text).toBe('## Neu');
    await store.saveDraft();
    expect(api.saved).toEqual([
      { targetDir: '/target', targetName: 'name', kind: 'summary', text: '## Neu' },
    ]);
    expect(store.draft()).toBeNull();
    expect(store.edited()).toBe(true);
    // the tab reads the text again – from the file Rust wrote
    await settle();
    expect(api.reads[api.reads.length - 1].kind).toBe('summary');
    api.reads[api.reads.length - 1].resolve('## Neu');
    await settle();
    // discard: nothing is written
    store.startEdit();
    store.setDraft('verworfen');
    store.discardDraft();
    expect(store.draft()).toBeNull();
    expect(api.saved).toHaveLength(1);
    // a save that fails keeps the draft and says why
    store.startEdit();
    store.setDraft('zu groß');
    api.error = { code: 'too_many', message: 'The text is too long', path: null };
    await store.saveDraft();
    expect(store.draft()?.text).toBe('zu groß');
    expect(store.actionError()).toContain('The text is too long');
  });

  it('lets the answer of another AI be pasted where only the request is', async () => {
    const needsAi = { state: 'needsAi' as const };
    await ready({
      stages: { ...result().stages, summary: needsAi, remakePrompt: needsAi },
      artefacts: ['notes', 'transcript', 'summaryRequest', 'remakeRequest'],
    });
    await open('summary', '# Anfrage');
    expect(store.panel()).toMatchObject({ kind: 'text', isRequest: true });
    expect(store.editMode()).toBe('paste');
    store.startEdit();
    expect(store.draft()).toEqual({ tab: 'summary', start: '', text: '' });
    // an empty text is not sent
    await store.saveDraft();
    expect(api.saved).toHaveLength(0);
    store.setDraft('## Kernaussage\n\nVon woanders.');
    await store.saveDraft();
    expect(api.saved).toEqual([
      {
        targetDir: '/target',
        targetName: 'name',
        kind: 'summary',
        text: '## Kernaussage\n\nVon woanders.',
      },
    ]);
    expect(store.result()?.stages.summary.state).toBe('done');
    // the transcript is derived from the segments: it is only read
    await open('transcript', '# Sprechtext');
    expect(store.editMode()).toBeNull();
    store.startEdit();
    expect(store.draft()).toBeNull();
    store.selectTab('slides');
    await settle();
    expect(store.editMode()).toBeNull();
  });

  it('changes nothing while a job runs and forgets a draft with its row', async () => {
    const id = await ready();
    await open('notes', '# Mitschrift');
    store.startEdit();
    store.setDraft('# Meine');
    // another row: the draft belonged to the folder of the old one
    selectNamed('anderes');
    await settle();
    expect(store.draft()).toBeNull();
    videos.select(id);
    await settle();
    api.loads[api.loads.length - 1].resolve(api.folder);
    await settle();
    expect(store.draft()).toBeNull();
    // a job starts: Rust would refuse – the window does not even ask
    videos.setUrl(id, 'https://a.example');
    jobs.answer();
    await settle();
    await videos.start();
    expect(store.locked()).toBe(true);
    expect(store.editMode()).toBeNull();
    await store.toggleSlide(store.result()!.slides[0]);
    await store.rewriteNotes();
    expect(api.excludedCalls).toHaveLength(0);
    expect(api.rewrites).toBe(0);
    jobs.emit({ type: 'done', state: 'done' });
    await settle();
    expect(store.locked()).toBe(false);
  });

  it('writes edited notes again only when asked to', async () => {
    await ready({ edited: ['notes'] });
    expect(store.notesEdited()).toBe(true);
    await store.rewriteNotes();
    expect(api.rewrites).toBe(1);
    expect(store.notesEdited()).toBe(false);
  });
  it('keeps a draft per text and never saves it into another folder', async () => {
    await ready();
    await open('summary', '## Alt');
    store.startEdit();
    store.setDraft('## Entwurf der Zusammenfassung');
    // a second editor in another tab does not throw the first draft away
    await open('notes', '# Mitschrift');
    store.startEdit();
    store.setDraft('# Entwurf der Mitschrift');
    store.selectTab('summary');
    await settle();
    expect(store.draft()?.text).toBe('## Entwurf der Zusammenfassung');
    store.selectTab('notes');
    await settle();
    expect(store.draft()?.text).toBe('# Entwurf der Mitschrift');
    // the same name in another target folder is another folder: its drafts are gone
    TestBed.inject(SettingsStore).setTargetDir('/anderes ziel');
    await settle();
    expect(api.loads[api.loads.length - 1]).toMatchObject({
      targetDir: '/anderes ziel',
      targetName: 'name',
    });
    api.loads[api.loads.length - 1].resolve(result());
    await settle();
    expect(store.draft()).toBeNull();
    store.selectTab('summary');
    await settle();
    expect(store.draft()).toBeNull();
    await store.saveDraft();
    expect(api.saved).toHaveLength(0);
  });

  it('tells the list how far the video is after a change made by hand', async () => {
    const needsAi = { state: 'needsAi' as const };
    const id = await ready({
      stages: { ...result().stages, summary: needsAi, remakePrompt: needsAi },
      artefacts: ['notes', 'transcript', 'summaryRequest', 'remakeRequest'],
    });
    // the row as a job left it: done, but the AI requests wait
    videos.setUrl(id, 'https://a.example');
    jobs.answer();
    await settle();
    await videos.start();
    for (const stage of ['probe', 'download', 'transcript', 'slides', 'notes'] as const) {
      jobs.emit({ type: 'row', rowId: id, stage, state: 'done' });
    }
    jobs.emit({ type: 'row', rowId: id, stage: 'summary', state: 'needsAi' });
    jobs.emit({ type: 'row', rowId: id, stage: 'remakePrompt', state: 'needsAi' });
    jobs.emit({ type: 'done', state: 'done' });
    await settle();
    api.loads[api.loads.length - 1].resolve(api.folder);
    await settle();
    const row = () => videos.rows().find((r) => r.id === id)!;
    expect(row().stages.summary).toBe('needsAi');
    // both answers are pasted by hand
    for (const tab of ['summary', 'remakePrompt'] as const) {
      await open(tab, '# Anfrage');
      store.startEdit();
      store.setDraft('von Hand');
      await store.saveDraft();
      await settle();
      api.reads[api.reads.length - 1].resolve('von Hand');
      await settle();
    }
    expect(row().stages.summary).toBe('done');
    expect(row().stages.remakePrompt).toBe('done');
  });

  it('hands an edited text back to the runs', async () => {
    await ready({ edited: ['summary'] });
    await open('summary', '## Meins');
    expect(store.edited()).toBe(true);
    await store.release();
    expect(api.released).toEqual(['summary']);
    expect(store.edited()).toBe(false);
    // nothing to release: nothing is asked
    await store.release();
    expect(api.released).toHaveLength(1);
  });
  it('offers the speaker pictures an AI found for sorting out – all at once, on request', async () => {
    const slides = [1, 2, 3, 4].map((n) => ({
      ...result().slides[0],
      n,
      kind: n % 2 === 0 ? ('speaker' as const) : ('slide' as const),
      key: n === 1,
      excluded: n === 4,
    }));
    await ready({ slides });
    // slide 4 is a speaker picture too, but sorted out already
    expect(store.speakers().map((s) => s.n)).toEqual([2]);
    await store.excludeSpeakers();
    expect(api.excludedCalls).toEqual([{ numbers: [2], excluded: true }]);
    expect(store.speakers()).toEqual([]);
    // nothing left to sort out: nobody is asked
    await store.excludeSpeakers();
    expect(api.excludedCalls).toHaveLength(1);
    // review 005: an AI named them – one click takes all of them back in
    expect(store.speakersUndo()).toEqual([2]);
    await store.takeSpeakersBack();
    expect(api.excludedCalls[1]).toEqual({ numbers: [2], excluded: false });
    expect(store.speakersUndo()).toEqual([]);
    expect(store.speakers().map((s) => s.n)).toEqual([2]);
    // one that the user takes back in alone is not offered again
    await store.excludeSpeakers();
    expect(store.speakersUndo()).toEqual([2]);
    await store.toggleSlide(store.keptSlides()[0]);
    expect(store.speakersUndo()).toEqual([2]);
    await store.toggleSlide({ ...slides[1], excluded: true });
    expect(store.speakersUndo()).toEqual([]);
  });

  it('shows the visual style as a text of its own – or the request for it', async () => {
    await ready();
    await open('visualStyle', '## Seitentypen');
    expect(api.reads[api.reads.length - 1].kind).toBe('visualStyle');
    expect(store.panel()).toMatchObject({ kind: 'text', isRequest: false });
    expect(store.editMode()).toBe('edit');
    // pictures are switched off: the tab says why there is nothing
    selectNamed('ohne bilder');
    await settle();
    api.loads[api.loads.length - 1].resolve(
      result({
        targetName: 'ohne bilder',
        stages: {
          ...result().stages,
          visualStyle: { state: 'skipped', reason: 'images_off' },
        },
        artefacts: ['notes', 'transcript', 'summary', 'remakePrompt'],
      }),
    );
    await settle();
    expect(store.panel()).toEqual({
      kind: 'message',
      text: 'Skipped, because something it needs is missing. Sending slides as pictures is switched off in the settings.',
    });
    // without a provider: the request, with its pictures next to it in the folder
    selectNamed('ohne anbieter');
    await settle();
    api.loads[api.loads.length - 1].resolve(
      result({
        targetName: 'ohne anbieter',
        stages: { ...result().stages, visualStyle: { state: 'needsAi' } },
        artefacts: ['notes', 'transcript', 'visualStyleRequest'],
      }),
    );
    await settle();
    api.reads[api.reads.length - 1].resolve('# Request');
    await settle();
    expect(api.reads[api.reads.length - 1].kind).toBe('visualStyleRequest');
    expect(store.editMode()).toBe('paste');
  });
});
