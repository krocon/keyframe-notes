import { ApplicationConfig, provideBrowserGlobalErrorListeners } from '@angular/core';
import { AboutApi, TauriAboutApi } from './core/about/about-api';
import { TauriToolsApi, ToolsApi } from './core/tools/tools-api';

/** The only place where the facades get their Tauri implementation (CLAUDE.md §4). */
export const appConfig: ApplicationConfig = {
  providers: [
    provideBrowserGlobalErrorListeners(),
    { provide: AboutApi, useClass: TauriAboutApi },
    { provide: ToolsApi, useClass: TauriToolsApi },
  ],
};
