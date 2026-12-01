import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from './app';
import { AboutApi } from './core/about/about-api';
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
      ],
    });
  });

  it('shows the title with the version and the tool status', async () => {
    const fixture = TestBed.createComponent(App);
    await fixture.whenStable();
    const el = fixture.nativeElement as HTMLElement;
    expect(el.querySelector('h1')?.textContent).toBe('Keyframe Notes');
    expect(el.querySelector('.version')?.textContent).toBe('0.1.0');
    expect(el.querySelector('app-tool-status')).not.toBeNull();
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
