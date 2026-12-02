import { CUSTOM_ELEMENTS_SCHEMA } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import { JobsApi } from '../../core/jobs/jobs-api';
import { ClipboardApi } from '../../core/os/clipboard';
import { ResultsApi } from '../../core/results/results-api';
import { SettingsApi } from '../../core/settings/settings-api';
import { DEFAULT_SETTINGS } from '../../core/settings/settings.models';
import { SettingsStore } from '../../core/settings/settings.store';
import { ToolsApi } from '../../core/tools/tools-api';
import { ToolsStore } from '../../core/tools/tools.store';
import { EDITOR_LOADER } from '../../shared/text-view/text-view';
import { FakeClipboardApi } from '../../../testing/fake-clipboard-api';
import { FakeJobsApi } from '../../../testing/fake-jobs-api';
import { FakeResultsApi, result } from '../../../testing/fake-results-api';
import { FakeSettingsApi } from '../../../testing/fake-settings-api';
import { FakeToolsApi, report } from '../../../testing/fake-tools-api';
import { VideosStore } from '../videos/videos.store';
import { ResultView } from './result-view';
import { ResultStore } from './result.store';
import { SlideGrid } from './slide-grid';
import { SlideTable } from './slide-table';

describe('ResultView', () => {
  let api: FakeResultsApi;
  let jobs: FakeJobsApi;
  let store: ResultStore;
  let fixture: ComponentFixture<ResultView>;
  let el: HTMLElement;

  const tick = () => new Promise<void>((r) => setTimeout(r));
  async function settle(): Promise<void> {
    await fixture.whenStable();
    await tick();
    await fixture.whenStable();
  }

  const button = (text: string) =>
    [...el.querySelectorAll('button')].find((b) =>
      b.textContent?.includes(text),
    ) as HTMLButtonElement;

  async function setup(over: Parameters<typeof result>[0] = {}): Promise<void> {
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
        // no editor in tests: the plain text area stands in
        { provide: EDITOR_LOADER, useValue: () => Promise.reject(new Error('no editor')) },
      ],
    });
    // the tables draw on a grid that jsdom cannot lay out: stubs stand in
    TestBed.overrideComponent(ResultView, {
      remove: { imports: [SlideGrid, SlideTable] },
      add: { schemas: [CUSTOM_ELEMENTS_SCHEMA] },
    });
    await TestBed.inject(SettingsStore).load();
    const refreshed = TestBed.inject(ToolsStore).refresh();
    tools.calls[0].resolve(report());
    await refreshed;
    const videos = TestBed.inject(VideosStore);
    store = TestBed.inject(ResultStore);
    fixture = TestBed.createComponent(ResultView);
    el = fixture.nativeElement as HTMLElement;
    videos.setName(videos.rows()[0].id, 'name');
    videos.select(videos.rows()[0].id);
    await settle();
    api.folder = result(over);
    api.loads[api.loads.length - 1].resolve(api.folder);
    await settle();
  }

  beforeEach(() => TestBed.resetTestingModule());

  it('says what the program said when the run of the selected row failed', async () => {
    await setup();
    expect(el.querySelector('.failure')).toBeNull();
    const videos = TestBed.inject(VideosStore);
    const id = videos.rows()[0].id;
    videos.setUrl(id, 'https://a.example');
    jobs.answer();
    await settle();
    await videos.start();
    const said = 'ERROR: could not find chrome cookies database in "/Users/x/Chrome"';
    jobs.emit({
      type: 'row',
      rowId: id,
      stage: 'probe',
      state: 'failed',
      error: { code: 'download_failed', message: said, path: null },
    });
    jobs.emit({ type: 'done', state: 'doneWithErrors' });
    await settle();
    const box = el.querySelector('.failure') as HTMLElement;
    expect(box.querySelector('.problem')?.textContent).toBe(
      'Looking up: The video could not be loaded.',
    );
    expect(box.querySelector('.said')?.textContent).toBe(said);
    // the next run starts clean
    jobs.answer();
    await settle();
    await videos.start();
    await settle();
    expect(el.querySelector('.failure')).toBeNull();
  });

  it('shows the slides as a table or as a grid, and says how many are left', async () => {
    await setup();
    const radios = [...el.querySelectorAll<HTMLButtonElement>('[role=radio]')];
    expect(radios.map((r) => [r.textContent?.trim(), r.getAttribute('aria-checked')])).toEqual([
      ['Table', 'true'],
      ['Grid', 'false'],
    ]);
    expect(el.querySelector('[role=radiogroup]')?.getAttribute('aria-label')).toBeTruthy();
    expect(el.querySelector('app-slide-table')).not.toBeNull();
    expect(el.querySelector('.count')?.textContent).toBe('2 slides');
    // only the grid sorts out – the table has no such button
    expect(button('Sort out')).toBeUndefined();
    radios[1].click();
    await settle();
    expect(el.querySelector('app-slide-grid')).not.toBeNull();
    expect(el.querySelector('app-slide-table')).toBeNull();
    expect(el.textContent).toContain('Nothing is deleted.');
    // no tile has the focus yet: the button waits
    expect(button('Sort out').disabled).toBe(true);
  });

  it('sorts the slide with the focus out and takes it back in', async () => {
    await setup();
    store.setSlidesView('grid');
    store.setCurrentSlide(store.result()!.slides[1]);
    await settle();
    button('Sort out').click();
    await settle();
    expect(api.excludedCalls).toEqual([{ numbers: [2], excluded: true }]);
    expect(el.querySelector('.count')?.textContent).toBe('1 of 2 · 1 sorted out');
    expect(button('Take back in')).toBeDefined();
    button('Take back in').click();
    await settle();
    expect(api.excludedCalls[1]).toEqual({ numbers: [2], excluded: false });
    expect(el.querySelector('.count')?.textContent).toBe('2 slides');
  });

  it('asks before it writes edited notes again', async () => {
    await setup({
      edited: ['notes'],
      slides: result().slides.map((s) => (s.n === 2 ? { ...s, excluded: true } : s)),
    });
    expect(el.textContent).toContain('no longer follow the slides');
    button('Write the notes again').click();
    await settle();
    expect(api.rewrites).toBe(0);
    expect(el.textContent).toContain('Replace the edited notes?');
    // exactly "No" – the tab "Notes" starts the same way
    (
      [...el.querySelectorAll('button')].find(
        (b) => b.textContent?.trim() === 'No',
      ) as HTMLButtonElement
    ).click();
    await settle();
    button('Write the notes again').click();
    await settle();
    button('Yes, write them again').click();
    await settle();
    expect(api.rewrites).toBe(1);
    expect(el.textContent).not.toContain('no longer follow the slides');
  });

  it('edits a text in place and saves it', async () => {
    await setup();
    store.selectTab('summary');
    await settle();
    api.reads[api.reads.length - 1].resolve('## Alt');
    await settle();
    const area = () => el.querySelector('textarea') as HTMLTextAreaElement;
    expect(area().readOnly).toBe(true);
    expect(button('Save')).toBeUndefined();
    button('Edit').click();
    await settle();
    expect(area().readOnly).toBe(false);
    expect(area().value).toBe('## Alt');
    expect(button('Edit')).toBeUndefined();
    area().value = '## Neu';
    area().dispatchEvent(new Event('input'));
    await settle();
    button('Save').click();
    await settle();
    expect(api.saved).toEqual([
      { targetDir: '/target', targetName: 'name', kind: 'summary', text: '## Neu' },
    ]);
    api.reads[api.reads.length - 1].resolve('## Neu');
    await settle();
    expect(area().readOnly).toBe(true);
    expect(el.textContent).toContain('edited by hand');
    // "Discard" leaves the file alone
    button('Edit').click();
    await settle();
    button('Discard').click();
    await settle();
    expect(api.saved).toHaveLength(1);
    expect(area().readOnly).toBe(true);
  });

  it('offers to paste an answer where only the request for the AI is', async () => {
    const needsAi = { state: 'needsAi' as const };
    await setup({
      stages: { ...result().stages, summary: needsAi, remakePrompt: needsAi },
      artefacts: ['notes', 'transcript', 'summaryRequest', 'remakeRequest'],
    });
    store.selectTab('summary');
    await settle();
    api.reads[api.reads.length - 1].resolve('# Anfrage');
    await settle();
    expect(button('Copy')).toBeDefined();
    button('Paste an answer').click();
    await settle();
    const area = el.querySelector('textarea') as HTMLTextAreaElement;
    expect(area.value).toBe('');
    expect(button('Save').disabled).toBe(true);
    area.value = 'Antwort';
    area.dispatchEvent(new Event('input'));
    await settle();
    expect(button('Save').disabled).toBe(false);
    button('Save').click();
    await settle();
    expect(api.saved[0]).toMatchObject({ kind: 'summary', text: 'Antwort' });
    // the transcript has no such button
    store.selectTab('transcript');
    await settle();
    api.reads[api.reads.length - 1].resolve('# Sprechtext');
    await settle();
    expect(button('Edit')).toBeUndefined();
    expect(button('Paste an answer')).toBeUndefined();
  });
  it('offers to hand an edited text back, and to write edited notes again in their own tab', async () => {
    await setup({ edited: ['summary', 'notes'] });
    store.selectTab('summary');
    await settle();
    api.reads[api.reads.length - 1].resolve('## Meins');
    await settle();
    button('Let the runs write this again').click();
    await settle();
    expect(api.released).toEqual(['summary']);
    expect(button('Let the runs write this again')).toBeUndefined();
    // the notes: no slide is sorted out, and still they can be written again
    store.selectTab('notes');
    await settle();
    api.reads[api.reads.length - 1].resolve('# Meine');
    await settle();
    expect(el.textContent).toContain('no longer follow the slides');
    button('Write the notes again').click();
    await settle();
    button('Yes, write them again').click();
    await settle();
    expect(api.rewrites).toBe(1);
  });

  it('chooses the view of the slides with the arrow keys', async () => {
    await setup();
    const radios = () => [...el.querySelectorAll<HTMLButtonElement>('[role=radio]')];
    expect(radios().map((r) => r.tabIndex)).toEqual([0, -1]);
    radios()[0].dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    await settle();
    expect(store.slidesView()).toBe('grid');
    expect(radios().map((r) => r.tabIndex)).toEqual([-1, 0]);
    radios()[1].dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
    await settle();
    expect(store.slidesView()).toBe('table');
  });
});
