import { translatable } from '../../core/i18n/i18n';
import { SETTINGS_TEXTS_DE } from './settings-texts.de';

const EN = {
  open: 'Settings',
  title: 'Settings',
  save: 'Save',
  cancel: 'Cancel',
  search: 'Search the settings',
  searchPlaceholder: 'Search…',
  sections: 'Sections',
  tabs: {
    general: 'General',
    tools: 'Programs',
    whisper: 'Speech recognition',
    slides: 'Slides',
    ai: 'AI',
    rules: 'Production rules',
  },
  results: (n: number) => (n === 1 ? '1 setting found' : `${n} settings found`),
  noResults: 'No setting matches.',
  uiLanguage: 'Language of the app',
  uiLanguages: { system: 'like the system', en: 'English', de: 'German' },
  maxHeight: 'Video at most',
  heightOf: (h: number) => `${h} p`,
  toolsHint: 'Keyframe Notes searches for a program whose field is empty.',
  ytDlpPath: 'yt-dlp',
  ffmpegPath: 'ffmpeg',
  jsRuntimePath: 'deno or node',
  pathPlaceholder: 'absolute path',
  whisperPath: 'whisper-cli (empty = search)',
  whisperModel: 'Model',
  whisperNoModel: 'no model chosen',
  whisperChoose: 'Choose…',
  whisperRemove: 'Remove',
  whisperHint:
    'Only for videos without subtitles. Keyframe Notes loads neither the program nor a model: install whisper.cpp yourself, download a model file (ggml-*.bin) and choose it here.',
  whisperInstall: 'Install (macOS with Homebrew)',
  whisperModels: 'Where the model files are',
  whisperModelHint: (model: string, small: string) =>
    `Recommended: ${model} (about 1.6 GB, every language). Smaller and faster, but less exact: ${small} (about 490 MB). Files with ".en" in the name only understand English.`,
  changeThreshold: 'A page changes above a difference of (1–60)',
  minDwellSeconds: 'A page stands at least (seconds)',
  sameThreshold: 'Same page up to a hash distance of (0–32)',
  maxSlides: 'At most (slides)',
  mergeGrowing: 'A page whose heading stays is one page that grows',
  provider: 'Provider',
  providers: {
    off: 'none – only write the requests',
    anthropic: 'Anthropic API',
    claudeCli: 'Claude CLI on this computer',
  },
  model: 'Model',
  aiLanguage: 'Language of the AI texts',
  aiLanguages: { video: 'like the video', de: 'German', en: 'English' },
  images: 'Send the slides as pictures (slide review, visual style, remake prompt)',
  fallbacks: 'Let another model answer if the chosen one declines',
  key: 'API key',
  keyStored: 'A key is stored in the keychain of the system.',
  keyMissing: 'No key is stored.',
  keyPlaceholder: 'new key – it goes to the keychain and is never shown again',
  keyDelete: 'Delete key',
  rules: 'Production rules',
  rulesHint: 'Free Markdown. It is appended to every remake prompt word for word.',
  problems: 'Parts of the settings file could not be read and were reset.',
  newer: 'The settings were written by a newer version of the app and cannot be changed here.',
  consentTitle: 'Send to the AI provider?',
  consentWhat: (provider: string, model: string) =>
    `Summary and remake prompt are written by ${provider} (model ${model}). For that the app sends:`,
  consentItems: {
    transcript: 'the transcript of the video, with title and channel',
    numbers: 'the counted numbers (duration, words, slides)',
    images:
      'the slides as pictures: every slide small (at most 100), and up to eight of them larger',
  },
  consentCli:
    'The Claude CLI runs on this computer without tools in an empty folder and sends text and pictures to its own provider.',
  consentOnce:
    'You are asked once per provider. You can switch the provider off in the settings at any time.',
  consentYes: 'Agree and start',
};

export type SettingsTexts = typeof EN;
export const SETTINGS_TEXTS = translatable('settings', EN, { de: SETTINGS_TEXTS_DE });
