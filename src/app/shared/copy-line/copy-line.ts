import {
  ChangeDetectionStrategy,
  Component,
  effect,
  inject,
  input,
  signal,
  untracked,
} from '@angular/core';
import { ClipboardApi } from '../../core/os/clipboard';
import { COPY_LINE_TEXTS } from './copy-line-texts';

/**
 * One line the user is meant to type or open somewhere else – a command for a terminal, an
 * address for a browser – with a button that puts it into the clipboard. The app itself
 * never runs or opens it: it is shown as text, and the clipboard is touched only on the
 * button.
 */
@Component({
  selector: 'app-copy-line',
  template: `
    <code class="text">{{ text() }}</code>
    <button type="button" class="btn" [attr.aria-label]="t.copyThis(text())" (click)="copy()">
      <i class="fa fa-clipboard" aria-hidden="true"></i> {{ t.copy }}
    </button>
    <span class="said" role="status">
      @switch (said()) {
        @case ('copied') {
          {{ t.copied }}
        }
        @case ('refused') {
          {{ t.refused }}
        }
      }
    </span>
  `,
  styleUrl: './copy-line.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class CopyLine {
  readonly text = input.required<string>();

  private readonly clipboard = inject(ClipboardApi);
  protected readonly t = COPY_LINE_TEXTS;
  protected readonly said = signal<'' | 'copied' | 'refused'>('');

  constructor() {
    // another line was not copied yet
    effect(() => {
      this.text();
      untracked(() => this.said.set(''));
    });
  }

  protected async copy(): Promise<void> {
    try {
      await this.clipboard.writeText(this.text());
      this.said.set('copied');
    } catch {
      this.said.set('refused');
    }
  }
}
