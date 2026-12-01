import { JobsApi } from '../app/core/jobs/jobs-api';
import {
  DropInput,
  DroppedLinks,
  JobEvent,
  JobSpec,
  Picked,
  PickedFile,
  RowCheck,
  RowInput,
  UrlLines,
} from '../app/core/jobs/jobs.models';

export function okCheck(id: string, over: Partial<RowCheck> = {}): RowCheck {
  return {
    id,
    url: 'https://a.example/',
    kind: 'url',
    urlReason: null,
    targetReason: null,
    targetState: 'new',
    ok: true,
    ...over,
  };
}

/**
 * Test double for {@link JobsApi} – never import in production code. Checks wait until the
 * test answers them (by call index), so tests decide the order of answers; a started job is
 * driven with {@link emit}.
 */
export class FakeJobsApi extends JobsApi {
  readonly checks: {
    targetDir: string;
    rows: readonly RowInput[];
    resolve(r: RowCheck[]): void;
    reject(e: unknown): void;
  }[] = [];
  readonly started: { spec: JobSpec; onEvent: (e: JobEvent) => void }[] = [];
  readonly cancelled: number[] = [];
  lines: UrlLines = { urls: [], skipped: 0 };
  /** What the file dialog "returns". */
  picked: PickedFile[] = [];
  /** Files of the dialog that Rust did not take. */
  pickedSkipped = 0;
  startError: unknown = null;
  /** What Rust "makes" of a drop, and the drops it was asked about. */
  dropped: DroppedLinks = { links: [], skipped: 0 };
  readonly drops: DropInput[] = [];
  dropError: unknown = null;

  checkRows(targetDir: string, rows: readonly RowInput[]): Promise<RowCheck[]> {
    return new Promise((resolve, reject) => this.checks.push({ targetDir, rows, resolve, reject }));
  }

  /** Answers the newest check: every row is fine unless `over` says otherwise. */
  answer(over: Record<string, Partial<RowCheck>> = {}): void {
    const c = this.checks[this.checks.length - 1];
    c.resolve(c.rows.map((r) => okCheck(r.id, over[r.id])));
  }

  async parseUrlLines(): Promise<UrlLines> {
    return this.lines;
  }

  async parseDroppedLinks(drop: DropInput): Promise<DroppedLinks> {
    this.drops.push(drop);
    if (this.dropError) {
      throw this.dropError;
    }
    return this.dropped;
  }

  async pickVideoFiles(): Promise<Picked> {
    if (this.startError) {
      throw this.startError;
    }
    return { files: this.picked, skipped: this.pickedSkipped };
  }

  async start(spec: JobSpec, onEvent: (e: JobEvent) => void): Promise<number> {
    if (this.startError) {
      throw this.startError;
    }
    this.started.push({ spec, onEvent });
    return this.started.length;
  }

  emit(event: JobEvent, job = this.started.length - 1): void {
    this.started[job].onEvent(event);
  }

  async cancel(jobId: number): Promise<void> {
    this.cancelled.push(jobId);
  }
}
