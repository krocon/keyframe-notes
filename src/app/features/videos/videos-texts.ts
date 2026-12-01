import { translatable } from '../../core/i18n/i18n';
import { VIDEOS_TEXTS_DE } from './videos-texts.de';

const EN = {
  target: 'Target folder',
  targetPlaceholder: 'No folder chosen yet',
  choose: 'Choose…',
  heading: 'Videos',
  addRow: 'Add row',
  paste: 'Paste from clipboard',
  suggest: 'Suggest names',
  start: 'Start',
  cancel: 'Cancel',
  showFolder: 'Show folder',
  settings: 'Settings',
  colNumber: '#',
  colUrl: 'URL',
  colName: 'Target name',
  colDuration: 'Duration',
  colStage: 'Stage',
  colProgress: 'Progress',
  urlOf: (n: number) => `URL of row ${n}`,
  nameOf: (n: number) => `Target name of row ${n}`,
  removeRow: (n: number) => `Remove row ${n}`,
  noRows: 'No videos yet.',
  summary: (videos: number, invalid: number) =>
    `${videos} ${videos === 1 ? 'video' : 'videos'}` + (invalid ? ` · ${invalid} invalid` : ''),
  pasted: (taken: number, skipped: number) =>
    `${taken} ${taken === 1 ? 'URL' : 'URLs'} added` +
    (skipped ? `, ${skipped} lines skipped` : ''),
  pasteNothing: 'The clipboard holds no web address.',
  pasteRefused: 'The clipboard could not be read.',
  needTarget: 'Choose a target folder first.',
  needTools: 'yt-dlp or ffmpeg is missing – see "External tools".',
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
    summary: 'Summary',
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
