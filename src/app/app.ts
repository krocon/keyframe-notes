import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { AboutApi } from './core/about/about-api';
import { SettingsStore } from './core/settings/settings.store';
import { APP_TEXTS } from './app-texts';
import { ResultView } from './features/result/result-view';
import { ConsentDialog } from './features/settings/consent-dialog';
import { SettingsDialog } from './features/settings/settings-dialog';
import { SETTINGS_TEXTS } from './features/settings/settings-texts';
import { ToolStatus } from './features/tool-status/tool-status';
import { VideoList } from './features/videos/video-list';

/**
 * The window: the title line with the settings, above the list of videos, below the result
 * of the selected row. The status of the external tools is one line while all is well.
 */
@Component({
  selector: 'app-root',
  imports: [ToolStatus, VideoList, ResultView, SettingsDialog, ConsentDialog],
  template: `
    <header class="title">
      <h1>{{ t.title }}</h1>
      @if (version(); as v) {
        <span class="version">{{ v }}</span>
      }
      <span class="spacer"></span>
      <button type="button" class="btn" (click)="settingsOpen.set(true)">
        <i class="fa fa-cog" aria-hidden="true"></i> {{ s.open }}
      </button>
    </header>
    <main class="content">
      <app-tool-status />
      <app-video-list class="videos" />
      <app-result-view class="result" />
    </main>
    @if (settingsOpen()) {
      <app-settings-dialog (closed)="settingsOpen.set(false)" />
    }
    <app-consent-dialog />
  `,
  styleUrl: './app.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class App {
  protected readonly t = APP_TEXTS;
  protected readonly s = SETTINGS_TEXTS;
  protected readonly version = signal<string | null>(null);
  protected readonly settingsOpen = signal(false);

  constructor() {
    // the settings bring the language and the target folder
    void inject(SettingsStore).load();
    inject(AboutApi)
      .getAppInfo()
      .then((info) => this.version.set(info.version))
      // without a backend (plain browser) the title simply has no version
      .catch(() => this.version.set(null));
  }
}
