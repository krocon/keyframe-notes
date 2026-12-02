import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { DiskAccessStore } from '../../core/diskaccess/disk-access.store';
import { errorText } from '../../core/error/app-error';
import { COOKIE_BROWSER_NAMES, COOKIE_BROWSERS } from '../../core/jobs/jobs.models';
import { clock, rowPercent, rowStatus } from './videos-logic';
import { VIDEOS_TEXTS } from './videos-texts';
import { VideosStore } from './videos.store';
import { EditField, VideoTable, VideoTableRow } from './video-table';

/**
 * The upper part of the window: the target folder, the list of videos and the buttons that
 * start something. Only "Suggest names" and "Start" go to the network.
 */
@Component({
  selector: 'app-video-list',
  imports: [VideoTable],
  template: `
    <div class="target">
      <label for="kn-target">{{ t.target }}</label>
      <input
        id="kn-target"
        class="field path"
        type="text"
        readonly
        [value]="store.targetDir()"
        [placeholder]="t.targetPlaceholder"
      />
      <button type="button" class="btn" [disabled]="store.busy()" (click)="store.pickTarget()">
        {{ t.choose }}
      </button>
    </div>

    <div class="bar">
      <h2>{{ t.heading }}</h2>
      <span class="spacer"></span>
      <button type="button" class="btn" [disabled]="store.processing()" (click)="store.addRow()">
        <i class="fa fa-plus" aria-hidden="true"></i> {{ t.addRow }}
      </button>
      <button type="button" class="btn" [disabled]="store.processing()" (click)="store.paste()">
        <i class="fa fa-clipboard" aria-hidden="true"></i> {{ t.paste }}
      </button>
      <button type="button" class="btn" [disabled]="store.processing()" (click)="store.addFiles()">
        <i class="fa fa-film" aria-hidden="true"></i> {{ t.addFiles }}
      </button>
      <button
        type="button"
        class="btn"
        [disabled]="!store.canSuggest()"
        (click)="store.suggestNames()"
      >
        <i class="fa fa-magic" aria-hidden="true"></i> {{ t.suggest }}
      </button>
    </div>

    <app-video-table
      [rows]="rows()"
      [selectedId]="store.selectedId()"
      [locked]="store.processing()"
      (edit)="onEdit($event)"
      (remove)="store.removeRow($event)"
      (selectRow)="store.select($event)"
    />

    <div class="sign-in">
      <span class="group">{{ t.signIn }}</span>
      <label for="kn-cookies">{{ t.cookies }}</label>
      <select
        id="kn-cookies"
        class="field"
        [disabled]="store.busy()"
        (change)="onCookies($any($event.target).value)"
      >
        <option value="" [selected]="store.cookiesBrowser() === null">{{ t.cookiesNone }}</option>
        @for (b of browsers; track b) {
          <option [value]="b" [selected]="store.cookiesBrowser() === b">
            {{ browserNames[b] }}
          </option>
        }
      </select>
      @if (store.cookiesBrowser() !== null) {
        @if (diskAccess.status() === 'denied') {
          <!-- said before a run fails on it: macOS refuses without asking anybody -->
          <span class="help warning" role="status" [title]="t.diskAccessHint">{{
            accessHint()
          }}</span>
          <button type="button" class="btn" (click)="diskAccess.openSettings()">
            <i class="fa fa-external-link" aria-hidden="true"></i> {{ t.openSystemSettings }}
          </button>
        } @else {
          <span class="help" [title]="t.cookiesHint">{{ t.cookiesHint }}</span>
        }
      }
    </div>

    <div class="foot">
      <span class="status" role="status" aria-live="polite">
        {{ t.summary(store.counts().videos, store.counts().invalid) }}
        @if (store.message() ?? store.startHint(); as message) {
          <span class="message">· {{ message }}</span>
        }
      </span>
      <span class="spacer"></span>
      <button
        type="button"
        class="btn btn-primary"
        [disabled]="!store.canStart()"
        (click)="store.start()"
      >
        <i class="fa fa-play" aria-hidden="true"></i> {{ t.start }}
      </button>
      <button type="button" class="btn" [disabled]="!store.busy()" (click)="store.cancel()">
        <i class="fa fa-stop" aria-hidden="true"></i> {{ t.cancel }}
      </button>
      <button
        type="button"
        class="btn"
        [disabled]="store.targetDir() === ''"
        (click)="store.showFolder()"
      >
        <i class="fa fa-folder-open-o" aria-hidden="true"></i> {{ t.showFolder }}
      </button>
    </div>
  `,
  styleUrl: './video-list.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '(keydown)': 'onKey($event)' },
})
export class VideoList {
  protected readonly store = inject(VideosStore);
  protected readonly diskAccess = inject(DiskAccessStore);
  protected readonly t = VIDEOS_TEXTS;
  protected readonly browsers = COOKIE_BROWSERS;
  protected readonly browserNames = COOKIE_BROWSER_NAMES;

  protected readonly rows = computed<readonly VideoTableRow[]>(() =>
    this.store.rows().map((row, i) => {
      const status = rowStatus(row);
      return {
        id: row.id,
        n: i + 1,
        url: row.url,
        file: row.file,
        targetName: row.targetName,
        duration: clock(row.durationSeconds),
        title: row.title ?? '',
        status: status.text,
        detail: status.detail ?? '',
        kind: status.kind,
        percent: rowPercent(row),
      };
    }),
  );

  protected onEdit(e: { id: string; field: EditField; value: string }): void {
    if (e.field === 'url') {
      this.store.setUrl(e.id, e.value);
    } else {
      this.store.setName(e.id, e.value);
    }
  }

  protected onCookies(value: string): void {
    // only a name of the list goes on – whatever the `<select>` was made to say
    const browser = COOKIE_BROWSERS.find((b) => b === value) ?? null;
    this.store.setCookiesBrowser(browser);
    if (browser !== null) {
      // looked at each time: the user may have switched it on in the meantime
      void this.diskAccess.refresh();
    }
  }

  /** The hint – or, after the button, that System Settings did not open. */
  protected readonly accessHint = computed(() => {
    const error = this.diskAccess.error();
    return error
      ? `${this.t.openSystemSettingsFailed} ${errorText(error)}`
      : this.t.diskAccessShort;
  });

  /** `Mod+Enter` anywhere in the list = Start. */
  protected onKey(evt: KeyboardEvent): void {
    if (evt.key === 'Enter' && (evt.metaKey || evt.ctrlKey) && this.store.canStart()) {
      evt.preventDefault();
      void this.store.start();
    }
  }
}
