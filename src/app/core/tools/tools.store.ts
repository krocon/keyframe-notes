import { computed, inject, Injectable, signal } from '@angular/core';
import { AppError, toAppError } from '../error/app-error';
import { ToolsApi } from './tools-api';
import { REQUIRED_TOOLS, ToolKey, ToolsReport } from './tools.models';

/**
 * What Rust found of yt-dlp, ffmpeg and the JavaScript runtime (root: one answer for the
 * whole window). Nothing may start while a required tool is missing ({@link ready}).
 */
@Injectable({ providedIn: 'root' })
export class ToolsStore {
  private readonly api = inject(ToolsApi);
  private sequence = 0;

  private readonly _report = signal<ToolsReport | null>(null);
  private readonly _error = signal<AppError | null>(null);
  private readonly _loading = signal(false);

  readonly report = this._report.asReadonly();
  readonly error = this._error.asReadonly();
  readonly loading = this._loading.asReadonly();

  /** The required tools that cannot be used (missing or not answering). */
  readonly unusable = computed<readonly ToolKey[]>(() => {
    const r = this._report();
    return r ? REQUIRED_TOOLS.filter((k) => r[k].state !== 'ok') : [];
  });

  /** yt-dlp and ffmpeg were found and answered. */
  readonly ready = computed(() => this._report() !== null && this.unusable().length === 0);

  /** Asks Rust (again). An answer that a newer request overtook is dropped. */
  async refresh(): Promise<void> {
    const mine = ++this.sequence;
    this._loading.set(true);
    try {
      const report = await this.api.status();
      if (mine !== this.sequence) {
        return;
      }
      this._report.set(report);
      this._error.set(null);
    } catch (err) {
      if (mine !== this.sequence) {
        return;
      }
      this._report.set(null);
      this._error.set(toAppError(err));
    }
    this._loading.set(false);
  }
}
