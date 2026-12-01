/** Rust `about::AppInfo` (`src-tauri/src/about.rs`) – keep in sync by hand. */
export interface AppInfo {
  readonly name: string;
  readonly version: string;
  readonly crateVersion: string;
  readonly tauriVersion: string;
  /** `macos`, `windows`, `linux`, … */
  readonly os: string;
  /** `x86_64`, `aarch64`, … */
  readonly arch: string;
  readonly debug: boolean;
}
