import { ComponentFixture, TestBed } from '@angular/core/testing';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../../core/i18n/i18n';
import { ToolsApi } from '../../core/tools/tools-api';
import { ToolsReport } from '../../core/tools/tools.models';
import { FakeToolsApi, MISSING, report, tool } from '../../../testing/fake-tools-api';
import { ToolStatus } from './tool-status';

describe('ToolStatus', () => {
  let api: FakeToolsApi;
  let fixture: ComponentFixture<ToolStatus>;
  let el: HTMLElement;

  beforeEach(() => {
    api = new FakeToolsApi();
    TestBed.configureTestingModule({ providers: [{ provide: ToolsApi, useValue: api }] });
    fixture = TestBed.createComponent(ToolStatus);
    el = fixture.nativeElement as HTMLElement;
  });

  afterEach(() => setLanguage('en'));

  async function answer(r: ToolsReport, call = 0): Promise<void> {
    api.calls[call].resolve(r);
    await fixture.whenStable();
  }

  const rows = () => [...el.querySelectorAll('.row')].map((r) => r.textContent?.trim());
  const items = () => [...el.querySelectorAll('.item')].map((r) => r.textContent?.trim());

  /** While all is well the status is one line; "Details" shows the list. */
  async function expand(): Promise<void> {
    (el.querySelector('.link') as HTMLButtonElement).click();
    await fixture.whenStable();
  }

  it('asks once when it appears and says that it is searching', async () => {
    await fixture.whenStable();
    expect(api.calls.length).toBe(1);
    expect(el.querySelector('[role=status]')?.textContent).toContain('Looking for yt-dlp');
    expect(el.querySelector('button')?.disabled).toBe(true);
  });

  it('lists what was found: name, version, path', async () => {
    await answer(report());
    expect(items()).toEqual(['yt-dlp 2026.11.23', 'ffmpeg 9.1', 'deno 2.9.8']);
    expect(el.querySelector('.row')).toBeNull();
    await expand();
    const texts = rows();
    expect(texts).toHaveLength(4);
    expect(texts[3]).toContain('whisper-cli');
    expect(texts[3]).toContain('optional'); // not there, and nothing is wrong with that
    expect(texts[0]).toContain('yt-dlp');
    expect(texts[0]).toContain('2026.11.23');
    expect(texts[0]).toContain('/opt/homebrew/bin/yt-dlp');
    // the runtime that was found gives the row its name
    expect(texts[2]).toContain('deno');
    expect(el.querySelector('[role=alert]')).toBeNull();
    expect(el.querySelector('button')?.disabled).toBe(false);
  });

  it('names the speech recogniser in the one line only when it was found', async () => {
    await answer(
      report({ whisper: tool({ version: '1.9.6', path: '/opt/homebrew/bin/whisper-cli' }) }),
    );
    expect(items()).toEqual(['yt-dlp 2026.11.23', 'ffmpeg 9.1', 'deno 2.9.8', 'whisper-cli 1.9.6']);
    await expand();
    expect(rows()[3]).toContain('/opt/homebrew/bin/whisper-cli');
  });

  it('does not block on a speech recogniser that is missing or does not answer', async () => {
    await answer(report({ whisper: tool({ state: 'failed', version: null, configured: true }) }));
    // still the one line – and without the program that cannot be used
    expect(items()).toHaveLength(3);
    expect(el.querySelector('[role=alert]')).toBeNull();
    await expand();
    expect(rows()[3]).toContain('found, but it does not answer');
  });

  it('says what is missing and where it looked', async () => {
    await answer(
      report({ ytDlp: MISSING, searched: ['/opt/homebrew/bin', '/Users/ü/.local/bin'] }),
    );
    const alert = el.querySelector('[role=alert]');
    expect(alert?.textContent).toContain('Nothing can start without: yt-dlp.');
    expect([...el.querySelectorAll('.searched li')].map((l) => l.textContent)).toEqual([
      '/opt/homebrew/bin',
      '/Users/ü/.local/bin',
    ]);
    expect(rows()[0]).toContain('not found');
  });

  it('does not block on a missing JavaScript runtime, but says so in the row', async () => {
    await answer(report({ jsRuntime: MISSING }));
    expect(el.querySelector('[role=alert]')).toBeNull();
    expect(items()[2]).toBe('JavaScript runtime not found');
    await expand();
    expect(rows()[2]).toContain('JavaScript runtime');
    expect(rows()[2]).toContain('not found');
  });

  it('tells the other states apart', async () => {
    await answer(
      report({
        ytDlp: tool({ state: 'failed', version: null }),
        ffmpeg: { ...MISSING, configured: true },
        jsRuntime: tool({ state: 'tooOld', version: '1.46.3', name: 'deno' }),
        ytDlpOutdated: true,
      }),
    );
    const texts = rows();
    expect(texts[0]).toContain('does not answer');
    expect(texts[1]).toContain('path from the settings');
    expect(texts[2]).toContain('1.46.3 is too old');
    expect(el.textContent).toContain('older than 90 days');
    expect(el.querySelector('[role=alert]')?.textContent).toContain('yt-dlp, ffmpeg');
  });

  it('shows what a program printed as text, never as markup', async () => {
    await answer(
      report({ ytDlp: tool({ version: '<img src=x onerror=alert(1)>', path: '<b>x</b>' }) }),
    );
    expect(el.querySelector('img')).toBeNull();
    expect(items()[0]).toContain('<img src=x onerror=alert(1)>');
    await expand();
    expect(el.querySelector('.path b')).toBeNull();
    expect(rows()[0]).toContain('<img src=x onerror=alert(1)>');
  });

  it('searches again on the button', async () => {
    await answer(report({ ytDlp: MISSING }));
    el.querySelector('button')?.click();
    await answer(report(), 1);
    expect(api.calls.length).toBe(2);
    expect(el.querySelector('[role=alert]')).toBeNull();
  });

  it('shows an error of the backend', async () => {
    api.calls[0].reject({ code: 'no_backend', message: 'Tauri runtime not detected', path: null });
    await fixture.whenStable();
    expect(el.querySelector('[role=alert]')?.textContent).toContain(
      'desktop backend is not available',
    );
  });

  it('follows the language', async () => {
    await answer(report({ ffmpeg: MISSING }));
    setLanguage('de');
    await fixture.whenStable();
    expect(el.querySelector('h2')?.textContent).toBe('Externe Werkzeuge');
    expect(el.querySelector('[role=alert]')?.textContent).toContain(
      'Ohne diese Programme kann nichts starten: ffmpeg.',
    );
  });
});
