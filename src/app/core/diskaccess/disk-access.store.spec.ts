import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import { FakeDiskAccessApi } from '../../../testing/fake-disk-access-api';
import { DiskAccessApi } from './disk-access-api';
import { DiskAccessStore } from './disk-access.store';

describe('DiskAccessStore', () => {
  let api: FakeDiskAccessApi;
  let store: DiskAccessStore;

  beforeEach(() => {
    api = new FakeDiskAccessApi();
    TestBed.configureTestingModule({ providers: [{ provide: DiskAccessApi, useValue: api }] });
    store = TestBed.inject(DiskAccessStore);
  });

  it('knows nothing until Rust answered, and claims nothing when the probe fails', async () => {
    expect(store.status()).toBeNull();
    const first = store.refresh();
    api.calls[0].resolve('denied');
    await first;
    expect(store.status()).toBe('denied');
    const second = store.refresh();
    api.calls[1].reject({ code: 'no_backend', message: '', path: null });
    await second;
    expect(store.status()).toBe('unknown');
  });

  it('drops an answer that a later question overtook', async () => {
    const old = store.refresh();
    const fresh = store.refresh();
    api.calls[1].resolve('granted');
    await fresh;
    api.calls[0].resolve('denied');
    await old;
    expect(store.status()).toBe('granted');
  });

  it('opens System Settings and says when they did not open', async () => {
    await store.openSettings();
    expect(api.opened).toBe(1);
    expect(store.error()).toBeNull();
    api.openError = { code: 'io', message: 'System Settings did not open', path: null };
    await store.openSettings();
    expect(store.error()?.code).toBe('io');
    // the next try starts clean
    api.openError = null;
    await store.openSettings();
    expect(store.error()).toBeNull();
  });
});
