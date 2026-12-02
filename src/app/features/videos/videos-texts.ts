import { translatable } from '../../core/i18n/i18n';
import { VIDEOS_TEXTS_DE } from './videos-texts.de';

const EN = {
  target: 'Target folder',
  targetPlaceholder: 'No folder chosen yet',
  choose: 'Choose…',
  heading: 'Videos',
  addRow: 'Add row',
  paste: 'Paste from clipboard',
  addFiles: 'Add files…',
  suggest: 'Suggest names',
  start: 'Start',
  cancel: 'Cancel',
  showFolder: 'Show folder',
  settings: 'Settings',
  signIn: 'Sign-in',
  cookies: 'Cookies from browser',
  cookiesNone: 'none',
  cookiesHint:
    'yt-dlp reads the cookies of this browser to load what needs your sign-in. The system may ask for access to the keychain.',
  diskAccessShort: 'macOS blocks the cookies: Full Disk Access is off.',
  diskAccessHint:
    'macOS keeps the cookies of a browser from this app. Switch on Full Disk Access for Keyframe Notes, then restart the app.',
  openSystemSettings: 'Open System Settings',
  openSystemSettingsFailed: 'System Settings did not open.',
  colNumber: '#',
  colUrl: 'URL or file',
  colName: 'Target name',
  colDuration: 'Duration',
  colStage: 'Stage',
  colProgress: 'Progress',
  urlOf: (n: number) => `URL or file of row ${n}`,
  nameOf: (n: number) => `Target name of row ${n}`,
  removeRow: (n: number) => `Remove row ${n}`,
  noRows: 'No videos yet.',
  summary: (videos: number, invalid: number) =>
    `${videos} ${videos === 1 ? 'video' : 'videos'}` + (invalid ? ` · ${invalid} invalid` : ''),
  pasted: (taken: number, skipped: number) =>
    `${taken} ${taken === 1 ? 'URL' : 'URLs'} added` +
    (skipped ? `, ${skipped} lines skipped` : ''),
  filesAdded: (taken: number, skipped: number) =>
    `${taken} ${taken === 1 ? 'file' : 'files'} added` +
    (skipped ? `, ${skipped} already in the list` : ''),
  filesSkipped: (n: number) => `${n} not taken (no video file, or too many at once)`,
  pasteNothing: 'The clipboard holds no web address.',
  pasteRefused: 'The clipboard could not be read.',
  dropHint: 'Drop it here: the link becomes a new row',
  dropped: (taken: number, skipped: number) =>
    `${taken} ${taken === 1 ? 'link' : 'links'} added` + (skipped ? `, ${skipped} skipped` : ''),
  dropNoNames: (n: number) =>
    `no name for ${n} ${n === 1 ? 'row' : 'rows'} – "Suggest names" fetches the title`,
  dropKnown: (n: number) =>
    n === 1 ? 'The link is in the list already.' : 'The links are in the list already.',
  dropNothing: 'What was dropped holds no web address.',
  dropLocked: 'Nothing is taken right now',
  listFull: (max: number) => `The list is full (${max} rows).`,
  dropFiles: 'Video files come in through "Add files…".',
  needTarget: 'Choose a target folder first.',
  needTools: 'ffmpeg is missing – or yt-dlp, which every URL needs. See "External tools".',
  jobEnd: {
    done: 'Finished.',
    doneWithErrors: 'Finished – not everything worked, see the rows.',
    cancelled: 'Cancelled. A new start goes on where it stopped.',
    failed: 'Could not start.',
  },
  stages: {
    probe: 'Looking up',
    download: 'Download',
    transcript: 'Transcript',
    slides: 'Slides',
    notes: 'Notes',
    slideReview: 'Slide review',
    summary: 'Summary',
    visualStyle: 'Visual style',
    remakePrompt: 'Remake prompt',
  },
  status: {
    ready: 'ready',
    resume: 'exists – will go on',
    waiting: 'waiting',
    done: 'done',
    needsAi: 'done – AI requests are ready',
    cancelled: 'cancelled',
    urlEmpty: 'URL is missing',
    urlInvalid: 'URL is invalid',
    urlScheme: 'only http and https',
    urlCredentials: 'URL contains a password',
    urlTooLong: 'URL is too long',
    fileMissing: 'file is missing',
    nameEmpty: 'target name is missing',
    nameInvalid: 'target name is not a folder name',
    nameDuplicate: 'target name is used twice',
    targetExists: 'folder exists and is not ours',
    targetManifest: 'folder cannot be read',
    targetDirMissing: 'target folder is missing',
  },
  failedAt: (stage: string, why: string) => `${stage}: ${why}`,
};

export type VideosTexts = typeof EN;
export const VIDEOS_TEXTS = translatable('videos', EN, { de: VIDEOS_TEXTS_DE });
