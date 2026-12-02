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
import { FakeResultsApi } from '../../../testing/fake-results-api';
import { FakeSettingsApi } from '../../../testing/fake-settings-api';
import { FakeToolsApi, report } from '../../../testing/fake-tools-api';
import { VideosStore } from '../videos/videos.store';
import { ConsentDialog } from './consent-dialog';
import { SettingsDialog } from './settings-dialog';

describe('settings', () => {
  let api: FakeSettingsApi;
  let tools: FakeToolsApi;
  let jobs: FakeJobsApi;
  let clipboard: FakeClipboardApi;

  const tick = () => new Promise<void>((r) => setTimeout(r));

  beforeEach(async () => {
    api = new FakeSettingsApi();
    api.file = { settings: { ...DEFAULT_SETTINGS, target: { dir: '/target' } }, problems: [] };
    api.rules = '- Immer Du';
    tools = new FakeToolsApi();
    jobs = new FakeJobsApi();
    clipboard = new FakeClipboardApi();
    TestBed.configureTestingModule({
      providers: [
        { provide: SettingsApi, useValue: api },
        { provide: ToolsApi, useValue: tools },
        { provide: JobsApi, useValue: jobs },
        { provide: ResultsApi, useValue: new FakeResultsApi() },
        { provide: ClipboardApi, useValue: clipboard },
        // no editor in tests: the plain text area stands in
        { provide: EDITOR_LOADER, useValue: () => Promise.reject(new Error('no editor')) },
      ],
    });
    await TestBed.inject(SettingsStore).load();
  });

  async function open(): Promise<{
    fixture: ComponentFixture<SettingsDialog>;
    el: HTMLElement;
    closed: () => number;
  }> {
    const fixture = TestBed.createComponent(SettingsDialog);
    let closed = 0;
    fixture.componentInstance.closed.subscribe(() => closed++);
    await fixture.whenStable();
    await tick();
    await fixture.whenStable();
    return { fixture, el: fixture.nativeElement as HTMLElement, closed: () => closed };
  }

  const button = (el: HTMLElement, text: string) =>
    [...el.querySelectorAll('button')].find((b) =>
      b.textContent?.includes(text),
    ) as HTMLButtonElement;

  function type(input: HTMLInputElement | HTMLTextAreaElement, value: string): void {
    input.value = value;
    input.dispatchEvent(new Event('input'));
  }

  it('shows what is set and saves a changed copy through Rust', async () => {
    const { fixture, el, closed } = await open();
    expect(el.querySelector('dialog')?.getAttribute('aria-labelledby')).toBeTruthy();
    expect((el.querySelector('textarea') as HTMLTextAreaElement).value).toBe('- Immer Du');
    expect(el.textContent).toContain('No key is stored.');
    const selects = [...el.querySelectorAll('select')];
    const provider = selects[2];
    provider.value = 'anthropic';
    provider.dispatchEvent(new Event('change'));
    type(el.querySelectorAll<HTMLInputElement>('input.wide')[1], '/opt/ffmpeg');
    type(el.querySelector('input[type=number]') as HTMLInputElement, '12');
    type(el.querySelector('textarea') as HTMLTextAreaElement, '- Immer Du\n- Kurz');
    type(el.querySelector('input[type=password]') as HTMLInputElement, ' sk-neu ');
    // nothing is written before "Save"
    expect(api.saved).toHaveLength(0);
    expect(api.key).toBeNull();
    button(el, 'Save').click();
    await tick();
    await fixture.whenStable();
    expect(api.saved).toHaveLength(1);
    expect(api.saved[0].ai.provider).toBe('anthropic');
    expect(api.saved[0].tools.ffmpegPath).toBe('/opt/ffmpeg');
    expect(api.saved[0].slides.changeThreshold).toBe(12);
    expect(api.saved[0].target.dir).toBe('/target');
    expect(api.rules).toBe('- Immer Du\n- Kurz');
    expect(api.key).toBe('sk-neu');
    expect(TestBed.inject(SettingsStore).settings().ai.provider).toBe('anthropic');
    expect(tools.calls).toHaveLength(1);
    expect(closed()).toBe(1);
  });

  const tab = (el: HTMLElement, id: string) =>
    el.querySelector(`#kn-set-tab-${id}`) as HTMLButtonElement;
  const panel = (el: HTMLElement, id: string) =>
    el.querySelector(`#kn-set-panel-${id}`) as HTMLElement;
  const openPanels = (el: HTMLElement) =>
    [...el.querySelectorAll<HTMLElement>('[role=tabpanel]')].filter((p) => !p.hidden);
  const shownRows = (p: HTMLElement) =>
    [...p.querySelectorAll<HTMLElement>('.row')].filter((r) => !r.hidden);
  const search = (el: HTMLElement) => el.querySelector('input[type=search]') as HTMLInputElement;

  it('shows one tab at a time; the arrow keys move and only the tab in use is a tab stop', async () => {
    const { fixture, el } = await open();
    const tabs = [...el.querySelectorAll<HTMLButtonElement>('[role=tab]')];
    expect(tabs.map((t) => t.textContent?.trim())).toEqual([
      'General',
      'Programs',
      'Speech recognition',
      'Slides',
      'AI',
      'Production rules',
    ]);
    expect(el.querySelector('[role=tablist]')?.getAttribute('aria-orientation')).toBe('vertical');
    expect(openPanels(el).map((p) => p.id)).toEqual(['kn-set-panel-general']);
    expect(tabs.map((t) => t.tabIndex)).toEqual([0, -1, -1, -1, -1, -1]);
    expect(tab(el, 'general').getAttribute('aria-selected')).toBe('true');
    expect(tab(el, 'general').getAttribute('aria-controls')).toBe('kn-set-panel-general');
    expect(panel(el, 'general').getAttribute('aria-labelledby')).toBe('kn-set-tab-general');

    tab(el, 'ai').click();
    await fixture.whenStable();
    expect(openPanels(el).map((p) => p.id)).toEqual(['kn-set-panel-ai']);
    expect(tabs.map((t) => t.tabIndex)).toEqual(
      [0, 0, 0, 0, 0, 0].map((_, i) => (i === 4 ? 0 : -1)),
    );

    const key = (id: string, k: string) =>
      tab(el, id).dispatchEvent(new KeyboardEvent('keydown', { key: k, cancelable: true }));
    key('ai', 'ArrowDown');
    await fixture.whenStable();
    expect(openPanels(el).map((p) => p.id)).toEqual(['kn-set-panel-rules']);
    expect(document.activeElement?.id ?? '').toMatch(/^(kn-set-tab-rules)?$/);
    key('rules', 'ArrowDown'); // wraps
    await fixture.whenStable();
    expect(tab(el, 'general').getAttribute('aria-selected')).toBe('true');
    key('general', 'ArrowUp');
    await fixture.whenStable();
    expect(tab(el, 'rules').getAttribute('aria-selected')).toBe('true');
    key('rules', 'Home');
    await fixture.whenStable();
    expect(tab(el, 'general').getAttribute('aria-selected')).toBe('true');
    key('general', 'End');
    await fixture.whenStable();
    expect(tab(el, 'rules').getAttribute('aria-selected')).toBe('true');
  });

  it('keeps what was typed in one tab while another is looked at, and saves all of it', async () => {
    const { fixture, el, closed } = await open();
    tab(el, 'tools').click();
    await fixture.whenStable();
    type(panel(el, 'tools').querySelector('input') as HTMLInputElement, '/opt/yt-dlp');
    tab(el, 'slides').click();
    await fixture.whenStable();
    type(panel(el, 'slides').querySelector('input') as HTMLInputElement, '9');
    tab(el, 'rules').click();
    await fixture.whenStable();
    type(el.querySelector('textarea') as HTMLTextAreaElement, '- Neu');
    tab(el, 'tools').click();
    await fixture.whenStable();
    expect((panel(el, 'tools').querySelector('input') as HTMLInputElement).value).toBe(
      '/opt/yt-dlp',
    );
    tab(el, 'general').click();
    await fixture.whenStable();
    button(el, 'Save').click();
    await tick();
    await fixture.whenStable();
    expect(api.saved[0].tools.ytDlpPath).toBe('/opt/yt-dlp');
    expect(api.saved[0].slides.changeThreshold).toBe(9);
    expect(api.rules).toBe('- Neu');
    expect(closed()).toBe(1);
  });

  it('finds a setting in another tab: shows that tab and only the rows that match', async () => {
    const { fixture, el } = await open();
    type(search(el), 'api key');
    await fixture.whenStable();
    expect(openPanels(el).map((p) => p.id)).toEqual(['kn-set-panel-ai']);
    expect(shownRows(panel(el, 'ai'))).toHaveLength(1);
    expect(shownRows(panel(el, 'ai'))[0].querySelector('input[type=password]')).not.toBeNull();
    expect(tab(el, 'ai').getAttribute('aria-selected')).toBe('true');
    expect(tab(el, 'ai').querySelector('.count')?.textContent).toBe('1');
    expect(tab(el, 'general').disabled).toBe(true);
    expect(el.querySelector('[aria-live]')?.textContent).toBe('1 setting found');
    // Enter goes on to the control
    search(el).dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    expect((document.activeElement as HTMLElement | null)?.getAttribute('type') ?? 'password').toBe(
      'password',
    );
    // what is typed into a found field is saved like anything else
    type(el.querySelector('input[type=password]') as HTMLInputElement, 'sk-x');
    type(search(el), '');
    await fixture.whenStable();
    // the tab stays where the search led, with all of its rows; every tab can be used again
    expect(openPanels(el).map((p) => p.id)).toEqual(['kn-set-panel-ai']);
    expect(shownRows(panel(el, 'ai'))).toHaveLength(6);
    expect(tab(el, 'general').disabled).toBe(false);
    expect(el.querySelector('.count')).toBeNull();
    button(el, 'Save').click();
    await tick();
    await fixture.whenStable();
    expect(api.key).toBe('sk-x');
  });

  it('searches several tabs at once and moves only through those with a hit', async () => {
    const { fixture, el } = await open();
    tab(el, 'slides').click();
    await fixture.whenStable();
    type(search(el), 'LANGUAGE');
    await fixture.whenStable();
    // the chosen tab has no hit: the first one with a hit is shown
    expect(openPanels(el).map((p) => p.id)).toEqual(['kn-set-panel-general']);
    expect(shownRows(panel(el, 'general'))).toHaveLength(1);
    const reachable = [...el.querySelectorAll<HTMLButtonElement>('[role=tab]')]
      .filter((t) => !t.disabled)
      .map((t) => t.id);
    expect(reachable).toEqual(['kn-set-tab-general', 'kn-set-tab-whisper', 'kn-set-tab-ai']);
    tab(el, 'general').dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowDown', cancelable: true }),
    );
    await fixture.whenStable();
    expect(openPanels(el).map((p) => p.id)).toEqual(['kn-set-panel-whisper']);
    expect(el.querySelector('[aria-live]')?.textContent).toBe('3 settings found');
  });

  it('says so when nothing matches', async () => {
    const { fixture, el } = await open();
    type(search(el), 'xyzzy');
    await fixture.whenStable();
    expect(openPanels(el)).toHaveLength(0);
    expect(el.querySelector('.empty')?.textContent).toBe('No setting matches.');
    expect(el.querySelector('[aria-live]')?.textContent).toBe('No setting matches.');
    expect([...el.querySelectorAll<HTMLButtonElement>('[role=tab]')].every((t) => t.disabled)).toBe(
      true,
    );
    type(search(el), '');
    await fixture.whenStable();
    expect(openPanels(el).map((p) => p.id)).toEqual(['kn-set-panel-general']);
    expect(el.querySelector('.empty')).toBeNull();
  });

  it('sets the model of the speech recogniser only through the dialog of the system', async () => {
    const { fixture, el } = await open();
    const model = () => el.querySelector('#kn-whisper-model') as HTMLInputElement;
    expect(model().readOnly).toBe(true);
    expect(model().value).toBe('');
    expect(button(el, 'Remove').disabled).toBe(true);
    button(el, 'Choose…').click();
    await tick();
    await fixture.whenStable();
    // Rust remembered it at once – no "Save" needed
    expect(model().value).toBe('/models/ggml-base.bin');
    expect(TestBed.inject(SettingsStore).settings().whisper.modelPath).toBe(
      '/models/ggml-base.bin',
    );
    expect(api.saved).toHaveLength(0);
    // "Save" sends the program path; whatever it carries as model path does not count
    type(el.querySelectorAll<HTMLInputElement>('input.wide')[3], '/opt/whisper-cli');
    button(el, 'Save').click();
    await tick();
    await fixture.whenStable();
    expect(api.saved[0].tools.whisperPath).toBe('/opt/whisper-cli');
    expect(TestBed.inject(SettingsStore).settings().whisper.modelPath).toBe(
      '/models/ggml-base.bin',
    );
  });

  it('says how the speech recogniser and a model are got, with lines to copy', async () => {
    const { fixture, el } = await open();
    const lines = [...el.querySelectorAll('app-copy-line')] as HTMLElement[];
    expect(lines.map((l) => l.querySelector('code')?.textContent)).toEqual([
      'brew install whisper-cpp',
      'https://huggingface.co/ggerganov/whisper.cpp/tree/main',
    ]);
    // an address is text to copy – the window opens nothing
    expect(el.querySelector('a')).toBeNull();
    expect(el.textContent).toContain('Recommended: ggml-large-v3-turbo.bin (about 1.6 GB');
    expect(el.textContent).toContain('ggml-small.bin');
    expect(clipboard.written).toEqual([]);
    lines[1].querySelector('button')?.click();
    await fixture.whenStable();
    expect(clipboard.written).toEqual(['https://huggingface.co/ggerganov/whisper.cpp/tree/main']);
    expect(api.saved).toHaveLength(0);
  });

  it('removes the model, keeps it when the dialog is cancelled, and says why a file is refused', async () => {
    const { fixture, el } = await open();
    const model = () => el.querySelector('#kn-whisper-model') as HTMLInputElement;
    button(el, 'Choose…').click();
    await tick();
    await fixture.whenStable();
    api.pickedModel = null; // the user closes the dialog of the system
    button(el, 'Choose…').click();
    await tick();
    await fixture.whenStable();
    expect(model().value).toBe('/models/ggml-base.bin');
    api.error = { code: 'invalid_settings', message: 'This is no model file', path: '/x' };
    button(el, 'Choose…').click();
    await tick();
    await fixture.whenStable();
    expect(el.querySelector('[role=alert]')?.textContent).toContain('This is no model file');
    expect(model().value).toBe('/models/ggml-base.bin');
    api.error = null;
    button(el, 'Remove').click();
    await tick();
    await fixture.whenStable();
    expect(model().value).toBe('');
    expect(api.file.settings.whisper.modelPath).toBe('');
  });

  it('never shows a stored key, only that there is one, and deletes it on request', async () => {
    api.key = 'sk-geheim';
    const { fixture, el } = await open();
    expect(el.textContent).toContain('A key is stored in the keychain of the system.');
    expect((el.querySelector('input[type=password]') as HTMLInputElement).value).toBe('');
    expect(el.innerHTML).not.toContain('sk-geheim');
    button(el, 'Delete key').click();
    await tick();
    await fixture.whenStable();
    expect(api.key).toBeNull();
    expect(el.textContent).toContain('No key is stored.');
  });

  it('stays open and says why when saving fails, and closes on Cancel without writing', async () => {
    const { fixture, el, closed } = await open();
    api.error = { code: 'invalid_settings', message: 'newer', path: null };
    button(el, 'Save').click();
    await tick();
    await fixture.whenStable();
    expect(closed()).toBe(0);
    expect(el.querySelector('[role=alert]')?.textContent).toContain('The settings are not valid.');
    button(el, 'Cancel').click();
    expect(closed()).toBe(1);
    expect(api.saved).toHaveLength(0);
  });

  it('asks what goes where before the first request to a provider', async () => {
    const settings = TestBed.inject(SettingsStore);
    await settings.save({
      ...settings.settings(),
      ai: { ...settings.settings().ai, provider: 'anthropic' },
    });
    const refreshed = TestBed.inject(ToolsStore).refresh();
    tools.calls[0].resolve(report());
    await refreshed;
    const videos = TestBed.inject(VideosStore);
    const id = videos.rows()[0].id;
    videos.setUrl(id, 'https://a.example');
    videos.setName(id, 'name');
    jobs.answer();
    await tick();
    const fixture = TestBed.createComponent(ConsentDialog);
    const el = fixture.nativeElement as HTMLElement;
    await fixture.whenStable();
    expect(el.querySelector('dialog')).toBeNull();
    await videos.start();
    await fixture.whenStable();
    expect(el.querySelector('dialog')?.textContent).toContain(
      'Anthropic API (model claude-opus-5-5)',
    );
    expect(el.querySelectorAll('li')).toHaveLength(3);
    expect(jobs.started).toHaveLength(0);
    button(el, 'Agree and start').click();
    await tick();
    await fixture.whenStable();
    expect(jobs.started).toHaveLength(1);
    expect(el.querySelector('dialog')).toBeNull();
    expect(settings.settings().ai.consent).toEqual(['anthropic']);
    expect(settings.settings().ai.consentVersion).toBe(2);
  });

  it('asks again when the consent was given for an older text, and names the pictures for the CLI', async () => {
    const settings = TestBed.inject(SettingsStore);
    // confirmed once – when the CLI only got text (version 1 of "what is sent where")
    await settings.save({
      ...settings.settings(),
      ai: {
        ...settings.settings().ai,
        provider: 'claudeCli',
        consent: ['claudeCli', 'anthropic'],
        consentVersion: 1,
      },
    });
    const refreshed = TestBed.inject(ToolsStore).refresh();
    tools.calls[0].resolve(report());
    await refreshed;
    const videos = TestBed.inject(VideosStore);
    const id = videos.rows()[0].id;
    videos.setUrl(id, 'https://a.example');
    videos.setName(id, 'name');
    jobs.answer();
    await tick();
    const fixture = TestBed.createComponent(ConsentDialog);
    const el = fixture.nativeElement as HTMLElement;
    await videos.start();
    await fixture.whenStable();
    expect(jobs.started).toHaveLength(0);
    const text = el.querySelector('dialog')?.textContent ?? '';
    expect(text).toContain('every slide small (at most 100)');
    expect(text).toContain('sends text and pictures to its own provider');
    button(el, 'Agree and start').click();
    await tick();
    await fixture.whenStable();
    expect(jobs.started).toHaveLength(1);
    // only this provider is confirmed for today's text – the old yes for the other is gone
    expect(settings.settings().ai.consent).toEqual(['claudeCli']);
    expect(settings.settings().ai.consentVersion).toBe(2);
    // pictures switched off: the dialog does not name them
    await settings.save({
      ...settings.settings(),
      ai: { ...settings.settings().ai, images: false, consent: [] },
    });
    jobs.emit({ type: 'done', state: 'done' });
    jobs.answer();
    await tick();
    await videos.start();
    await fixture.whenStable();
    expect(el.querySelector('dialog')?.textContent).not.toContain('every slide small');
  });
});
