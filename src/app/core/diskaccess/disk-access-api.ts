import { Injectable } from '@angular/core';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { noBackend, toAppError } from '../error/app-error';
import { DiskAccess } from './disk-access.models';

/**
 * Facade for Full Disk Access on macOS (Rust `disk_access.rs`). The app can only look
 * whether it is granted and open its page in System Settings – granting is the user's
 * switch there. Rejects with an `AppError`. Taken over from Files and Folders
 * (`src/app/core/diskaccess/`).
 */
export abstract class DiskAccessApi {
  /** Never raises a system prompt. */
  abstract status(): Promise<DiskAccess>;
  /** Opens "Privacy & Security → Full Disk Access" (a fixed address in Rust). */
  abstract openSettings(): Promise<void>;
}

@Injectable()
export class TauriDiskAccessApi extends DiskAccessApi {
  private async call<T>(cmd: string): Promise<T> {
    if (!isTauri()) {
      throw noBackend();
    }
    try {
      return await invoke<T>(cmd);
    } catch (err) {
      throw toAppError(err);
    }
  }

  status(): Promise<DiskAccess> {
    return this.call('disk_access_status');
  }

  openSettings(): Promise<void> {
    return this.call('open_disk_access_settings');
  }
}
