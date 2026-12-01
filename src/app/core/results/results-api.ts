import { Injectable } from '@angular/core';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { noBackend, toAppError } from '../error/app-error';
import { ArtefactKind, EditableKind, VideoResult } from './results.models';

/** Facade for what is in the folder of a video (Rust `result.rs`). Rejects with an `AppError`. */
export abstract class ResultsApi {
  /** `null`: no folder of ours with this name. */
  abstract load(targetDir: string, targetName: string): Promise<VideoResult | null>;
  abstract read(targetDir: string, targetName: string, kind: ArtefactKind): Promise<string>;
  /** Shows the folder of a video (or the target folder) in the file manager. */
  abstract showFolder(targetDir: string, targetName: string | null): Promise<void>;
  /**
   * Sorts slides out (or takes them back in), named by their numbers; nothing is deleted.
   * Like the two calls below it resolves to the folder as it is afterwards and rejects with
   * `job_busy` while a job runs.
   */
  abstract setSlidesExcluded(
    targetDir: string,
    targetName: string,
    numbers: readonly number[],
    excluded: boolean,
  ): Promise<VideoResult | null>;
  /** Writes the notes again from the slides and the transcript – also over edited notes. */
  abstract rewriteNotes(targetDir: string, targetName: string): Promise<VideoResult | null>;
  /** Hands an edited text back to the runs: the next one may write it again. */
  abstract release(
    targetDir: string,
    targetName: string,
    kind: EditableKind,
  ): Promise<VideoResult | null>;
  /** Saves a text the user edited or pasted, named by kind. */
  abstract save(
    targetDir: string,
    targetName: string,
    kind: EditableKind,
    text: string,
  ): Promise<VideoResult | null>;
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

  setSlidesExcluded(
    targetDir: string,
    targetName: string,
    numbers: readonly number[],
    excluded: boolean,
  ): Promise<VideoResult | null> {
    return call('set_slides_excluded', { targetDir, targetName, numbers, excluded });
  }

  rewriteNotes(targetDir: string, targetName: string): Promise<VideoResult | null> {
    return call('rewrite_notes', { targetDir, targetName });
  }

  release(targetDir: string, targetName: string, kind: EditableKind): Promise<VideoResult | null> {
    return call('release_artefact', { targetDir, targetName, kind });
  }

  save(
    targetDir: string,
    targetName: string,
    kind: EditableKind,
    text: string,
  ): Promise<VideoResult | null> {
    return call('save_artefact', { targetDir, targetName, kind, text });
  }
}
