import { AppError, describeAppError } from '../../core/error/app-error';
import {
  JobEvent,
  Progress,
  RowCheck,
  RowInput,
  StageId,
  StageState,
} from '../../core/jobs/jobs.models';
import { VIDEOS_TEXTS } from './videos-texts';

/** One row of the list. Pure data – everything shown is derived from it. */
export interface VideoRow {
  readonly id: string;
  /** The URL as typed – or, for a file, the opaque text Rust handed out for it. */
  readonly url: string;
  /** The source is a video file the user picked in the dialog (its text cannot be edited). */
  readonly file: boolean;
  readonly targetName: string;
  readonly title: string | null;
  readonly durationSeconds: number | null;
  /** What Rust said about URL, name and folder (for exactly this url and name). */
  readonly check: RowCheck | null;
  /** The stage the running job works on. */
  readonly running: StageId | null;
  readonly progress: Progress | null;
  /** How the stages of the last run ended. */
  readonly stages: Readonly<Partial<Record<StageId, StageState>>>;
  readonly error: { readonly stage: StageId; readonly error: AppError } | null;
  /** Part of the running job. */
  readonly inJob: boolean;
  readonly cancelled: boolean;
}

export function newRow(id: string, url = '', targetName = '', file = false): VideoRow {
  return {
    id,
    url,
    file,
    targetName,
    title: null,
    durationSeconds: null,
    check: null,
    running: null,
    progress: null,
    stages: {},
    error: null,
    inJob: false,
    cancelled: false,
  };
}

/** A row nobody typed into does not count. */
export function isBlank(row: VideoRow): boolean {
  return row.url.trim() === '' && row.targetName.trim() === '';
}

/** What Rust gets as the source: a URL without the blanks around it, a file exactly as it is. */
export function sourceOf(row: VideoRow): string {
  return row.file ? row.url : row.url.trim();
}

export function toInput(row: VideoRow): RowInput {
  return { id: row.id, url: sourceOf(row), targetName: row.targetName };
}

/** The check belongs to the row as it is now. */
export function checkFits(row: VideoRow, input: RowInput): boolean {
  return sourceOf(row) === input.url && row.targetName === input.targetName;
}

export const STATUS_KINDS = [
  'blank',
  'ready',
  'invalid',
  'waiting',
  'running',
  'done',
  'needsAi',
  'error',
  'cancelled',
] as const;
export type StatusKind = (typeof STATUS_KINDS)[number];

export interface RowStatus {
  readonly kind: StatusKind;
  readonly text: string;
  /** What the program said about a failure – foreign text, shown as a tooltip only. */
  readonly detail?: string;
}

function checkProblem(check: RowCheck): string | null {
  const s = VIDEOS_TEXTS.status;
  switch (check.urlReason) {
    case null:
      break;
    case 'empty':
      return s.urlEmpty;
    case 'scheme':
      return s.urlScheme;
    case 'credentials':
      return s.urlCredentials;
    case 'tooLong':
      return s.urlTooLong;
    case 'fileMissing':
      return s.fileMissing;
    default:
      return s.urlInvalid;
  }
  const t = check.targetReason;
  if (t === null) {
    return null;
  }
  if (typeof t === 'object') {
    return t.name === 'empty' ? s.nameEmpty : s.nameInvalid;
  }
  switch (t) {
    case 'duplicate':
      return s.nameDuplicate;
    case 'exists':
      return s.targetExists;
    case 'manifest':
      return s.targetManifest;
    case 'dirMissing':
      return s.targetDirMissing;
  }
}

/** What the column "Stage" says about a row. */
export function rowStatus(row: VideoRow): RowStatus {
  const t = VIDEOS_TEXTS;
  if (row.running) {
    return { kind: 'running', text: t.stages[row.running] };
  }
  if (row.inJob && !row.error && Object.keys(row.stages).length === 0) {
    return { kind: 'waiting', text: t.status.waiting };
  }
  if (row.error) {
    const { stage, error } = row.error;
    const why = describeAppError(error);
    const said = error.message.trim();
    return {
      kind: 'error',
      text: t.failedAt(t.stages[stage], why),
      // what the program said, e.g. the last line of yt-dlp – nothing when it adds nothing
      ...(said && said !== why ? { detail: said } : {}),
    };
  }
  if (row.cancelled) {
    return { kind: 'cancelled', text: t.status.cancelled };
  }
  if (row.stages.remakePrompt !== undefined && !row.inJob) {
    const needsAi = Object.values(row.stages).includes('needsAi');
    return needsAi
      ? { kind: 'needsAi', text: t.status.needsAi }
      : { kind: 'done', text: t.status.done };
  }
  if (isBlank(row)) {
    return { kind: 'blank', text: '' };
  }
  if (row.check) {
    const problem = checkProblem(row.check);
    if (problem) {
      return { kind: 'invalid', text: problem };
    }
    if (row.check.targetState === 'resume') {
      return { kind: 'ready', text: t.status.resume };
    }
    return { kind: 'ready', text: t.status.ready };
  }
  return { kind: 'blank', text: '' };
}

/** The percentage of the bar, `null` = no bar; `-1` = busy without a number. */
export function rowPercent(row: VideoRow): number | null {
  if (row.running) {
    const f = row.progress?.fraction;
    return f === null || f === undefined ? -1 : Math.round(Math.min(1, Math.max(0, f)) * 100);
  }
  return null;
}

/** The rows a start would run: checked, fine, and unchanged since the check. */
export function startable(rows: readonly VideoRow[]): VideoRow[] {
  return rows.filter((r) => !isBlank(r) && r.check?.ok === true);
}

export function counts(rows: readonly VideoRow[]): { videos: number; invalid: number } {
  const filled = rows.filter((r) => !isBlank(r));
  return {
    videos: filled.length,
    invalid: filled.filter((r) => r.check !== null && !r.check.ok).length,
  };
}

/** A row after an event of the job. */
export function applyEvent(row: VideoRow, e: Extract<JobEvent, { type: 'row' }>): VideoRow {
  let next: VideoRow = {
    ...row,
    title: e.title ?? row.title,
    durationSeconds: e.durationSeconds ?? row.durationSeconds,
  };
  if (e.suggestedName && next.targetName.trim() === '') {
    next = { ...next, targetName: e.suggestedName, check: null };
  }
  if (e.state === 'running') {
    return { ...next, running: e.stage, progress: e.progress ?? next.progress };
  }
  next = {
    ...next,
    running: null,
    progress: null,
    stages: { ...next.stages, [e.stage]: e.state },
  };
  if (e.error && !next.error) {
    next = { ...next, error: { stage: e.stage, error: e.error } };
  }
  return next;
}

/** `24:28`, from one hour on `1:07:05`. */
export function clock(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) {
    return '';
  }
  const s = Math.floor(seconds);
  const two = (n: number) => String(n).padStart(2, '0');
  return s >= 3600
    ? `${Math.floor(s / 3600)}:${two(Math.floor((s % 3600) / 60))}:${two(s % 60)}`
    : `${two(Math.floor(s / 60))}:${two(s % 60)}`;
}
