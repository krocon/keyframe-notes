import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from './app';
import { CUSTOM_ELEMENTS_SCHEMA } from '@angular/core';
import { AboutApi } from './core/about/about-api';
import { JobsApi } from './core/jobs/jobs-api';
import { ClipboardApi } from './core/os/clipboard';
import { ResultsApi } from './core/results/results-api';
import { SettingsApi } from './core/settings/settings-api';
import { VideoList } from './features/videos/video-list';
import { FakeClipboardApi } from '../testing/fake-clipboard-api';
import { FakeJobsApi } from '../testing/fake-jobs-api';
import { FakeResultsApi } from '../testing/fake-results-api';
import { FakeSettingsApi } from '../testing/fake-settings-api';
import { ToolsApi } from './core/tools/tools-api';
import { FakeAboutApi } from '../testing/fake-about-api';
import { FakeToolsApi } from '../testing/fake-tools-api';

describe('App', () => {
  let about: FakeAboutApi;

  beforeEach(() => {
    about = new FakeAboutApi();
    TestBed.configureTestingModule({
      providers: [
        { provide: AboutApi, useValue: about },
        { provide: ToolsApi, useValue: new FakeToolsApi() },
        { provide: SettingsApi, useValue: new FakeSettingsApi() },
        { provide: JobsApi, useValue: new FakeJobsApi() },
        { provide: ResultsApi, useValue: new FakeResultsApi() },
        { provide: ClipboardApi, useValue: new FakeClipboardApi() },
      ],
    });
    // the list brings the GuiExpert Table, which jsdom cannot lay out
    TestBed.overrideComponent(App, {
      remove: { imports: [VideoList] },
      add: { schemas: [CUSTOM_ELEMENTS_SCHEMA] },
    });
  });

  it('shows the title with the version and the tool status', async () => {
    const fixture = TestBed.createComponent(App);
    await fixture.whenStable();
    const el = fixture.nativeElement as HTMLElement;
    expect(el.querySelector('h1')?.textContent).toBe('Keyframe Notes');
    expect(el.querySelector('.version')?.textContent).toBe('0.1.0');
    expect(el.querySelector('app-tool-status')).not.toBeNull();
    expect(el.querySelector('app-video-list')).not.toBeNull();
  });

  it('shows the title without a version when there is no backend', async () => {
    about.error = { code: 'no_backend', message: 'Tauri runtime not detected', path: null };
    const fixture = TestBed.createComponent(App);
    await fixture.whenStable();
    const el = fixture.nativeElement as HTMLElement;
    expect(el.querySelector('h1')?.textContent).toBe('Keyframe Notes');
    expect(el.querySelector('.version')).toBeNull();
  });
});
