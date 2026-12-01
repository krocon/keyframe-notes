import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { AboutApi } from './core/about/about-api';
import { SettingsStore } from './core/settings/settings.store';
import { APP_TEXTS } from './app-texts';
import { ResultView } from './features/result/result-view';
import { ConsentDialog } from './features/settings/consent-dialog';
import { SettingsDialog } from './features/settings/settings-dialog';
import { SETTINGS_TEXTS } from './features/settings/settings-texts';
import { ToolStatus } from './features/tool-status/tool-status';
import { LinkDrop } from './features/videos/link-drop';
import { VideoList } from './features/videos/video-list';

/**
 * The window: first the status of the external tools (one line while all is well) with the
 * settings beside it, then the list of videos, below the result of the selected row. A link
 * dragged from a browser may be dropped anywhere on it (`LinkDrop`). The
 * product name is in the title bar of the window; the version is the tooltip of the settings.
 */
@Component({
  selector: 'app-root',
  imports: [ToolStatus, VideoList, ResultView, SettingsDialog, ConsentDialog, LinkDrop],
  template: `
    <main class="content">
      <div class="top">
        <app-tool-status class="tools" />
        <button
          type="button"
          class="btn settings"
          [title]="about()"
          (click)="settingsOpen.set(true)"
        >
          <i class="fa fa-cog" aria-hidden="true"></i> {{ s.open }}
        </button>
      </div>
      <app-video-list class="videos" />
      <app-result-view class="result" />
    </main>
    @if (settingsOpen()) {
      <app-settings-dialog (closed)="settingsOpen.set(false)" />
    }
    <app-consent-dialog />
    <app-link-drop />
  `,
  styleUrl: './app.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class App {
  protected readonly t = APP_TEXTS;
  protected readonly s = SETTINGS_TEXTS;
  protected readonly version = signal<string | null>(null);
  protected readonly settingsOpen = signal(false);
  /** Product and version, e.g. "Keyframe Notes 0.1.0". */
  protected readonly about = computed(() => {
    const version = this.version();
    return version ? `${this.t.title} ${version}` : this.t.title;
  });

  constructor() {
    // the settings bring the language and the target folder
    void inject(SettingsStore).load();
    inject(AboutApi)
      .getAppInfo()
      .then((info) => this.version.set(info.version))
      // without a backend (plain browser) there simply is no version
      .catch(() => this.version.set(null));
  }
}
