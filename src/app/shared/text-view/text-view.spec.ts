import { ComponentFixture, TestBed } from '@angular/core/testing';
import { describe, expect, it } from 'vitest';
import { EDITOR_LOADER, TextView } from './text-view';

describe('TextView', () => {
  async function make(loader: () => Promise<unknown>): Promise<ComponentFixture<TextView>> {
    TestBed.configureTestingModule({ providers: [{ provide: EDITOR_LOADER, useValue: loader }] });
    const fixture = TestBed.createComponent(TextView);
    fixture.componentRef.setInput('label', 'Summary');
    fixture.componentRef.setInput('value', '# Titel\n\n<img src=x onerror=alert(1)>');
    await fixture.whenStable();
    return fixture;
  }

  it('shows the text in a plain text area when the editor cannot be loaded', async () => {
    const fixture = await make(() => Promise.reject(new Error('offline')));
    const el = fixture.nativeElement as HTMLElement;
    const area = el.querySelector('textarea') as HTMLTextAreaElement;
    expect(area.value).toBe('# Titel\n\n<img src=x onerror=alert(1)>');
    expect(area.readOnly).toBe(true);
    expect(area.getAttribute('aria-label')).toBe('Summary');
    expect(el.querySelector('img')).toBeNull();
    expect(el.querySelector('editlicious-editor')).toBeNull();
  });

  it('hands the text to the editor as a property – never as markup', async () => {
    const fixture = await make(() => Promise.resolve());
    const el = fixture.nativeElement as HTMLElement;
    const editor = el.querySelector('editlicious-editor') as HTMLElement & { value: string };
    expect(editor).not.toBeNull();
    expect(editor.value).toBe('# Titel\n\n<img src=x onerror=alert(1)>');
    expect(editor.childElementCount).toBe(0);
    expect(editor.getAttribute('language')).toBe('Markdown');
    expect(editor.getAttribute('scheme')).toBe('none');
    expect(editor.hasAttribute('readonly')).toBe(true);
    expect(editor.hasAttribute('word-wrap')).toBe(true);
    fixture.componentRef.setInput('readonly', false);
    await fixture.whenStable();
    expect(editor.hasAttribute('readonly')).toBe(false);
  });

  it('fetches the text after a change and reports only the newest one', async () => {
    const fixture = await make(() => Promise.resolve());
    fixture.componentRef.setInput('readonly', false);
    await fixture.whenStable();
    const emitted: string[] = [];
    fixture.componentInstance.valueChange.subscribe((v) => emitted.push(v));
    const editor = (fixture.nativeElement as HTMLElement).querySelector(
      'editlicious-editor',
    ) as HTMLElement & {
      getValue: () => Promise<string>;
    };
    const answers: ((v: string) => void)[] = [];
    editor.getValue = () => new Promise<string>((resolve) => answers.push(resolve));
    editor.dispatchEvent(new CustomEvent('ed-change'));
    editor.dispatchEvent(new CustomEvent('ed-change'));
    answers[1]('neu');
    answers[0]('alt');
    await new Promise<void>((r) => setTimeout(r));
    expect(emitted).toEqual(['neu']);
  });

  it('reports typing in the plain text area', async () => {
    const fixture = await make(() => Promise.reject(new Error('offline')));
    fixture.componentRef.setInput('readonly', false);
    await fixture.whenStable();
    const emitted: string[] = [];
    fixture.componentInstance.valueChange.subscribe((v) => emitted.push(v));
    const area = (fixture.nativeElement as HTMLElement).querySelector(
      'textarea',
    ) as HTMLTextAreaElement;
    area.value = 'getippt';
    area.dispatchEvent(new Event('input'));
    expect(emitted).toEqual(['getippt']);
  });
});
