import { ResultsApi } from '../app/core/results/results-api';
import { ArtefactKind, EditableKind, VideoResult } from '../app/core/results/results.models';
import { STAGE_IDS, StageId } from '../app/core/jobs/jobs.models';

export function result(over: Partial<VideoResult> = {}): VideoResult {
  const stages = Object.fromEntries(STAGE_IDS.map((id) => [id, { state: 'done' }])) as Record<
    StageId,
    { state: 'done' }
  >;
  return {
    targetName: 'name',
    url: 'https://a.example/',
    title: 'Titel',
    channel: 'Kanal',
    durationSeconds: 1468,
    language: 'de',
    stages,
    slides: [
      {
        n: 1,
        time: 0,
        standSeconds: 4,
        imageUrl: 'knslide://localhost/KN1',
        thumbUrl: 'knslide://localhost/KN1t',
        text: 'Erster Text.',
        excluded: false,
        key: false,
      },
      {
        n: 2,
        time: 42,
        standSeconds: 9.5,
        imageUrl: 'knslide://localhost/KN2',
        thumbUrl: 'knslide://localhost/KN2t',
        text: '',
        excluded: false,
        key: false,
      },
    ],
    numbers: {
      durationSeconds: 1468,
      words: 3521,
      wordsPerMinute: 143.9,
      slides: 2,
      meanStandSeconds: 6.8,
      language: 'de',
      width: 1920,
      height: 1080,
    },
    artefacts: [
      'notes',
      'transcript',
      'summary',
      'visualStyle',
      'remakePrompt',
      'summaryRequest',
      'remakeRequest',
      'slideReviewRequest',
      'visualStyleRequest',
    ],
    edited: [],
    ...over,
  };
}

/**
 * Test double for {@link ResultsApi} – never import in production code. Loads wait until
 * the test answers them (by call index).
 */
export class FakeResultsApi extends ResultsApi {
  readonly loads: {
    targetDir: string;
    targetName: string;
    resolve(r: VideoResult | null): void;
    reject(e: unknown): void;
  }[] = [];
  readonly reads: {
    targetName: string;
    kind: ArtefactKind;
    resolve(t: string): void;
    reject(e: unknown): void;
  }[] = [];
  readonly shown: { targetDir: string; targetName: string | null }[] = [];
  /** What the folder holds for the calls that change it – they answer with it. */
  folder: VideoResult = result();
  readonly excludedCalls: { numbers: readonly number[]; excluded: boolean }[] = [];
  readonly saved: { targetDir: string; targetName: string; kind: EditableKind; text: string }[] =
    [];
  readonly released: EditableKind[] = [];
  rewrites = 0;
  /** Thrown by the calls that change the folder. */
  error: unknown = null;

  load(targetDir: string, targetName: string): Promise<VideoResult | null> {
    return new Promise((resolve, reject) =>
      this.loads.push({ targetDir, targetName, resolve, reject }),
    );
  }

  read(_targetDir: string, targetName: string, kind: ArtefactKind): Promise<string> {
    return new Promise((resolve, reject) => this.reads.push({ targetName, kind, resolve, reject }));
  }

  async showFolder(targetDir: string, targetName: string | null): Promise<void> {
    this.shown.push({ targetDir, targetName });
  }

  async setSlidesExcluded(
    _targetDir: string,
    _targetName: string,
    numbers: readonly number[],
    excluded: boolean,
  ): Promise<VideoResult | null> {
    if (this.error) {
      throw this.error;
    }
    this.excludedCalls.push({ numbers, excluded });
    this.folder = {
      ...this.folder,
      slides: this.folder.slides.map((s) => (numbers.includes(s.n) ? { ...s, excluded } : s)),
    };
    return this.folder;
  }

  async rewriteNotes(): Promise<VideoResult | null> {
    if (this.error) {
      throw this.error;
    }
    this.rewrites++;
    this.folder = { ...this.folder, edited: this.folder.edited.filter((k) => k !== 'notes') };
    return this.folder;
  }

  async release(
    _targetDir: string,
    _targetName: string,
    kind: EditableKind,
  ): Promise<VideoResult | null> {
    if (this.error) {
      throw this.error;
    }
    this.released.push(kind);
    this.folder = { ...this.folder, edited: this.folder.edited.filter((k) => k !== kind) };
    return this.folder;
  }

  async save(
    targetDir: string,
    targetName: string,
    kind: EditableKind,
    text: string,
  ): Promise<VideoResult | null> {
    if (this.error) {
      throw this.error;
    }
    this.saved.push({ targetDir, targetName, kind, text });
    const stages = { ...this.folder.stages, [kind]: { state: 'done' as const } };
    this.folder = {
      ...this.folder,
      stages,
      artefacts: [...new Set([...this.folder.artefacts, kind])],
      edited: [...new Set([...this.folder.edited, kind])],
    };
    return this.folder;
  }
}
