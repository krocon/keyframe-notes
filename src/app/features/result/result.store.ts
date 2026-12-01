import { computed, effect, inject, Injectable, signal, untracked } from '@angular/core';
import { AppError, describeAppError, toAppError } from '../../core/error/app-error';
import { StageId } from '../../core/jobs/jobs.models';
import { ResultsApi } from '../../core/results/results-api';
import { ArtefactKind, VideoResult } from '../../core/results/results.models';
import { APP_ERROR_CODES, AppErrorCode } from '../../core/error/app-error';
import { VideosStore } from '../videos/videos.store';
import { RESULT_TEXTS } from './result-texts';

export const RESULT_TABS = ['slides', 'notes', 'transcript', 'summary', 'remakePrompt'] as const;
export type ResultTab = (typeof RESULT_TABS)[number];
type TextTab = Exclude<ResultTab, 'slides'>;

/** The stage that makes the text of a tab, and the request that stands in for an AI text. */
const TEXT_TABS: Readonly<Record<TextTab, { stage: StageId; request?: ArtefactKind }>> = {
  notes: { stage: 'notes' },
  transcript: { stage: 'transcript' },
  summary: { stage: 'summary', request: 'summaryRequest' },
  remakePrompt: { stage: 'remakePrompt', request: 'remakeRequest' },
};

export type ResultState = 'none' | 'loading' | 'missing' | 'ready' | 'error';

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
  private textSequence = 0;

  private readonly _tab = signal<ResultTab>('slides');
  private readonly _state = signal<ResultState>('none');
  private readonly _result = signal<VideoResult | null>(null);
  private readonly _error = signal<AppError | null>(null);
  private readonly _panel = signal<TextPanel>({ kind: 'loading' });

  readonly tab = this._tab.asReadonly();
  readonly state = this._state.asReadonly();
  readonly result = this._result.asReadonly();
  readonly error = this._error.asReadonly();
  readonly panel = this._panel.asReadonly();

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

  private async load(source: { dir: string; name: string } | null): Promise<void> {
    const mine = ++this.sequence;
    if (!source) {
      this._result.set(null);
      this._state.set('none');
      return;
    }
    // another folder: what is on screen belongs to the old one
    if (this._result()?.targetName !== source.name) {
      this._result.set(null);
      this._state.set('loading');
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
