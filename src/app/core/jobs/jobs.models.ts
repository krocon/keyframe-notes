import { AppError } from '../error/app-error';

/** Rust `manifest::StageId` – keep in sync by hand. */
export const STAGE_IDS = [
  'probe',
  'download',
  'transcript',
  'slides',
  'notes',
  'slideReview',
  'summary',
  'visualStyle',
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
  /** A URL – or the opaque text of a file the user picked in the dialog of the system. */
  readonly url: string;
  readonly targetName: string;
}

/**
 * Rust `ytdlp::Browser` – the browsers yt-dlp can read cookies from. Keep in sync by hand.
 * The values are what Rust expects; the names are proper names and are shown as they are.
 */
export const COOKIE_BROWSERS = [
  'brave',
  'chrome',
  'chromium',
  'edge',
  'firefox',
  'opera',
  'safari',
  'vivaldi',
] as const;
export type CookieBrowser = (typeof COOKIE_BROWSERS)[number];
export const COOKIE_BROWSER_NAMES: Readonly<Record<CookieBrowser, string>> = {
  brave: 'Brave',
  chrome: 'Chrome',
  chromium: 'Chromium',
  edge: 'Edge',
  firefox: 'Firefox',
  opera: 'Opera',
  safari: 'Safari',
  vivaldi: 'Vivaldi',
};

/**
 * Rust `jobs::JobSpec` – the window names rows and, for a sign-in, one browser out of a fixed
 * list; never programs or arguments.
 */
export type JobSpec =
  | {
      readonly kind: 'suggestNames';
      readonly rows: readonly { id: string; url: string }[];
      /** `null`: yt-dlp reads no cookies. */
      readonly cookiesBrowser: CookieBrowser | null;
    }
  | {
      readonly kind: 'process';
      readonly targetDir: string;
      readonly rows: readonly RowInput[];
      readonly cookiesBrowser: CookieBrowser | null;
    };

/** Rust `urls::UrlReason`. */
export type UrlReason =
  'empty' | 'invalid' | 'scheme' | 'noHost' | 'credentials' | 'tooLong' | 'fileMissing';
/** Rust `sources::RowKind`. */
export type SourceKind = 'url' | 'file';

/** Rust `sources::PickedFile` – a video file the user chose in the dialog of the system. */
export interface PickedFile {
  /** Opaque text from Rust: handed back as the source of the row, never taken apart. */
  readonly path: string;
  readonly title: string;
  /** A target name from the file name; empty when nothing usable is left. */
  readonly suggestedName: string;
}
/** Rust `target::NameReason`. */
export type NameReason =
  'empty' | 'character' | 'dots' | 'control' | 'reserved' | 'tooLong' | 'edge';
/** Rust `target::TargetReason`. */
export type TargetReason =
  { readonly name: NameReason } | 'duplicate' | 'exists' | 'manifest' | 'dirMissing';
/** Rust `target::TargetState`. */
export type TargetState = 'new' | 'resume' | 'foreign';

/** Rust `sources::Picked` – what the file dialog gave. */
export interface Picked {
  readonly files: readonly PickedFile[];
  /** Chosen, but not taken: no video file, or more than the list holds. */
  readonly skipped: number;
}

/** Rust `target::RowCheck`. */
export interface RowCheck {
  readonly id: string;
  readonly url: string | null;
  readonly kind: SourceKind | null;
  readonly urlReason: UrlReason | null;
  readonly targetReason: TargetReason | null;
  readonly targetState: TargetState | null;
  readonly ok: boolean;
}

/** Rust `urls::MAX_URLS` – the rows Rust checks at once; a longer list is not checked at all. */
export const MAX_ROWS = 200;

/** Rust `urls::UrlLines`. */
export interface UrlLines {
  readonly urls: readonly string[];
  readonly skipped: number;
}

/**
 * Rust `urls::DropInput` – what a drag from a browser carried, as the window read it. All of
 * it is text from some web page; Rust checks every part. Keep in sync by hand.
 */
export interface DropInput {
  /** `text/uri-list` as it came. */
  readonly uriList: string;
  /** `text/plain` as it came. */
  readonly plain: string;
  /** Addresses with a title next to them (`text/x-moz-url`, the anchors of `text/html`). */
  readonly named: readonly NamedLink[];
}
/** Rust `urls::NamedLink`. */
export interface NamedLink {
  readonly url: string;
  readonly title: string;
}
/** Rust `urls::DroppedLink`. */
export interface DroppedLink {
  /** The URL as Rust normalised it. */
  readonly url: string;
  /** Empty when the drag carried no title that held up. */
  readonly title: string;
  /** A target name from the title; empty without a title. */
  readonly suggestedName: string;
}
/** Rust `urls::DroppedLinks`. */
export interface DroppedLinks {
  readonly links: readonly DroppedLink[];
  readonly skipped: number;
}
