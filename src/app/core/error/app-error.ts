import { APP_ERROR_TEXTS } from './app-error-texts';

/**
 * Error codes of Rust's `AppErrorCode` (`src-tauri/src/error.rs`) plus the two the frontend
 * adds itself: `no_backend` (opened in a browser, without Tauri) and `unknown`.
 * Keep both sides in sync by hand.
 */
export const APP_ERROR_CODES = [
  'not_found',
  'permission_denied',
  'io',
  'internal',
  'invalid_url',
  'invalid_target_name',
  'duplicate_target_name',
  'target_exists',
  'target_dir_missing',
  'tool_missing',
  'too_many',
  'job_busy',
  'cancelled',
  'download_failed',
  'sign_in_required',
  'cookies_unreadable',
  'subtitles_failed',
  'transcribe_failed',
  'slides_failed',
  'manifest_invalid',
  'manifest_newer',
  'invalid_settings',
  'keychain_unavailable',
  'ai_key_missing',
  'ai_failed',
  'ai_refused',
  'ai_truncated',
  'ai_too_large',
  'ai_unsafe_cli',
  'no_backend',
  'unknown',
] as const;
export type AppErrorCode = (typeof APP_ERROR_CODES)[number];

/** The one error shape that crosses from Rust: `{ code, message, path }`. */
export interface AppError {
  readonly code: AppErrorCode;
  /** Technical text in English from Rust – shown only in parentheses after our own text. */
  readonly message: string;
  /** An opaque path from Rust, or `null`. */
  readonly path: string | null;
}

const KNOWN_CODES = new Set<string>(APP_ERROR_CODES);

/** Normalises anything a call into Rust throws into a typed {@link AppError}. */
export function toAppError(err: unknown): AppError {
  if (typeof err === 'object' && err !== null && 'code' in err) {
    const rec = err as Record<string, unknown>;
    const code =
      typeof rec['code'] === 'string' && KNOWN_CODES.has(rec['code']) ? rec['code'] : 'unknown';
    return {
      code: code as AppErrorCode,
      message: typeof rec['message'] === 'string' ? rec['message'] : String(err),
      path: typeof rec['path'] === 'string' ? rec['path'] : null,
    };
  }
  return { code: 'unknown', message: err instanceof Error ? err.message : String(err), path: null };
}

export function noBackend(): AppError {
  return { code: 'no_backend', message: 'Tauri runtime not detected', path: null };
}

/** Short user-facing description for an error code (translated by code). */
export function describeAppError(error: AppError): string {
  return APP_ERROR_TEXTS[error.code] ?? APP_ERROR_TEXTS.unknown;
}

/**
 * The translated description of the code, followed by Rust's technical message in
 * parentheses (if it adds something) – the text for error reports.
 */
export function errorText(error: AppError): string {
  const d = describeAppError(error);
  const m = error.message.trim();
  return m && m !== d ? `${d} (${m})` : d;
}
