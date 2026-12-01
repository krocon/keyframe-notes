import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { AboutApi } from './core/about/about-api';
import { setLanguage, systemLanguage } from './core/i18n/i18n';
import { APP_TEXTS } from './app-texts';
import { ToolStatus } from './features/tool-status/tool-status';

/** The window: title line and – for now – the status of the external tools (prompt 001, phase 1a). */
@Component({
  selector: 'app-root',
  imports: [ToolStatus],
  template: `
    <header class="title">
      <h1>{{ t.title }}</h1>
      @if (version(); as v) {
        <span class="version">{{ v }}</span>
      }
    </header>
    <main class="content">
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
    setLanguage(systemLanguage());
    inject(AboutApi)
      .getAppInfo()
      .then((info) => this.version.set(info.version))
      // without a backend (plain browser) the title simply has no version
      .catch(() => this.version.set(null));
  }
}
