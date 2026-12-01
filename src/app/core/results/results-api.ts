import { Injectable } from '@angular/core';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { noBackend, toAppError } from '../error/app-error';
import { ArtefactKind, VideoResult } from './results.models';

/** Facade for what is in the folder of a video (Rust `result.rs`). Rejects with an `AppError`. */
export abstract class ResultsApi {
  /** `null`: no folder of ours with this name. */
  abstract load(targetDir: string, targetName: string): Promise<VideoResult | null>;
  abstract read(targetDir: string, targetName: string, kind: ArtefactKind): Promise<string>;
  /** Shows the folder of a video (or the target folder) in the file manager. */
  abstract showFolder(targetDir: string, targetName: string | null): Promise<void>;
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
export class TauriResultsApi extends ResultsApi {
  load(targetDir: string, targetName: string): Promise<VideoResult | null> {
    return call('load_result', { targetDir, targetName });
  }

  read(targetDir: string, targetName: string, kind: ArtefactKind): Promise<string> {
    return call('read_artefact', { targetDir, targetName, kind });
  }

  showFolder(targetDir: string, targetName: string | null): Promise<void> {
    return call('show_target_folder', { targetDir, targetName });
  }
}
