import { inject, Injectable, signal } from '@angular/core';
import { AppError, toAppError } from '../error/app-error';
import { DiskAccessApi } from './disk-access-api';
import { DiskAccess } from './disk-access.models';

/**
 * Full Disk Access on macOS (root store). Without it macOS keeps the cookie store of a
 * browser from yt-dlp and asks nobody – so the window says it before a run fails on it and
 * leads to the switch in System Settings. The app never grants anything itself.
 * Taken over from Files and Folders (`features/diskaccess/disk-access.store.ts`).
 */
@Injectable({ providedIn: 'root' })
export class DiskAccessStore {
  private readonly api = inject(DiskAccessApi);
  private sequence = 0;

  private readonly _status = signal<DiskAccess | null>(null);
  private readonly _error = signal<AppError | null>(null);

  /** `null` until the first answer. */
  readonly status = this._status.asReadonly();
  /** System Settings did not open. */
  readonly error = this._error.asReadonly();

  /** Asks Rust again; a later call makes an older answer stale. Silent on errors. */
  async refresh(): Promise<void> {
    const sequence = ++this.sequence;
    let status: DiskAccess;
    try {
      status = await this.api.status();
    } catch {
      // no backend (browser) or a failed probe: claim nothing, show no hint
      status = 'unknown';
    }
    if (sequence === this.sequence) {
      this._status.set(status);
    }
  }

  async openSettings(): Promise<void> {
    this._error.set(null);
    try {
      await this.api.openSettings();
    } catch (err) {
      this._error.set(toAppError(err));
    }
  }
}
