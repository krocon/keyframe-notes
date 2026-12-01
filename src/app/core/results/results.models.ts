import { StageId, StageState } from '../jobs/jobs.models';

/** Rust `result::ArtefactKind` – the texts of a video, named by kind, never by path. */
export const ARTEFACT_KINDS = [
  'notes',
  'transcript',
  'summary',
  'visualStyle',
  'remakePrompt',
  'summaryRequest',
  'remakeRequest',
  'slideReviewRequest',
  'visualStyleRequest',
] as const;
export type ArtefactKind = (typeof ARTEFACT_KINDS)[number];

/** Rust `result::StageView`. */
export interface StageView {
  readonly state: StageState;
  readonly reason?: string;
  /** The error code of a failed stage. */
  readonly error?: string;
}

/** Rust `result::SlideView`. */
export interface SlideView {
  readonly n: number;
  readonly time: number;
  readonly standSeconds: number;
  /** An opaque address from Rust – used as the source of an image, never taken apart. */
  readonly imageUrl: string;
  /** The small picture for tables and grids – opaque like `imageUrl`. */
  readonly thumbUrl: string;
  /** Empty for a slide that is sorted out: its text belongs to the slide before. */
  readonly text: string;
  /** The user sorted the slide out: still on disk, no part of notes, numbers or AI requests. */
  readonly excluded: boolean;
  /** What an AI says the picture shows, if it looked (Rust `slides::SlideKind`). */
  readonly kind?: SlideKind;
  /** One of the pages that show best how the video is made. */
  readonly key: boolean;
}

/** Rust `slides::SlideKind`. */
export type SlideKind = 'slide' | 'title' | 'speaker' | 'other';

/** Rust `notes::Numbers`. */
export interface Numbers {
  readonly durationSeconds: number;
  readonly words: number;
  readonly wordsPerMinute: number;
  readonly slides: number;
  readonly meanStandSeconds: number;
  readonly language: string | null;
  readonly width: number;
  readonly height: number;
}

/** Rust `result::VideoResult`. */
export interface VideoResult {
  readonly targetName: string;
  readonly url: string;
  readonly title: string;
  readonly channel: string;
  readonly durationSeconds: number;
  readonly language: string | null;
  readonly stages: Readonly<Record<StageId, StageView>>;
  readonly slides: readonly SlideView[];
  readonly numbers: Numbers | null;
  readonly artefacts: readonly ArtefactKind[];
  /** The texts the user saved by hand – no run writes over them. */
  readonly edited: readonly ArtefactKind[];
}

/** The texts that can be edited and saved (Rust `edit::stage_of`). */
export const EDITABLE_KINDS = ['notes', 'summary', 'visualStyle', 'remakePrompt'] as const;
export type EditableKind = (typeof EDITABLE_KINDS)[number];
