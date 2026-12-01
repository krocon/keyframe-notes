import { Injectable } from '@angular/core';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { noBackend, toAppError } from '../error/app-error';
import { ToolsReport } from './tools.models';

/**
 * Facade for the external programs (Rust `tools/`). The frontend never names a program, a
 * path to one or an argument – it only asks what Rust found. Rejects with an `AppError`.
 */
export abstract class ToolsApi {
  /** Looks for yt-dlp, ffmpeg and a JavaScript runtime; runs only their `--version`. */
  abstract status(): Promise<ToolsReport>;
}

@Injectable()
export class TauriToolsApi extends ToolsApi {
  async status(): Promise<ToolsReport> {
    if (!isTauri()) {
      throw noBackend();
    }
    try {
      return await invoke<ToolsReport>('tool_status');
    } catch (err) {
      throw toAppError(err);
    }
  }
}
