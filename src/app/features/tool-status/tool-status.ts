import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { errorText } from '../../core/error/app-error';
import { INSTALL_HINTS } from '../../core/tools/install-hints';
import {
  OPTIONAL_TOOLS,
  TOOL_KEYS,
  ToolKey,
  ToolState,
  ToolStatus as Status,
} from '../../core/tools/tools.models';
import { ToolsStore } from '../../core/tools/tools.store';
import { CopyLine } from '../../shared/copy-line/copy-line';
import { TOOL_STATUS_TEXTS } from './tool-status-texts';

interface Row {
  readonly key: ToolKey;
  readonly label: string;
  readonly status: Status;
  readonly icon: string;
  readonly stateText: string;
}

const ICONS: Readonly<Record<ToolState, string>> = {
  ok: 'fa-check',
  missing: 'fa-times',
  tooOld: 'fa-exclamation-triangle',
  failed: 'fa-exclamation-triangle',
};

/**
 * Which external tools were found, in which version and where. If a required tool is
 * missing, it says what is missing and which folders were searched. Everything that comes
 * from a program (version, path) is shown as text only.
 */
@Component({
  selector: 'app-tool-status',
  imports: [CopyLine],
  template: `
    @if (store.ready() && !expanded()) {
      <p class="line" [attr.aria-label]="t.heading">
        @for (row of lineRows(); track row.key) {
          <span class="item"
            ><i
              class="fa fa-fw"
              [class]="row.icon"
              [class.ok]="row.status.state === 'ok'"
              aria-hidden="true"
            ></i
            >{{ row.label }} {{ row.stateText }}</span
          >
        }
        <button type="button" class="link" (click)="expanded.set(true)">{{ t.details }}</button>
      </p>
    } @else {
      <section class="tools" [attr.aria-label]="t.heading" [attr.aria-busy]="store.loading()">
        <header class="head">
          <h2>{{ t.heading }}</h2>
          <span class="buttons">
            <button
              type="button"
              class="btn"
              [disabled]="store.loading()"
              (click)="store.refresh()"
            >
              <i class="fa fa-refresh" aria-hidden="true"></i>
              {{ t.searchAgain }}
            </button>
            @if (store.ready()) {
              <button type="button" class="btn" (click)="expanded.set(false)">{{ t.less }}</button>
            }
          </span>
        </header>

        @if (store.error(); as error) {
          <p class="problem" role="alert">{{ errorOf(error) }}</p>
        } @else if (rows().length) {
          <ul class="list">
            @for (row of rows(); track row.key) {
              <li class="row" [class]="'state-' + row.status.state">
                <i class="fa fa-fw" [class]="row.icon" aria-hidden="true"></i>
                <span class="name">{{ row.label }}</span>
                <span class="state">{{ row.stateText }}</span>
                @if (row.status.path; as path) {
                  <span class="path">{{ path }}</span>
                }
              </li>
            }
          </ul>
          @if (store.report()?.ytDlpOutdated) {
            <p class="hint">{{ t.outdated }}</p>
          }
          @if (store.unusable().length) {
            <div class="problem" role="alert">
              <p>{{ t.cannotStart(missingNames()) }}</p>
              @if (store.report()?.searched; as searched) {
                <p>{{ t.searchedIn }}</p>
                <ul class="searched">
                  @for (dir of searched; track dir) {
                    <li>{{ dir }}</li>
                  }
                </ul>
              }
              <p>{{ t.install }}</p>
              <app-copy-line [text]="hints.requiredMac" />
            </div>
          }
          @if (whisperToInstall()) {
            <div class="hint optional">
              <p>{{ t.whisperInstall }}</p>
              <app-copy-line [text]="hints.whisperMac" />
            </div>
          }
        } @else {
          <p class="hint" role="status">{{ t.searching }}</p>
        }
      </section>
    }
  `,
  styleUrl: './tool-status.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class ToolStatus {
  protected readonly store = inject(ToolsStore);
  protected readonly t = TOOL_STATUS_TEXTS;
  protected readonly hints = INSTALL_HINTS;
  /** The full list although everything is found. */
  protected readonly expanded = signal(false);

  protected readonly rows = computed<readonly Row[]>(() => {
    const report = this.store.report();
    if (!report) {
      return [];
    }
    return TOOL_KEYS.map((key) => {
      const status = report[key];
      return {
        key,
        label: this.label(key, status),
        status,
        icon: ICONS[status.state],
        stateText: this.stateText(key, status),
      };
    });
  });

  /** The one line: an optional tool is only named when it is there. */
  protected readonly lineRows = computed(() =>
    this.rows().filter((r) => !OPTIONAL_TOOLS.includes(r.key) || r.status.state === 'ok'),
  );

  /**
   * The speech recogniser was searched and not found. (A path from the settings that leads
   * nowhere is another matter – its row says so.)
   */
  protected readonly whisperToInstall = computed(() => {
    const whisper = this.store.report()?.whisper;
    return whisper?.state === 'missing' && !whisper.configured;
  });

  protected readonly missingNames = computed(() =>
    this.store
      .unusable()
      .map((k) => this.t.names[k])
      .join(', '),
  );

  constructor() {
    void this.store.refresh();
  }

  protected errorOf = errorText;

  private label(key: ToolKey, status: Status): string {
    // the runtime that was found (deno or node) is the better name
    return key === 'jsRuntime' && status.name ? status.name : this.t.names[key];
  }

  private stateText(key: ToolKey, status: Status): string {
    switch (status.state) {
      case 'ok':
        return status.version ?? '';
      case 'tooOld':
        return this.t.tooOld(status.version ?? '');
      case 'failed':
        return this.t.failed;
      case 'missing':
        if (status.configured) {
          return this.t.missingConfigured;
        }
        return OPTIONAL_TOOLS.includes(key) ? this.t.optionalMissing : this.t.missing;
    }
  }
}
