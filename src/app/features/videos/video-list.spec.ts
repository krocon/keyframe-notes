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
import { DiskAccessApi } from '../../core/diskaccess/disk-access-api';
import { FakeDiskAccessApi } from '../../../testing/fake-disk-access-api';
import { FakeClipboardApi } from '../../../testing/fake-clipboard-api';
import { FakeJobsApi } from '../../../testing/fake-jobs-api';
import { FakeResultsApi } from '../../../testing/fake-results-api';
import { FakeSettingsApi } from '../../../testing/fake-settings-api';
import { FakeToolsApi, report } from '../../../testing/fake-tools-api';
import { VideoList } from './video-list';
import { VideoTable } from './video-table';
import { VideosStore } from './videos.store';

describe('VideoList', () => {
  let jobs: FakeJobsApi;
  let access: FakeDiskAccessApi;
  let fixture: ComponentFixture<VideoList>;
  let el: HTMLElement;
  let store: VideosStore;

  const tick = () => new Promise<void>((r) => setTimeout(r));
  const button = (text: string) =>
    [...el.querySelectorAll('button')].find((b) =>
      b.textContent?.includes(text),
    ) as HTMLButtonElement;

  beforeEach(async () => {
    jobs = new FakeJobsApi();
    access = new FakeDiskAccessApi();
    const settings = new FakeSettingsApi();
    settings.file = {
      settings: { ...DEFAULT_SETTINGS, target: { dir: '/target ü' } },
      problems: [],
    };
    const tools = new FakeToolsApi();
    TestBed.configureTestingModule({
      providers: [
        { provide: JobsApi, useValue: jobs },
        { provide: DiskAccessApi, useValue: access },
        { provide: ClipboardApi, useValue: new FakeClipboardApi() },
        { provide: SettingsApi, useValue: settings },
        { provide: ResultsApi, useValue: new FakeResultsApi() },
        { provide: ToolsApi, useValue: tools },
      ],
    });
    // the table itself draws on a canvas-like grid that jsdom cannot lay out: a stub stands in
    TestBed.overrideComponent(VideoList, {
      remove: { imports: [VideoTable] },
      add: { schemas: [CUSTOM_ELEMENTS_SCHEMA] },
    });
    await TestBed.inject(SettingsStore).load();
    const refreshed = TestBed.inject(ToolsStore).refresh();
    tools.calls[0].resolve(report());
    await refreshed;
    store = TestBed.inject(VideosStore);
    fixture = TestBed.createComponent(VideoList);
    el = fixture.nativeElement as HTMLElement;
    await fixture.whenStable();
  });

  it('shows the target folder as text and what can be done', () => {
    expect((el.querySelector('#kn-target') as HTMLInputElement).value).toBe('/target ü');
    expect(button('Start').disabled).toBe(true);
    expect(button('Cancel').disabled).toBe(true);
    expect(button('Suggest names').disabled).toBe(true);
    expect(button('Add row').disabled).toBe(false);
    expect(el.querySelector('[role=status]')?.textContent).toContain('0 videos');
  });

  it('enables Start for a good row, locks the list while it runs and offers Cancel', async () => {
    const id = store.rows()[0].id;
    store.setUrl(id, 'https://a.example');
    store.setName(id, 'name');
    jobs.answer();
    await tick();
    await fixture.whenStable();
    expect(el.querySelector('[role=status]')?.textContent).toContain('1 video');
    expect(button('Start').disabled).toBe(false);
    button('Start').click();
    await tick();
    await fixture.whenStable();
    expect(jobs.started).toHaveLength(1);
    expect(button('Start').disabled).toBe(true);
    expect(button('Cancel').disabled).toBe(false);
    expect(button('Add row').disabled).toBe(true);
    button('Cancel').click();
    await tick();
    expect(jobs.cancelled).toEqual([1]);
    jobs.emit({ type: 'done', state: 'cancelled' });
    await fixture.whenStable();
    expect(el.querySelector('[role=status]')?.textContent).toContain(
      'A new start goes on where it stopped',
    );
    // the row is still fine: a new start goes on
    expect(button('Start').disabled).toBe(false);
    expect(button('Add row').disabled).toBe(false);
  });

  it('counts invalid rows and starts with Mod+Enter', async () => {
    const id = store.rows()[0].id;
    store.setUrl(id, 'x');
    jobs.answer({ [id]: { ok: false, url: null, urlReason: 'invalid' } });
    await tick();
    await fixture.whenStable();
    expect(el.querySelector('[role=status]')?.textContent).toContain('1 video · 1 invalid');
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', metaKey: true, bubbles: true }));
    await tick();
    expect(jobs.started).toHaveLength(0);
    store.setUrl(id, 'https://a.example');
    store.setName(id, 'n');
    jobs.answer();
    await tick();
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, bubbles: true }));
    await tick();
    expect(jobs.started).toHaveLength(1);
  });

  it('offers the browsers for a sign-in: none at first, the hint only with a choice', async () => {
    const select = el.querySelector('#kn-cookies') as HTMLSelectElement;
    expect([...select.options].map((o) => o.textContent?.trim())).toEqual([
      'none',
      'Brave',
      'Chrome',
      'Chromium',
      'Edge',
      'Firefox',
      'Opera',
      'Safari',
      'Vivaldi',
    ]);
    expect(select.value).toBe('');
    expect(el.querySelector('.sign-in .help')).toBeNull();
    select.value = 'chrome';
    select.dispatchEvent(new Event('change'));
    await fixture.whenStable();
    expect(store.cookiesBrowser()).toBe('chrome');
    expect(el.querySelector('.sign-in .help')?.textContent).toContain('keychain');
    // only a name of the list goes on
    const odd = document.createElement('option');
    odd.value = 'chrome:Profile 1';
    select.append(odd);
    select.value = odd.value;
    select.dispatchEvent(new Event('change'));
    expect(store.cookiesBrowser()).toBeNull();
    // while a job runs the choice is fixed
    const id = store.rows()[0].id;
    store.setUrl(id, 'https://a.example');
    store.setName(id, 'name');
    jobs.answer();
    await tick();
    await store.start();
    await fixture.whenStable();
    expect(select.disabled).toBe(true);
  });

  it('says up front that macOS keeps the cookies away, and leads to System Settings', async () => {
    const select = el.querySelector('#kn-cookies') as HTMLSelectElement;
    const choose = async (value: string) => {
      select.value = value;
      select.dispatchEvent(new Event('change'));
      await fixture.whenStable();
    };
    // nothing is looked at before a browser is chosen
    expect(access.calls).toHaveLength(0);
    await choose('chrome');
    expect(access.calls).toHaveLength(1);
    // until Rust answered: the plain hint, no button
    expect(el.querySelector('.sign-in .help')?.textContent).toContain('keychain');
    expect(button('Open System Settings')).toBeUndefined();
    access.calls[0].resolve('denied');
    await tick();
    await fixture.whenStable();
    const warning = el.querySelector('.sign-in .warning') as HTMLElement;
    expect(warning.textContent).toContain('Full Disk Access is off');
    // what to do about it is one hover away – and on the button
    expect(warning.title).toContain('restart the app');
    button('Open System Settings').click();
    await tick();
    expect(access.opened).toBe(1);
    // System Settings did not open: said in place of the hint
    access.openError = { code: 'io', message: 'System Settings did not open', path: null };
    button('Open System Settings').click();
    await tick();
    await fixture.whenStable();
    expect(el.querySelector('.sign-in .warning')?.textContent).toContain(
      'System Settings did not open.',
    );
    // switched on in the meantime: the next choice looks again
    await choose('firefox');
    access.calls[1].resolve('granted');
    await tick();
    await fixture.whenStable();
    expect(el.querySelector('.sign-in .warning')).toBeNull();
    expect(button('Open System Settings')).toBeUndefined();
    // no browser: no hint, and nothing is asked
    await choose('');
    expect(el.querySelector('.sign-in .help')).toBeNull();
    expect(access.calls).toHaveLength(2);
  });
});
