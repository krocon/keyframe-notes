import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { AboutApi } from './core/about/about-api';
import { SettingsStore } from './core/settings/settings.store';
import { APP_TEXTS } from './app-texts';
import { ToolStatus } from './features/tool-status/tool-status';
import { VideoList } from './features/videos/video-list';

/** The window: title line, the list of videos and the status of the external tools. */
@Component({
  selector: 'app-root',
  imports: [ToolStatus, VideoList],
  template: `
    <header class="title">
      <h1>{{ t.title }}</h1>
      @if (version(); as v) {
        <span class="version">{{ v }}</span>
      }
    </header>
    <main class="content">
      <app-video-list class="videos" />
      <app-tool-status />
    </main>
  `,
  styleUrl: './app.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class App {
  protected readonly t = APP_TEXTS;
  protected readonly version = signal<string | null>(null);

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
