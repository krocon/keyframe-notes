import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { describeAppError } from '../../core/error/app-error';
import { locale } from '../../core/i18n/i18n';
import { ClipboardApi } from '../../core/os/clipboard';
import { TextView } from '../../shared/text-view/text-view';
import { RESULT_TEXTS } from './result-texts';
import { RESULT_TABS, ResultStore, ResultTab } from './result.store';
import { SlideTable } from './slide-table';

/**
 * The lower part of the window: what is in the folder of the selected row – the slides as a
 * table, the four texts in the text view. Tabs follow the APG pattern (arrow keys move,
 * the tab in use is the only tab stop).
 */
@Component({
  selector: 'app-result-view',
  imports: [SlideTable, TextView],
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
          @if (store.tab() === 'slides') {
            <app-slide-table [slides]="store.result()?.slides ?? []" />
          } @else {
            @let panel = store.panel();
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
    </div>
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

  protected async copy(text: string): Promise<void> {
    try {
      await this.clipboard.writeText(text);
      this.copied.set(true);
    } catch {
      this.copied.set(false);
    }
  }
}
