import { Injectable } from '@angular/core';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { noBackend, toAppError } from '../error/app-error';
import { Settings, SettingsFile } from './settings.models';

/**
 * Facade for the settings, the production rules, the folder dialog and the API key (Rust
 * `settings.rs`, `secrets.rs`). The key only ever travels towards Rust. Rejects with an
 * `AppError`.
 */
export abstract class SettingsApi {
  abstract load(): Promise<SettingsFile>;
  /** Saves and resolves to what was written (every value in its range). */
  abstract save(settings: Settings): Promise<Settings>;
  abstract loadRules(): Promise<string>;
  abstract saveRules(text: string): Promise<void>;
  /** The dialog of the system; `null` when it was cancelled. The choice is remembered. */
  abstract pickTargetDir(): Promise<string | null>;
  abstract hasKey(): Promise<boolean>;
  abstract setKey(key: string): Promise<void>;
  abstract deleteKey(): Promise<void>;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw noBackend();
  }
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    throw toAppError(err);
  }
}

@Injectable()
export class TauriSettingsApi extends SettingsApi {
  load(): Promise<SettingsFile> {
    return call('load_settings');
  }

  save(settings: Settings): Promise<Settings> {
    return call('save_settings', { settings });
  }

  loadRules(): Promise<string> {
    return call('load_production_rules');
  }

  saveRules(text: string): Promise<void> {
    return call('save_production_rules', { text });
  }

  pickTargetDir(): Promise<string | null> {
    return call('pick_target_dir');
  }

  hasKey(): Promise<boolean> {
    return call('ai_key_status');
  }

  setKey(key: string): Promise<void> {
    return call('set_ai_key', { key });
  }

  deleteKey(): Promise<void> {
    return call('delete_ai_key');
  }
}
