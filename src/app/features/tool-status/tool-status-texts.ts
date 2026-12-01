import { translatable } from '../../core/i18n/i18n';
import { TOOL_STATUS_TEXTS_DE } from './tool-status-texts.de';

const EN = {
  heading: 'External tools',
  details: 'Details',
  less: 'Less',
  searchAgain: 'Search again',
  searching: 'Looking for yt-dlp, ffmpeg and a JavaScript runtime …',
  names: {
    ytDlp: 'yt-dlp',
    ffmpeg: 'ffmpeg',
    jsRuntime: 'JavaScript runtime',
    whisper: 'whisper-cli',
  },
  optionalMissing: 'not found – optional, only for videos without subtitles',
  missing: 'not found',
  missingConfigured: 'not found at the path from the settings',
  failed: 'found, but it does not answer',
  tooOld: (version: string) => `${version} is too old`,
  outdated: 'This yt-dlp is older than 90 days. Sites change, so an update is a good idea.',
  cannotStart: (names: string) => `Nothing can start without: ${names}.`,
  searchedIn: 'Searched in these folders:',
  install:
    'Keyframe Notes never downloads or updates these programs. Install them yourself (macOS: "brew install yt-dlp ffmpeg"), then choose "Search again".',
};

export type ToolStatusTexts = typeof EN;
export const TOOL_STATUS_TEXTS = translatable('toolStatus', EN, { de: TOOL_STATUS_TEXTS_DE });
