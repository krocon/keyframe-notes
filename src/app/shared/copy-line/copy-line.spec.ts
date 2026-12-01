import { ComponentFixture, TestBed } from '@angular/core/testing';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../../core/i18n/i18n';
import { ClipboardApi } from '../../core/os/clipboard';
import { FakeClipboardApi } from '../../../testing/fake-clipboard-api';
import { CopyLine } from './copy-line';

describe('CopyLine', () => {
  let clipboard: FakeClipboardApi;
  let fixture: ComponentFixture<CopyLine>;
  let el: HTMLElement;

  beforeEach(async () => {
    clipboard = new FakeClipboardApi();
    TestBed.configureTestingModule({ providers: [{ provide: ClipboardApi, useValue: clipboard }] });
    fixture = TestBed.createComponent(CopyLine);
    fixture.componentRef.setInput('text', 'brew install whisper-cpp');
    el = fixture.nativeElement as HTMLElement;
    await fixture.whenStable();
  });

  afterEach(() => setLanguage('en'));

  const button = () => el.querySelector('button') as HTMLButtonElement;
  const said = () => el.querySelector('[role=status]')?.textContent?.trim() ?? '';

  async function press(): Promise<void> {
    button().click();
    await fixture.whenStable();
  }

  it('shows the line and touches the clipboard only on the button', async () => {
    expect(el.querySelector('code')?.textContent).toBe('brew install whisper-cpp');
    expect(button().textContent).toContain('Copy');
    // a screen reader hears what the button copies
    expect(button().getAttribute('aria-label')).toBe('Copy: brew install whisper-cpp');
    expect(clipboard.written).toEqual([]);
    expect(said()).toBe('');
    await press();
    expect(clipboard.written).toEqual(['brew install whisper-cpp']);
    expect(said()).toBe('Copied.');
  });

  it('says so when the system refuses – the line can still be selected', async () => {
    clipboard.refuseWrite = true;
    await press();
    expect(said()).toContain('refused');
    clipboard.refuseWrite = false;
    await press();
    expect(said()).toBe('Copied.');
  });

  it('forgets "Copied." when the line changes', async () => {
    await press();
    fixture.componentRef.setInput('text', 'brew install yt-dlp ffmpeg');
    await fixture.whenStable();
    expect(said()).toBe('');
    await press();
    expect(clipboard.written.at(-1)).toBe('brew install yt-dlp ffmpeg');
  });

  it('shows the line as text, never as markup', async () => {
    fixture.componentRef.setInput('text', '<img src=x onerror=alert(1)>');
    await fixture.whenStable();
    expect(el.querySelector('img')).toBeNull();
    expect(el.querySelector('code')?.textContent).toBe('<img src=x onerror=alert(1)>');
  });

  it('follows the language', async () => {
    setLanguage('de');
    await press();
    expect(button().textContent).toContain('Kopieren');
    expect(said()).toBe('Kopiert.');
  });
});
