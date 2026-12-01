import { Injectable } from '@angular/core';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { noBackend, toAppError } from '../error/app-error';
import { AppInfo } from './about.models';

/** Facade for the data about the app (Rust `about.rs`). Rejects with an `AppError`. */
export abstract class AboutApi {
  abstract getAppInfo(): Promise<AppInfo>;
}

@Injectable()
export class TauriAboutApi extends AboutApi {
  async getAppInfo(): Promise<AppInfo> {
    if (!isTauri()) {
      throw noBackend();
    }
    try {
      return await invoke<AppInfo>('get_app_info');
    } catch (err) {
      throw toAppError(err);
    }
  }
}
