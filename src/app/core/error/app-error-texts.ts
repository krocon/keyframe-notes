import { translatable } from '../i18n/i18n';
import { APP_ERROR_TEXTS_DE } from './app-error-texts.de';

const EN = {
  not_found: 'The file or folder does not exist.',
  permission_denied: 'Access was denied.',
  io: 'Reading or writing failed.',
  internal: 'Something went wrong inside the app.',
  invalid_url: 'This is not a web address the app can load (only http and https).',
  invalid_target_name: 'The target name is not a valid folder name.',
  duplicate_target_name: 'This target name is used twice.',
  target_exists:
    'A folder with this name exists and does not belong to this video. It is left untouched.',
  target_dir_missing: 'The target folder does not exist.',
  tool_missing: 'A program that is needed was not found.',
  too_many: 'Too much at once.',
  job_busy: 'Another job is still running.',
  cancelled: 'Cancelled.',
  download_failed: 'The video could not be loaded.',
  sign_in_required:
    'The site asks for a sign-in. Choose your browser under "Cookies from browser" and start again.',
  cookies_unreadable:
    'yt-dlp could not read the cookies of the browser. Is it installed – and may this app read the data of other apps (macOS: Full Disk Access)?',
  subtitles_failed: 'The subtitles could not be loaded or read.',
  transcribe_failed: 'The speech recognition on this computer did not work.',
  slides_failed: 'The slides could not be made.',
  manifest_invalid:
    'The file keyframe-notes.json in the folder cannot be read. Nothing was changed.',
  manifest_newer: 'The folder was written by a newer version of the app.',
  invalid_settings: 'The settings are not valid.',
  keychain_unavailable: 'The keychain of the system cannot be used.',
  ai_key_missing: 'No API key is stored for the AI provider.',
  ai_failed: 'The AI provider did not give a usable answer.',
  ai_refused: 'The AI declined the request.',
  ai_truncated: 'The answer of the AI was cut off.',
  ai_too_large: 'The transcript is too long for one request.',
  ai_unsafe_cli:
    'The Claude CLI offers tools although it was started without any. It was not used.',
  no_backend: 'The desktop backend is not available (opened in a browser?).',
  unknown: 'An unknown error occurred.',
};

export type AppErrorTexts = typeof EN;
export const APP_ERROR_TEXTS = translatable('appError', EN, { de: APP_ERROR_TEXTS_DE });
