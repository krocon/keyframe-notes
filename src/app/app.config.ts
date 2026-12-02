import { ApplicationConfig, provideBrowserGlobalErrorListeners } from '@angular/core';
import { AboutApi, TauriAboutApi } from './core/about/about-api';
import { DiskAccessApi, TauriDiskAccessApi } from './core/diskaccess/disk-access-api';
import { JobsApi, TauriJobsApi } from './core/jobs/jobs-api';
import { ClipboardApi, WebClipboardApi } from './core/os/clipboard';
import { ResultsApi, TauriResultsApi } from './core/results/results-api';
import { SettingsApi, TauriSettingsApi } from './core/settings/settings-api';
import { TauriToolsApi, ToolsApi } from './core/tools/tools-api';

/** The only place where the facades get their Tauri implementation (CLAUDE.md §4). */
export const appConfig: ApplicationConfig = {
  providers: [
    provideBrowserGlobalErrorListeners(),
    { provide: AboutApi, useClass: TauriAboutApi },
    { provide: ToolsApi, useClass: TauriToolsApi },
    { provide: DiskAccessApi, useClass: TauriDiskAccessApi },
    { provide: SettingsApi, useClass: TauriSettingsApi },
    { provide: JobsApi, useClass: TauriJobsApi },
    { provide: ResultsApi, useClass: TauriResultsApi },
    { provide: ClipboardApi, useClass: WebClipboardApi },
  ],
};
