/** Rust `settings::AiProviderKind` – keep in sync by hand. */
export type AiProviderKind = 'off' | 'anthropic' | 'claudeCli';
export type AiLanguage = 'video' | 'de' | 'en';
export type UiLanguage = 'system' | 'en' | 'de';

export const MAX_HEIGHTS = [2160, 1440, 1080, 720, 480] as const;
/** The models the dialog offers (`ai.model` takes any model id). */
export const MODELS = [
  'claude-opus-5-5',
  'claude-sonnet-5-5',
  'claude-haiku-5-5',
  'claude-fable-5-2',
] as const;

/**
 * Rust `settings::CONSENT_VERSION`: what "what is sent where" says today. A consent to an
 * older text does not count (since 2: every slide as a small picture, also to the CLI).
 */
export const CONSENT_VERSION = 2;

/**
 * Rust `AiSettings::consent_covers`: whether the consent that is stored is one to what would
 * be sent now – today's text, and with the pictures if pictures are sent. Keep in sync.
 */
export function consentCovers(ai: Settings['ai']): boolean {
  return ai.consentVersion === CONSENT_VERSION && (!ai.images || ai.consentImages);
}

/** Rust `slides::SlideParams`. */
export interface SlideSettings {
  readonly changeThreshold: number;
  readonly minDwellSeconds: number;
  readonly sameThreshold: number;
  readonly mergeGrowing: boolean;
  readonly max: number;
}

/** Rust `settings::Settings`. */
export interface Settings {
  readonly target: { readonly dir: string };
  readonly tools: {
    readonly ytDlpPath: string;
    readonly ffmpegPath: string;
    readonly jsRuntimePath: string;
    readonly whisperPath: string;
  };
  readonly download: { readonly maxHeight: number };
  readonly slides: SlideSettings;
  /** The model file is only ever set by the file dialog in Rust – shown here, never sent. */
  readonly whisper: { readonly modelPath: string };
  readonly ai: {
    readonly provider: AiProviderKind;
    readonly model: string;
    readonly language: AiLanguage;
    readonly images: boolean;
    readonly fallbacks: boolean;
    readonly consent: readonly AiProviderKind[];
    /** The version of "what is sent where" that was confirmed ({@link CONSENT_VERSION}). */
    readonly consentVersion: number;
    /** Whether that text said that slides are sent as pictures (`images` was on). */
    readonly consentImages: boolean;
  };
  readonly ui: { readonly language: UiLanguage };
}

/** Rust `settings::SettingsFile`. */
export interface SettingsFile {
  readonly settings: Settings;
  /** `invalid`, `tooLarge`, `newer`, or the name of a section that was reset. */
  readonly problems: readonly string[];
}

/** The defaults of Rust – what the window shows before the settings are read. */
export const DEFAULT_SETTINGS: Settings = {
  target: { dir: '' },
  tools: { ytDlpPath: '', ffmpegPath: '', jsRuntimePath: '', whisperPath: '' },
  download: { maxHeight: 1080 },
  slides: {
    changeThreshold: 10,
    minDwellSeconds: 2,
    sameThreshold: 10,
    mergeGrowing: true,
    max: 200,
  },
  whisper: { modelPath: '' },
  ai: {
    provider: 'off',
    model: 'claude-opus-5-5',
    language: 'video',
    images: true,
    fallbacks: true,
    consent: [],
    consentVersion: 0,
    consentImages: false,
  },
  ui: { language: 'system' },
};
