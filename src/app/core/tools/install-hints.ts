/**
 * What the window tells the user to type into a terminal or open in a browser – shown as
 * text and copied on a button (`shared/copy-line/`). The app itself never runs, loads or
 * opens any of it. Not texts of a catalog: a command and an address are the same in every
 * language.
 *
 * Checked on 2026-12-01: the Homebrew formula `whisper.cpp` (old name `whisper-cpp`, 1.9.6)
 * installs `whisper-cli` and names the address below for the model files;
 * `ggml-large-v3-turbo.bin` has 1.6 GB there, `ggml-small.bin` 488 MB.
 */
export const INSTALL_HINTS = {
  /** macOS with Homebrew: the programs nothing starts without. */
  requiredMac: 'brew install yt-dlp ffmpeg',
  /** macOS with Homebrew: whisper.cpp with `whisper-cli`. */
  whisperMac: 'brew install whisper-cpp',
  /** Where the model files (`ggml-*.bin`) of whisper.cpp are. */
  whisperModelsUrl: 'https://huggingface.co/ggerganov/whisper.cpp/tree/main',
  /** The model the settings recommend, and a smaller one. */
  whisperModel: 'ggml-large-v3-turbo.bin',
  whisperSmallModel: 'ggml-small.bin',
} as const;
