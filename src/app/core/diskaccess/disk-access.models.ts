/**
 * Full Disk Access on macOS as Rust's probe sees it. Keep in sync with `DiskAccess` in
 * `src-tauri/src/disk_access.rs`.
 *
 * - `granted`: switched on – yt-dlp can read the cookies of a browser
 * - `denied`: off – macOS keeps the data of other apps from this app, without asking
 * - `unknown`: the probe could not tell
 * - `notNeeded`: not macOS
 */
export type DiskAccess = 'granted' | 'denied' | 'unknown' | 'notNeeded';
