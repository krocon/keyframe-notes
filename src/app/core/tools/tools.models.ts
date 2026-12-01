/** Rust `tools::ToolState` (`src-tauri/src/tools/mod.rs`) – keep in sync by hand. */
export type ToolState = 'ok' | 'missing' | 'tooOld' | 'failed';

/** Rust `tools::ToolStatus`. */
export interface ToolStatus {
  readonly state: ToolState;
  readonly version: string | null;
  /** Opaque path from Rust – shown as text, never taken apart. */
  readonly path: string | null;
  /** JavaScript runtime: `deno` | `node`. */
  readonly name: string | null;
  /** The path comes from the settings. */
  readonly configured: boolean;
}

/** Rust `tools::ToolsReport`. */
export interface ToolsReport {
  readonly ytDlp: ToolStatus;
  readonly ffmpeg: ToolStatus;
  readonly jsRuntime: ToolStatus;
  /** The version date of yt-dlp is older than 90 days. */
  readonly ytDlpOutdated: boolean;
  /** The folders that were searched, in order. */
  readonly searched: readonly string[];
}

export type ToolKey = 'ytDlp' | 'ffmpeg' | 'jsRuntime';
export const TOOL_KEYS: readonly ToolKey[] = ['ytDlp', 'ffmpeg', 'jsRuntime'];
/** Without these nothing can start (the JavaScript runtime is only needed by some sites). */
export const REQUIRED_TOOLS: readonly ToolKey[] = ['ytDlp', 'ffmpeg'];
