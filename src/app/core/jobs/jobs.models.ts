import { AppError } from '../error/app-error';

/** Rust `manifest::StageId` – keep in sync by hand. */
export const STAGE_IDS = [
  'probe',
  'download',
  'transcript',
  'slides',
  'notes',
  'summary',
  'remakePrompt',
] as const;
export type StageId = (typeof STAGE_IDS)[number];

/** Rust `manifest::StageState`. */
export type StageState =
  'pending' | 'running' | 'done' | 'missing' | 'skipped' | 'needsAi' | 'failed';

/** Rust `pipeline::Progress`. */
export interface Progress {
  /** 0–1, `null` = unknown. */
  readonly fraction: number | null;
  readonly bytesDone?: number;
  readonly bytesTotal?: number;
  readonly rateBps?: number;
}

/** Rust `jobs::JobEnd`. */
export type JobEnd = 'done' | 'doneWithErrors' | 'cancelled' | 'failed';

/** Rust `jobs::JobEvent`. */
export type JobEvent =
  | {
      readonly type: 'row';
      readonly rowId: string;
      readonly stage: StageId;
      readonly state: StageState;
      readonly progress?: Progress;
      readonly title?: string;
      readonly durationSeconds?: number;
      readonly suggestedName?: string;
      readonly error?: AppError;
    }
  | { readonly type: 'done'; readonly state: JobEnd; readonly error?: AppError };

/** Rust `target::RowInput`. */
export interface RowInput {
  readonly id: string;
  readonly url: string;
  readonly targetName: string;
}

/** Rust `jobs::JobSpec` – the window names rows, never programs or arguments. */
export type JobSpec =
  | { readonly kind: 'suggestNames'; readonly rows: readonly { id: string; url: string }[] }
  | { readonly kind: 'process'; readonly targetDir: string; readonly rows: readonly RowInput[] };

/** Rust `urls::UrlReason`. */
export type UrlReason = 'empty' | 'invalid' | 'scheme' | 'noHost' | 'credentials' | 'tooLong';
/** Rust `target::NameReason`. */
export type NameReason =
  'empty' | 'character' | 'dots' | 'control' | 'reserved' | 'tooLong' | 'edge';
/** Rust `target::TargetReason`. */
export type TargetReason =
  { readonly name: NameReason } | 'duplicate' | 'exists' | 'manifest' | 'dirMissing';
/** Rust `target::TargetState`. */
export type TargetState = 'new' | 'resume' | 'foreign';

/** Rust `target::RowCheck`. */
export interface RowCheck {
  readonly id: string;
  readonly url: string | null;
  readonly urlReason: UrlReason | null;
  readonly targetReason: TargetReason | null;
  readonly targetState: TargetState | null;
  readonly ok: boolean;
}

/** Rust `urls::UrlLines`. */
export interface UrlLines {
  readonly urls: readonly string[];
  readonly skipped: number;
}
