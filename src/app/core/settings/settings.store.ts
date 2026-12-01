import { effect, inject, Injectable, signal } from '@angular/core';
import { AppError, toAppError } from '../error/app-error';
import { setLanguage, systemLanguage } from '../i18n/i18n';
import { SettingsApi } from './settings-api';
import { DEFAULT_SETTINGS, Settings } from './settings.models';

/** The settings of the app (root). Rust owns them; this is what the window last read or wrote. */
@Injectable({ providedIn: 'root' })
export class SettingsStore {
  private readonly api = inject(SettingsApi);

  private readonly _settings = signal<Settings>(DEFAULT_SETTINGS);
  private readonly _problems = signal<readonly string[]>([]);
  private readonly _error = signal<AppError | null>(null);
  private readonly _loaded = signal(false);

  readonly settings = this._settings.asReadonly();
  /** What was wrong with the file (`invalid`, `newer`, a section that was reset). */
  readonly problems = this._problems.asReadonly();
  readonly error = this._error.asReadonly();
  readonly loaded = this._loaded.asReadonly();

  constructor() {
    // the language of the window follows the setting
    effect(() => {
      const lang = this._settings().ui.language;
      setLanguage(lang === 'system' ? systemLanguage() : lang);
    });
  }

  async load(): Promise<void> {
    try {
      const file = await this.api.load();
      this._settings.set(file.settings);
      this._problems.set(file.problems);
      this._error.set(null);
    } catch (err) {
      this._error.set(toAppError(err));
    }
    this._loaded.set(true);
  }

  /** Saves; the store then holds what Rust wrote. Rejects with an `AppError`. */
  async save(settings: Settings): Promise<void> {
    try {
      this._settings.set(await this.api.save(settings));
      this._error.set(null);
    } catch (err) {
      const e = toAppError(err);
      this._error.set(e);
      throw e;
    }
  }

  /** The model file changed through the dialog of the system (Rust saved it already). */
  setWhisperModel(modelPath: string): void {
    this._settings.update((s) => ({ ...s, whisper: { modelPath } }));
  }

  /** The target folder changed through the dialog of the system (Rust saved it already). */
  setTargetDir(dir: string): void {
    this._settings.update((s) => ({ ...s, target: { dir } }));
  }
}
