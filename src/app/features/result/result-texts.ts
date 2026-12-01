import { translatable } from '../../core/i18n/i18n';
import { RESULT_TEXTS_DE } from './result-texts.de';

const EN = {
  heading: 'Result',
  headingOf: (name: string) => `Result: ${name}`,
  tabs: {
    slides: 'Slides',
    notes: 'Notes',
    transcript: 'Transcript',
    summary: 'Summary',
    remakePrompt: 'Remake prompt',
  },
  tabList: 'Parts of the result',
  nothingSelected: 'Select a row of the list to see what is in its folder.',
  nothingYet: 'There is no folder for this row yet. "Start" creates it.',
  loading: 'Reading …',
  colTime: 'Time',
  colPicture: 'Picture',
  colText: 'Text until the next slide',
  slideAlt: (n: number) => `Slide ${n}`,
  noSlides: 'No slides.',
  numbers: (slides: number, words: number, wpm: string) =>
    `${slides} slides · ${words} words · ${wpm} words per minute`,
  copy: 'Copy',
  copied: 'Copied.',
  request:
    'This is the request for the AI. Copy it into an AI of your choice, or choose a provider in the settings.',
  states: {
    pending: 'Not made yet.',
    running: 'Being made …',
    missing: 'There is nothing to make this from.',
    skipped: 'Skipped, because something it needs is missing.',
    needsAi: 'No AI provider is switched on.',
    failed: 'This did not work.',
  },
  reasons: {
    no_subtitles:
      'The video has no subtitles in its own language. With whisper-cli and a model (settings: speech recognition) the app recognises the speech itself.',
    no_subtitles_local:
      'A video file of this computer has no subtitles to ask for. With whisper-cli and a model (settings: speech recognition) the app recognises the speech itself.',
    no_audio: 'The video has no sound track.',
    no_speech: 'The speech recognition heard no speech in the video.',
    no_transcript: 'There is no transcript.',
    no_video: 'The video was not loaded.',
    no_slides: 'There are no slides.',
    no_probe: 'The video could not be looked up.',
  },
};

export type ResultTexts = typeof EN;
export const RESULT_TEXTS = translatable('result', EN, { de: RESULT_TEXTS_DE });
