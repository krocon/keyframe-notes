import { NgTemplateOutlet } from '@angular/common';
import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  signal,
} from '@angular/core';
import { describeAppError } from '../../core/error/app-error';
import { locale } from '../../core/i18n/i18n';
import { ClipboardApi } from '../../core/os/clipboard';
import { TextView } from '../../shared/text-view/text-view';
import { RESULT_TEXTS } from './result-texts';
import { RESULT_TABS, ResultStore, ResultTab, SlidesView } from './result.store';
import { SlideGrid } from './slide-grid';
import { SlideTable } from './slide-table';

/**
 * The lower part of the window: what is in the folder of the selected row – the slides as a
 * table, the four texts in the text view. Tabs follow the APG pattern (arrow keys move,
 * the tab in use is the only tab stop).
 */
@Component({
  selector: 'app-result-view',
  imports: [NgTemplateOutlet, SlideGrid, SlideTable, TextView],
  template: `
    <div class="head">
      <h2>{{ store.name() ? t.headingOf(store.name()!) : t.heading }}</h2>
      @if (numbers(); as n) {
        <span class="numbers">{{ n }}</span>
      }
      <span class="spacer"></span>
      <div class="tabs" role="tablist" [attr.aria-label]="t.tabList">
        @for (tab of tabs; track tab) {
          <button
            type="button"
            role="tab"
            class="tab"
            [id]="'kn-tab-' + tab"
            [attr.aria-selected]="store.tab() === tab"
            [attr.aria-controls]="'kn-panel'"
            [tabindex]="store.tab() === tab ? 0 : -1"
            (click)="store.selectTab(tab)"
            (keydown)="onKey($event)"
          >
            {{ t.tabs[tab] }}
          </button>
        }
      </div>
    </div>

    <div
      class="panel"
      id="kn-panel"
      role="tabpanel"
      [attr.aria-labelledby]="'kn-tab-' + store.tab()"
    >
      @if (store.runFailure(); as failure) {
        <div class="failure" role="alert">
          <p class="problem">{{ failure.text }}</p>
          @if (failure.detail; as said) {
            <p class="said-by">{{ t.programSaid }}</p>
            <pre class="said">{{ said }}</pre>
          }
        </div>
      }
      @switch (store.state()) {
        @case ('none') {
          <p class="hint">{{ t.nothingSelected }}</p>
        }
        @case ('loading') {
          <p class="hint" role="status">{{ t.loading }}</p>
        }
        @case ('missing') {
          <p class="hint">{{ t.nothingYet }}</p>
        }
        @case ('error') {
          <p class="hint problem" role="alert">{{ errorText() }}</p>
        }
        @case ('ready') {
          @if (store.actionError(); as problem) {
            <p class="problem" role="alert">{{ problem }}</p>
          }
          @if (store.tab() === 'slides') {
            @let all = store.result()?.slides ?? [];
            <div class="bar">
              <div class="views" role="radiogroup" [attr.aria-label]="t.slidesView">
                @for (view of views; track view) {
                  <button
                    type="button"
                    role="radio"
                    class="tab"
                    [attr.aria-checked]="store.slidesView() === view"
                    [tabindex]="store.slidesView() === view ? 0 : -1"
                    (click)="store.setSlidesView(view)"
                    (keydown)="onViewKey($event)"
                  >
                    <i
                      class="fa"
                      [class]="view === 'grid' ? 'fa-th' : 'fa-list'"
                      aria-hidden="true"
                    ></i>
                    {{ view === 'grid' ? t.viewGrid : t.viewTable }}
                  </button>
                }
              </div>
              <span class="count" role="status">{{
                t.slidesCount(store.keptSlides().length, all.length, store.excludedCount())
              }}</span>
              <span class="spacer"></span>
              @if (store.speakers().length; as speakers) {
                <button
                  type="button"
                  class="btn"
                  [disabled]="store.locked() || store.saving()"
                  (click)="store.excludeSpeakers()"
                >
                  <i class="fa fa-user-times" aria-hidden="true"></i>
                  {{ t.excludeSpeakers(speakers) }}
                </button>
              }
              @if (store.speakersUndo().length; as back) {
                <button
                  type="button"
                  class="btn"
                  [disabled]="store.locked() || store.saving()"
                  (click)="store.takeSpeakersBack()"
                >
                  <i class="fa fa-undo" aria-hidden="true"></i>
                  {{ t.takeSpeakersBack(back) }}
                </button>
              }
              @if (store.slidesView() === 'grid') {
                <button
                  type="button"
                  class="btn"
                  [disabled]="!store.currentSlide() || store.locked() || store.saving()"
                  (click)="toggleCurrent()"
                >
                  <i
                    class="fa"
                    [class]="store.currentSlide()?.excluded ? 'fa-undo' : 'fa-ban'"
                    aria-hidden="true"
                  ></i>
                  {{ store.currentSlide()?.excluded ? t.include : t.exclude }}
                </button>
              }
            </div>
            @if (store.locked()) {
              <p class="note">{{ t.lockedByJob }}</p>
            } @else if (store.notesEdited() && store.excludedCount() > 0) {
              <ng-container [ngTemplateOutlet]="rewriteNotes" />
            } @else if (store.slidesView() === 'grid') {
              <p class="note">{{ t.gridHint }}</p>
            }
            @if (store.slidesView() === 'grid') {
              <app-slide-grid
                [slides]="all"
                (currentSlide)="store.setCurrentSlide($event)"
                (toggleSlide)="store.toggleSlide($event)"
              />
            } @else {
              <app-slide-table [slides]="store.keptSlides()" />
            }
          } @else {
            @let panel = store.panel();
            @if (store.draft(); as draft) {
              <div class="bar">
                <span class="note">{{ draft.start === '' ? t.pasteHint : '' }}</span>
                <span class="spacer"></span>
                <button
                  type="button"
                  class="btn btn-primary"
                  [disabled]="store.saving() || store.locked() || draft.text.trim() === ''"
                  [title]="store.locked() ? t.lockedByJob : ''"
                  (click)="store.saveDraft()"
                >
                  <i class="fa fa-check" aria-hidden="true"></i> {{ t.save }}
                </button>
                <button type="button" class="btn" (click)="store.discardDraft()">
                  {{ t.discard }}
                </button>
              </div>
              <app-text-view
                [value]="draft.start"
                [readonly]="false"
                [label]="t.tabs[store.tab()]"
                (valueChange)="store.setDraft($event)"
              />
            } @else {
              @if (store.tab() === 'notes' && store.notesEdited() && !store.locked()) {
                <ng-container [ngTemplateOutlet]="rewriteNotes" />
              }
              @if (store.editMode(); as mode) {
                <div class="bar">
                  @if (store.edited()) {
                    <span class="note">
                      <i class="fa fa-pencil" aria-hidden="true"></i> {{ t.editedByHand }}
                    </span>
                  }
                  <span class="spacer"></span>
                  @if (store.edited() && store.tab() !== 'notes') {
                    <button
                      type="button"
                      class="btn"
                      [disabled]="store.saving()"
                      (click)="store.release()"
                    >
                      <i class="fa fa-undo" aria-hidden="true"></i> {{ t.release }}
                    </button>
                  }
                  <button type="button" class="btn" (click)="store.startEdit()">
                    <i
                      class="fa"
                      [class]="mode === 'paste' ? 'fa-paste' : 'fa-pencil'"
                      aria-hidden="true"
                    ></i>
                    {{ mode === 'paste' ? t.paste : t.edit }}
                  </button>
                </div>
              }
              @if (panel.kind === 'text') {
                @if (panel.note) {
                  <p class="note">
                    {{ panel.note }}
                    <button type="button" class="btn" (click)="copy(panel.text)">
                      <i class="fa fa-clipboard" aria-hidden="true"></i> {{ t.copy }}
                    </button>
                    @if (copied()) {
                      <span role="status">{{ t.copied }}</span>
                    }
                  </p>
                }
                <app-text-view [value]="panel.text" [label]="t.tabs[store.tab()]" />
              } @else if (panel.kind === 'message') {
                <p class="hint">{{ panel.text }}</p>
              } @else {
                <p class="hint" role="status">{{ t.loading }}</p>
              }
            }
          }
        }
      }
    </div>

    <ng-template #rewriteNotes>
      <p class="note">
        {{ rewriteAsked() ? t.rewriteAsk : t.notesEdited }}
        @if (rewriteAsked()) {
          <button type="button" class="btn" (click)="rewrite()">{{ t.rewriteYes }}</button>
          <button type="button" class="btn" (click)="rewriteAsked.set(false)">
            {{ t.rewriteNo }}
          </button>
        } @else {
          <button type="button" class="btn" (click)="rewriteAsked.set(true)">
            {{ t.rewriteNotes }}
          </button>
        }
      </p>
    </ng-template>
  `,
  styleUrl: './result-view.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class ResultView {
  protected readonly store = inject(ResultStore);
  private readonly clipboard = inject(ClipboardApi);
  protected readonly t = RESULT_TEXTS;
  protected readonly tabs = RESULT_TABS;
  protected readonly copied = signal(false);
  protected readonly views: readonly SlidesView[] = ['table', 'grid'];
  /** "Write the notes again" was pressed once: now it asks. */
  protected readonly rewriteAsked = signal(false);

  protected readonly numbers = computed(() => {
    const n = this.store.result()?.numbers;
    if (!n) {
      return null;
    }
    const wpm = new Intl.NumberFormat(locale(), { maximumFractionDigits: 1 }).format(
      n.wordsPerMinute,
    );
    return this.t.numbers(n.slides, n.words, wpm);
  });

  protected readonly errorText = computed(() => {
    const e = this.store.error();
    return e ? describeAppError(e) : '';
  });

  protected onKey(evt: KeyboardEvent): void {
    const step = evt.key === 'ArrowRight' ? 1 : evt.key === 'ArrowLeft' ? -1 : 0;
    const to: ResultTab | null =
      evt.key === 'Home'
        ? this.tabs[0]
        : evt.key === 'End'
          ? this.tabs[this.tabs.length - 1]
          : step !== 0
            ? this.tabs[
                (this.tabs.indexOf(this.store.tab()) + step + this.tabs.length) % this.tabs.length
              ]
            : null;
    if (!to) {
      return;
    }
    evt.preventDefault();
    this.store.selectTab(to);
    (evt.currentTarget as HTMLElement).parentElement
      ?.querySelector<HTMLElement>(`#kn-tab-${to}`)
      ?.focus();
  }

  constructor() {
    // a question that was asked about one folder is not an answer for the next one
    effect(() => {
      this.store.name();
      this.rewriteAsked.set(false);
    });
  }

  /** The two views are a radio group: the arrow keys choose, the one in use is the tab stop. */
  protected onViewKey(evt: KeyboardEvent): void {
    const step = ['ArrowRight', 'ArrowDown'].includes(evt.key)
      ? 1
      : ['ArrowLeft', 'ArrowUp'].includes(evt.key)
        ? -1
        : 0;
    if (step === 0) {
      return;
    }
    evt.preventDefault();
    const at = this.views.indexOf(this.store.slidesView());
    this.store.setSlidesView(this.views[(at + step + this.views.length) % this.views.length]);
    const group = (evt.currentTarget as HTMLElement).parentElement;
    queueMicrotask(() => group?.querySelector<HTMLElement>('[aria-checked=true]')?.focus());
  }

  /** The button of the grid: the slide whose tile has the focus. */
  protected toggleCurrent(): void {
    const slide = this.store.currentSlide();
    if (slide) {
      void this.store.toggleSlide(slide);
    }
  }

  protected rewrite(): void {
    this.rewriteAsked.set(false);
    void this.store.rewriteNotes();
  }

  protected async copy(text: string): Promise<void> {
    try {
      await this.clipboard.writeText(text);
      this.copied.set(true);
    } catch {
      this.copied.set(false);
    }
  }
}
