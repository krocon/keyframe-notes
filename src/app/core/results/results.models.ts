import { StageId, StageState } from '../jobs/jobs.models';

/** Rust `result::ArtefactKind` – the texts of a video, named by kind, never by path. */
export const ARTEFACT_KINDS = [
  'notes',
  'transcript',
  'summary',
  'remakePrompt',
  'summaryRequest',
  'remakeRequest',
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
  readonly text: string;
}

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
}
