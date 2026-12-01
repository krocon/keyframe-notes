import { Injectable } from '@angular/core';
import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { noBackend, toAppError } from '../error/app-error';
import {
  DropInput,
  DroppedLinks,
  JobEvent,
  JobSpec,
  Picked,
  RowCheck,
  RowInput,
  UrlLines,
} from './jobs.models';

/**
 * Facade for the list check and the jobs (Rust `target.rs`, `jobs.rs`). `targetDir` is the
 * opaque string Rust handed out before. Rejects with an `AppError`.
 */
export abstract class JobsApi {
  /** Checks the rows without the network. */
  abstract checkRows(targetDir: string, rows: readonly RowInput[]): Promise<RowCheck[]>;
  /** The URLs in a text (for "paste from the clipboard"). */
  abstract parseUrlLines(text: string): Promise<UrlLines>;
  /**
   * The links in what was dragged onto the window: checked, each with the target name its
   * title suggests. Without the network.
   */
  abstract parseDroppedLinks(drop: DropInput): Promise<DroppedLinks>;
  /**
   * The file dialog of the system for video files of this machine; no files when it was
   * cancelled. Only files that came through here are accepted as the source of a row.
   */
  abstract pickVideoFiles(): Promise<Picked>;
  /** Starts a job; `onEvent` gets its events, the last one is `done`. Resolves to the job id. */
  abstract start(spec: JobSpec, onEvent: (event: JobEvent) => void): Promise<number>;
  abstract cancel(jobId: number): Promise<void>;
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
export class TauriJobsApi extends JobsApi {
  checkRows(targetDir: string, rows: readonly RowInput[]): Promise<RowCheck[]> {
    return call('check_rows', { targetDir, rows });
  }

  parseUrlLines(text: string): Promise<UrlLines> {
    return call('parse_url_lines', { text });
  }

  parseDroppedLinks(drop: DropInput): Promise<DroppedLinks> {
    return call('parse_dropped_links', { drop });
  }

  pickVideoFiles(): Promise<Picked> {
    return call('pick_video_files');
  }

  start(spec: JobSpec, onEvent: (event: JobEvent) => void): Promise<number> {
    if (!isTauri()) {
      return Promise.reject(noBackend());
    }
    const channel = new Channel<JobEvent>();
    channel.onmessage = onEvent;
    return call('start_job', { spec, channel });
  }

  cancel(jobId: number): Promise<void> {
    return call('cancel_job', { jobId });
  }
}
