import { computed, effect, inject, Injectable, signal, untracked } from '@angular/core';
import { AppError, describeAppError, errorText, toAppError } from '../../core/error/app-error';
import { StageId } from '../../core/jobs/jobs.models';
import { ResultsApi } from '../../core/results/results-api';
import {
  ArtefactKind,
  EDITABLE_KINDS,
  EditableKind,
  SlideView,
  VideoResult,
} from '../../core/results/results.models';
import { APP_ERROR_CODES, AppErrorCode } from '../../core/error/app-error';
import { rowStatus } from '../videos/videos-logic';
import { VideosStore } from '../videos/videos.store';
import { RESULT_TEXTS } from './result-texts';

export const RESULT_TABS = [
  'slides',
  'notes',
  'transcript',
  'summary',
  'visualStyle',
  'remakePrompt',
] as const;
export type ResultTab = (typeof RESULT_TABS)[number];
type TextTab = Exclude<ResultTab, 'slides'>;

/** The stage that makes the text of a tab, and the request that stands in for an AI text. */
const TEXT_TABS: Readonly<Record<TextTab, { stage: StageId; request?: ArtefactKind }>> = {
  notes: { stage: 'notes' },
  transcript: { stage: 'transcript' },
  summary: { stage: 'summary', request: 'summaryRequest' },
  visualStyle: { stage: 'visualStyle', request: 'visualStyleRequest' },
  remakePrompt: { stage: 'remakePrompt', request: 'remakeRequest' },
};

export type ResultState = 'none' | 'loading' | 'missing' | 'ready' | 'error';

/** How the tab "Slides" shows them: with their text, or many small pictures at once. */
export type SlidesView = 'table' | 'grid';

/** A text being edited: where it started, and what it is now. */
export interface Draft {
  readonly tab: EditableKind;
  /** The text the editor was opened with – it must not change while the user types. */
  readonly start: string;
  readonly text: string;
}

function editable(tab: ResultTab): tab is EditableKind {
  return (EDITABLE_KINDS as readonly string[]).includes(tab);
}

/** What a text tab shows. */
export type TextPanel =
  | {
      readonly kind: 'text';
      readonly text: string;
      readonly isRequest: boolean;
      readonly note: string | null;
    }
  | { readonly kind: 'message'; readonly text: string }
  | { readonly kind: 'loading' };

/**
 * What is in the folder of the selected row (root). Reads again when the selection, the
 * target folder or the progress of a job changes; an answer that a newer request overtook
 * is dropped.
 */
@Injectable({ providedIn: 'root' })
export class ResultStore {
  private readonly api = inject(ResultsApi);
  private readonly videos = inject(VideosStore);
  private sequence = 0;
  /** The target folder of what is on screen. */
  private loadedDir: string | null = null;
  private textSequence = 0;

  private readonly _tab = signal<ResultTab>('slides');
  private readonly _state = signal<ResultState>('none');
  private readonly _result = signal<VideoResult | null>(null);
  private readonly _error = signal<AppError | null>(null);
  private readonly _panel = signal<TextPanel>({ kind: 'loading' });
  private readonly _slidesView = signal<SlidesView>('table');
  private readonly _currentSlide = signal<SlideView | null>(null);
  /** One draft per text: opening a second editor never throws the first one away. */
  private readonly _drafts = signal<Readonly<Partial<Record<EditableKind, Draft>>>>({});
  private readonly _saving = signal(false);
  private readonly _sortedOutSpeakers = signal<{
    readonly dir: string;
    readonly name: string;
    readonly numbers: readonly number[];
  } | null>(null);
  private readonly _actionError = signal<string | null>(null);

  readonly tab = this._tab.asReadonly();
  readonly state = this._state.asReadonly();
  readonly result = this._result.asReadonly();
  readonly error = this._error.asReadonly();
  readonly panel = this._panel.asReadonly();
  readonly slidesView = this._slidesView.asReadonly();
  /** The slide whose tile has the focus in the grid – what "Sort out" acts on. */
  readonly currentSlide = this._currentSlide.asReadonly();
  /** A change is being written. */
  readonly saving = this._saving.asReadonly();
  /** Why the last change did not work. */
  readonly actionError = this._actionError.asReadonly();

  /** A job runs: Rust would refuse every change (it holds the manifest of the folder). */
  readonly locked = computed(() => this.videos.busy());
  /** What went wrong in the last run of the selected row – `null` when nothing did. */
  readonly runFailure = computed(() => {
    const row = this.videos.selected();
    return row?.error ? rowStatus(row) : null;
  });
  /** The slides that are not sorted out – what the table shows. */
  readonly keptSlides = computed(() => (this._result()?.slides ?? []).filter((s) => !s.excluded));
  readonly excludedCount = computed(
    () => (this._result()?.slides ?? []).filter((s) => s.excluded).length,
  );
  /** Speaker pictures (as an AI judged them) that are not sorted out yet. */
  readonly speakers = computed(() =>
    (this._result()?.slides ?? []).filter((s) => s.kind === 'speaker' && !s.excluded),
  );
  /**
   * The speaker pictures that were sorted out all at once and are still sorted out: one
   * click takes them back in. An AI named them – what it says is never the last word.
   */
  readonly speakersUndo = computed(() => {
    const done = this._sortedOutSpeakers();
    const source = this.source();
    if (!done || done.dir !== source?.dir || done.name !== source.name) {
      return [];
    }
    const slides = this._result()?.slides ?? [];
    return done.numbers.filter((n) => slides.some((s) => s.n === n && s.excluded));
  });
  /** The notes were edited by hand: they no longer follow the slides. */
  readonly notesEdited = computed(() => this._result()?.edited.includes('notes') ?? false);
  /** The text of the tab in use was saved by hand. */
  readonly edited = computed(() => {
    const tab = this._tab();
    return editable(tab) && (this._result()?.edited.includes(tab) ?? false);
  });
  /** The draft of the tab in use, when it is being edited. */
  readonly draft = computed(() => {
    const tab = this._tab();
    return editable(tab) ? (this._drafts()[tab] ?? null) : null;
  });
  /**
   * What "Edit" would do in the tab in use: `edit` an existing text, `paste` the answer of
   * another AI where only the request is there – or nothing.
   */
  readonly editMode = computed<'edit' | 'paste' | null>(() => {
    const tab = this._tab();
    const result = this._result();
    if (!editable(tab) || !result || this._state() !== 'ready' || this.locked() || this.draft()) {
      return null;
    }
    const panel = this._panel();
    if (panel.kind === 'text' && !panel.isRequest) {
      return 'edit';
    }
    // a summary or remake prompt that no AI wrote can be written or pasted by hand
    return tab !== 'notes' && panel.kind !== 'loading' ? 'paste' : null;
  });

  /** The folder to read: name and target folder, and how far a job got with the row. */
  private readonly source = computed(
    () => {
      const row = this.videos.selected();
      const name = row?.targetName.trim() ?? '';
      if (!row || name === '' || this.videos.targetDir() === '') {
        return null;
      }
      return {
        dir: this.videos.targetDir(),
        name,
        // a finished stage or job means: there may be more to show
        progress: `${Object.keys(row.stages).length}/${this.videos.revision()}`,
      };
    },
    // typing in another cell of the row is no reason to read the folder again
    { equal: (a, b) => a?.dir === b?.dir && a?.name === b?.name && a?.progress === b?.progress },
  );

  /** The name shown in the heading. */
  readonly name = computed(() => this.source()?.name ?? null);

  constructor() {
    effect(() => {
      const source = this.source();
      untracked(() => void this.load(source));
    });
    effect(() => {
      const tab = this._tab();
      const result = this._result();
      untracked(() => void this.loadText(tab, result));
    });
  }

  selectTab(tab: ResultTab): void {
    this._tab.set(tab);
  }

  setSlidesView(view: SlidesView): void {
    this._slidesView.set(view);
    this._currentSlide.set(null);
  }

  setCurrentSlide(slide: SlideView | null): void {
    this._currentSlide.set(slide);
  }

  /** Runs a change of the folder; the store then holds what Rust says is in it. */
  private async change(
    run: (dir: string, name: string) => Promise<VideoResult | null>,
  ): Promise<boolean> {
    const source = this.source();
    if (!source || this.locked() || this._saving()) {
      return false;
    }
    this._saving.set(true);
    this._actionError.set(null);
    try {
      const result = await run(source.dir, source.name);
      // the answer belongs to the folder it was asked for
      if (this.source()?.name === source.name && this.source()?.dir === source.dir) {
        // a read of the folder that is still on its way is older than this answer
        this.sequence++;
        this._result.set(result);
        this._state.set(result ? 'ready' : 'missing');
        const current = this._currentSlide();
        if (current) {
          this._currentSlide.set(result?.slides.find((s) => s.n === current.n) ?? null);
        }
        if (result) {
          // the list says how far the video is – also after a change made by hand
          this.videos.applyResult(source.name, result.stages);
        }
      }
      this._saving.set(false);
      return true;
    } catch (err) {
      this._actionError.set(errorText(toAppError(err)));
      this._saving.set(false);
      return false;
    }
  }

  /** Sorts a slide out, or takes it back in. Nothing is deleted. */
  async toggleSlide(slide: SlideView): Promise<void> {
    await this.change((dir, name) =>
      this.api.setSlidesExcluded(dir, name, [slide.n], !slide.excluded),
    );
  }

  /** Sorts out every picture an AI called a speaker picture – on the button, never by itself. */
  async excludeSpeakers(): Promise<void> {
    const numbers = this.speakers().map((s) => s.n);
    const source = this.source();
    if (numbers.length === 0 || !source) {
      return;
    }
    const done = await this.change((dir, name) =>
      this.api.setSlidesExcluded(dir, name, numbers, true),
    );
    if (done) {
      this._sortedOutSpeakers.set({ dir: source.dir, name: source.name, numbers });
    }
  }

  /** Takes the speaker pictures back in that {@link excludeSpeakers} sorted out. */
  async takeSpeakersBack(): Promise<void> {
    const numbers = this.speakersUndo();
    if (numbers.length === 0) {
      return;
    }
    const done = await this.change((dir, name) =>
      this.api.setSlidesExcluded(dir, name, numbers, false),
    );
    if (done) {
      this._sortedOutSpeakers.set(null);
    }
  }

  /** Writes the notes again from the slides – also over notes that were edited by hand. */
  async rewriteNotes(): Promise<void> {
    await this.change((dir, name) => this.api.rewriteNotes(dir, name));
  }

  /** "Edit" / "Paste answer": the text of the tab in use becomes a draft. */
  startEdit(): void {
    const mode = this.editMode();
    const tab = this._tab();
    if (!mode || !editable(tab)) {
      return;
    }
    const panel = this._panel();
    const start = mode === 'edit' && panel.kind === 'text' ? panel.text : '';
    this._drafts.update((d) => ({ ...d, [tab]: { tab, start, text: start } }));
    this._actionError.set(null);
  }

  setDraft(text: string): void {
    const tab = this._tab();
    if (editable(tab)) {
      this._drafts.update((d) => (d[tab] ? { ...d, [tab]: { ...d[tab], text } } : d));
    }
  }

  private dropDraft(tab: EditableKind): void {
    this._drafts.update((d) => ({ ...d, [tab]: undefined }));
  }

  discardDraft(): void {
    const tab = this._tab();
    if (editable(tab)) {
      this.dropDraft(tab);
    }
    this._actionError.set(null);
  }

  /** "Let the runs write this again": the text of the tab in use loses its mark. */
  async release(): Promise<void> {
    const tab = this._tab();
    if (editable(tab) && this.edited()) {
      await this.change((dir, name) => this.api.release(dir, name, tab));
    }
  }

  /** "Save": the draft goes to Rust; from then on no run writes over this text. */
  async saveDraft(): Promise<void> {
    const draft = this.draft();
    if (!draft || draft.text.trim() === '') {
      return;
    }
    const source = this.source();
    const saved = await this.change((dir, name) => this.api.save(dir, name, draft.tab, draft.text));
    // the draft of another folder (the row changed meanwhile) is none of this save's business
    if (saved && this.source()?.name === source?.name && this.source()?.dir === source?.dir) {
      this.dropDraft(draft.tab);
    }
  }

  private async load(source: { dir: string; name: string } | null): Promise<void> {
    const mine = ++this.sequence;
    if (!source) {
      this.loadedDir = null;
      this._result.set(null);
      this._state.set('none');
      this._drafts.set({});
      return;
    }
    // another folder (another name, or the same name in another target folder): what is on
    // screen – and every draft – belongs to the old one
    if (this._result()?.targetName !== source.name || this.loadedDir !== source.dir) {
      this.loadedDir = source.dir;
      this._result.set(null);
      this._state.set('loading');
      this._drafts.set({});
      this._currentSlide.set(null);
      this._actionError.set(null);
    }
    try {
      const result = await this.api.load(source.dir, source.name);
      if (mine !== this.sequence) {
        return;
      }
      this._result.set(result);
      this._state.set(result ? 'ready' : 'missing');
      this._error.set(null);
    } catch (err) {
      if (mine !== this.sequence) {
        return;
      }
      this._result.set(null);
      this._error.set(toAppError(err));
      this._state.set('error');
    }
  }

  private message(result: VideoResult, stage: StageId): string {
    const t = RESULT_TEXTS;
    const view = result.stages[stage];
    const state = view.state === 'done' ? 'pending' : view.state;
    const parts: string[] = [t.states[state]];
    const reason = view.reason as keyof typeof t.reasons | undefined;
    if (reason && reason in t.reasons) {
      parts.push(t.reasons[reason]);
    }
    if (view.error && (APP_ERROR_CODES as readonly string[]).includes(view.error)) {
      parts.push(describeAppError({ code: view.error as AppErrorCode, message: '', path: null }));
    }
    return parts.join(' ');
  }

  private async loadText(tab: ResultTab, result: VideoResult | null): Promise<void> {
    const mine = ++this.textSequence;
    if (tab === 'slides' || !result) {
      return;
    }
    const { stage, request } = TEXT_TABS[tab];
    const has = (kind: ArtefactKind) => result.artefacts.includes(kind);
    const done = result.stages[stage].state === 'done' && has(tab);
    const kind: ArtefactKind | null = done ? tab : request && has(request) ? request : null;
    if (!kind) {
      this._panel.set({ kind: 'message', text: this.message(result, stage) });
      return;
    }
    this._panel.set({ kind: 'loading' });
    const source = this.source();
    if (!source) {
      return;
    }
    try {
      const text = await this.api.read(source.dir, source.name, kind);
      if (mine === this.textSequence) {
        const isRequest = kind !== tab;
        this._panel.set({
          kind: 'text',
          text,
          isRequest,
          note: isRequest ? `${this.message(result, stage)} ${RESULT_TEXTS.request}` : null,
        });
      }
    } catch (err) {
      if (mine === this.textSequence) {
        this._panel.set({ kind: 'message', text: describeAppError(toAppError(err)) });
      }
    }
  }
}
