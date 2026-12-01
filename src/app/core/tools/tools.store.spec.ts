import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import { FakeToolsApi, MISSING, report, tool } from '../../../testing/fake-tools-api';
import { ToolsApi } from './tools-api';
import { ToolsStore } from './tools.store';

describe('ToolsStore', () => {
  let api: FakeToolsApi;
  let store: ToolsStore;

  beforeEach(() => {
    api = new FakeToolsApi();
    TestBed.configureTestingModule({ providers: [{ provide: ToolsApi, useValue: api }] });
    store = TestBed.inject(ToolsStore);
  });

  it('is not ready before Rust answered', () => {
    expect(store.report()).toBeNull();
    expect(store.ready()).toBe(false);
    expect(store.loading()).toBe(false);
  });

  it('is ready when yt-dlp and ffmpeg answered – the runtime is optional', async () => {
    const done = store.refresh();
    expect(store.loading()).toBe(true);
    api.calls[0].resolve(report({ jsRuntime: MISSING }));
    await done;
    expect(store.loading()).toBe(false);
    expect(store.ready()).toBe(true);
    expect(store.unusable()).toEqual([]);
  });

  it('names the required tools that cannot be used', async () => {
    const done = store.refresh();
    api.calls[0].resolve(
      report({ ytDlp: MISSING, ffmpeg: tool({ state: 'failed', version: null }) }),
    );
    await done;
    expect(store.ready()).toBe(false);
    expect(store.unusable()).toEqual(['ytDlp', 'ffmpeg']);
  });

  it('keeps the error and drops the old report', async () => {
    let done = store.refresh();
    api.calls[0].resolve(report());
    await done;
    done = store.refresh();
    api.calls[1].reject({ code: 'internal', message: 'worker gone', path: null });
    await done;
    expect(store.report()).toBeNull();
    expect(store.error()?.code).toBe('internal');
    expect(store.ready()).toBe(false);
    expect(store.loading()).toBe(false);
  });

  it('drops an answer that a newer request overtook', async () => {
    const first = store.refresh();
    const second = store.refresh();
    api.calls[1].resolve(report({ ytDlp: tool({ version: 'new' }) }));
    await second;
    api.calls[0].resolve(report({ ytDlp: MISSING }));
    await first;
    expect(store.report()?.ytDlp.version).toBe('new');
    expect(store.ready()).toBe(true);
    expect(store.loading()).toBe(false);
  });
});
