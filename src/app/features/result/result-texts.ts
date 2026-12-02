import { translatable } from '../../core/i18n/i18n';
import { RESULT_TEXTS_DE } from './result-texts.de';

const EN = {
  heading: 'Result',
  programSaid: 'What the program said:',
  headingOf: (name: string) => `Result: ${name}`,
  tabs: {
    slides: 'Slides',
    notes: 'Notes',
    transcript: 'Transcript',
    summary: 'Summary',
    visualStyle: 'Visual style',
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
  slideExcludedAlt: (n: number) => `Slide ${n}, sorted out`,
  slidesView: 'How the slides are shown',
  viewTable: 'Table',
  viewGrid: 'Grid',
  slidesCount: (kept: number, all: number, out: number) =>
    out ? `${kept} of ${all} · ${out} sorted out` : `${all} slides`,
  gridHint:
    'Arrow keys move, Enter or a double click sorts a slide out – or takes it back in. Nothing is deleted.',
  keySlide: 'key slide',
  speaker: 'speaker',
  excludeSpeakers: (n: number) => `Sort out the ${n} speaker ${n === 1 ? 'picture' : 'pictures'}`,
  takeSpeakersBack: (n: number) =>
    `Take the ${n} speaker ${n === 1 ? 'picture' : 'pictures'} back in`,
  exclude: 'Sort out',
  include: 'Take back in',
  notesEdited: 'The notes were edited by hand and no longer follow the slides.',
  rewriteNotes: 'Write the notes again',
  rewriteAsk: 'Replace the edited notes?',
  rewriteYes: 'Yes, write them again',
  rewriteNo: 'No',
  edit: 'Edit',
  paste: 'Paste an answer',
  pasteHint: 'Write the text here, or paste the answer of an AI of your choice.',
  save: 'Save',
  discard: 'Discard',
  editedByHand: 'edited by hand – no run writes over it',
  release: 'Let the runs write this again',
  lockedByJob: 'A job runs – nothing can be changed until it ends.',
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
      'The video has no subtitles in its own language. With whisper-cli and a model (settings: speech recognition) the app recognises the speech itself. The settings say how to get both.',
    no_subtitles_local:
      'A video file of this computer has no subtitles to ask for. With whisper-cli and a model (settings: speech recognition) the app recognises the speech itself. The settings say how to get both.',
    no_audio: 'The video has no sound track.',
    no_speech: 'The speech recognition heard no speech in the video.',
    no_transcript: 'There is no transcript.',
    no_video: 'The video was not loaded.',
    no_slides: 'There are no slides.',
    images_off: 'Sending slides as pictures is switched off in the settings.',
    no_images: 'This AI provider takes no pictures.',
    no_provider: 'No AI provider is set.',
    no_probe: 'The video could not be looked up.',
  },
};

export type ResultTexts = typeof EN;
export const RESULT_TEXTS = translatable('result', EN, { de: RESULT_TEXTS_DE });
