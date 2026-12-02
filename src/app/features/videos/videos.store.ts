import { computed, inject, Injectable, signal } from '@angular/core';
import { AppError, errorText, toAppError } from '../../core/error/app-error';
import { JobsApi } from '../../core/jobs/jobs-api';
import {
  CookieBrowser,
  DropInput,
  JobEvent,
  MAX_ROWS,
  StageId,
  StageState,
} from '../../core/jobs/jobs.models';
import { ClipboardApi } from '../../core/os/clipboard';
import { ResultsApi } from '../../core/results/results-api';
import { SettingsApi } from '../../core/settings/settings-api';
import {
  AiProviderKind,
  CONSENT_VERSION,
  consentCovers,
} from '../../core/settings/settings.models';
import { SettingsStore } from '../../core/settings/settings.store';
import { ToolsStore } from '../../core/tools/tools.store';
import {
  applyEvent,
  checkFits,
  counts,
  isBlank,
  newRow,
  startable,
  toInput,
  VideoRow,
} from './videos-logic';
import { VIDEOS_TEXTS } from './videos-texts';

type JobKind = 'process' | 'suggestNames';

/**
 * The list of videos and the one job that may run (root). Rows are checked by Rust after
 * every change – without the network; the network is only touched by "Suggest names" and
 * "Start". An answer that a newer request overtook is dropped.
 */
@Injectable({ providedIn: 'root' })
export class VideosStore {
  private readonly jobs = inject(JobsApi);
  private readonly results = inject(ResultsApi);
  private readonly settingsApi = inject(SettingsApi);
  private readonly clipboard = inject(ClipboardApi);
  private readonly settings = inject(SettingsStore);
  private readonly tools = inject(ToolsStore);
  private nextId = 1;
  private checkSequence = 0;

  private readonly _rows = signal<readonly VideoRow[]>([this.blank()]);
  private readonly _selectedId = signal<string | null>(null);
  private readonly _job = signal<{ id: number | null; kind: JobKind } | null>(null);
  private readonly _message = signal<string | null>(null);
  private readonly _revision = signal(0);
  private readonly _consentFor = signal<AiProviderKind | null>(null);
  private readonly _cookiesBrowser = signal<CookieBrowser | null>(null);

  readonly rows = this._rows.asReadonly();
  readonly selectedId = this._selectedId.asReadonly();
  /** A line for the status area: what the last action did. */
  readonly message = this._message.asReadonly();
  /** Counts up whenever a job ended – results on screen may be stale then. */
  readonly revision = this._revision.asReadonly();
  /** The provider the user has to confirm before the start (the dialog is open). */
  readonly consentFor = this._consentFor.asReadonly();
  /**
   * The browser yt-dlp reads the cookies from, for the jobs of this window – never stored:
   * handing over a signed-in session is chosen each time the app is opened.
   */
  readonly cookiesBrowser = this._cookiesBrowser.asReadonly();

  readonly targetDir = computed(() => this.settings.settings().target.dir);
  readonly busy = computed(() => this._job() !== null);
  readonly processing = computed(() => this._job()?.kind === 'process');
  readonly counts = computed(() => counts(this._rows()));
  readonly selected = computed(() => this._rows().find((r) => r.id === this._selectedId()) ?? null);
  /**
   * The programs the rows that would start need: ffmpeg always, yt-dlp only for a URL – a
   * list of video files of this machine runs without it.
   */
  private readonly toolsFit = computed(() => {
    const report = this.tools.report();
    if (!report || report.ffmpeg.state !== 'ok') {
      return false;
    }
    // what Rust said the source is counts – not how the row came into the list
    return (
      report.ytDlp.state === 'ok' || startable(this._rows()).every((r) => r.check?.kind === 'file')
    );
  });
  readonly canStart = computed(
    () =>
      !this.busy() &&
      this.targetDir() !== '' &&
      this.toolsFit() &&
      startable(this._rows()).length > 0,
  );
  readonly canSuggest = computed(
    () =>
      !this.busy() &&
      this.tools.ready() &&
      this._rows().some((r) => !r.file && r.url.trim() !== ''),
  );
  /** Why "Start" is off although there are rows. */
  readonly startHint = computed(() => {
    if (this.busy() || this.counts().videos === 0) {
      return null;
    }
    if (this.targetDir() === '') {
      return VIDEOS_TEXTS.needTarget;
    }
    return this.tools.report() !== null && !this.toolsFit() ? VIDEOS_TEXTS.needTools : null;
  });

  private blank(url = ''): VideoRow {
    return newRow(`r${this.nextId++}`, url);
  }

  private patch(id: string, change: (row: VideoRow) => VideoRow): void {
    this._rows.update((rows) => rows.map((r) => (r.id === id ? change(r) : r)));
  }

  addRow(): void {
    const row = this.blank();
    this._rows.update((rows) => [...rows, row]);
    this._selectedId.set(row.id);
  }

  removeRow(id: string): void {
    if (this.processing()) {
      return;
    }
    this._rows.update((rows) => {
      const rest = rows.filter((r) => r.id !== id);
      return rest.length ? rest : [this.blank()];
    });
    if (this._selectedId() === id) {
      this._selectedId.set(null);
    }
    void this.check();
  }

  /**
   * The stages of a folder as Rust read them – after a change made by hand (a summary pasted
   * where only the request was), the row of that folder says how far the video is now.
   */
  applyResult(
    targetName: string,
    stages: Readonly<Partial<Record<StageId, { readonly state: StageState }>>>,
  ): void {
    if (this.processing()) {
      return;
    }
    this._rows.update((rows) =>
      rows.map((r) => {
        if (r.targetName.trim() !== targetName || Object.keys(r.stages).length === 0) {
          return r;
        }
        const next: Partial<Record<StageId, StageState>> = { ...r.stages };
        for (const id of Object.keys(r.stages) as StageId[]) {
          const state = stages[id]?.state;
          if (state && state !== 'running') {
            next[id] = state;
          }
        }
        return { ...r, stages: next };
      }),
    );
  }

  select(id: string | null): void {
    this._selectedId.set(id);
  }

  setUrl(id: string, url: string): void {
    // the source of a file row is the text Rust handed out – it is not typed over
    if (this._rows().find((r) => r.id === id)?.file) {
      return;
    }
    this.edit(id, (r) => ({ ...r, url, title: null, durationSeconds: null }));
  }

  setName(id: string, targetName: string): void {
    this.edit(id, (r) => ({ ...r, targetName }));
  }

  /** A typed change: what the row said about an earlier run no longer holds. */
  private edit(id: string, change: (row: VideoRow) => VideoRow): void {
    if (this.processing()) {
      return;
    }
    this.patch(id, (r) => ({
      ...change(r),
      check: null,
      stages: {},
      error: null,
      cancelled: false,
    }));
    void this.check();
  }

  /** Asks Rust about every row that has something in it. */
  async check(): Promise<void> {
    const mine = ++this.checkSequence;
    const inputs = this._rows()
      .filter((r) => !isBlank(r))
      .map(toInput);
    if (inputs.length === 0) {
      return;
    }
    try {
      const checks = await this.jobs.checkRows(this.targetDir(), inputs);
      if (mine !== this.checkSequence) {
        return;
      }
      const byId = new Map(checks.map((c) => [c.id, c]));
      const sent = new Map(inputs.map((i) => [i.id, i]));
      this._rows.update((rows) =>
        rows.map((r) => {
          const input = sent.get(r.id);
          const check = byId.get(r.id);
          return input && check && checkFits(r, input) ? { ...r, check } : r;
        }),
      );
    } catch (err) {
      if (mine === this.checkSequence) {
        this._message.set(errorText(toAppError(err)));
      }
    }
  }

  /**
   * Rows that still fit: Rust checks at most `MAX_ROWS` at once, and a list beyond that is
   * not checked at all – nothing in it could start.
   */
  private room(): number {
    return MAX_ROWS - this._rows().filter((r) => !isBlank(r)).length;
  }

  /** "Paste from the clipboard": every line with a URL becomes a row. */
  async paste(): Promise<void> {
    if (this.processing()) {
      return;
    }
    let text: string;
    try {
      text = await this.clipboard.readText();
    } catch {
      this._message.set(VIDEOS_TEXTS.pasteRefused);
      return;
    }
    try {
      const lines = await this.jobs.parseUrlLines(text);
      const known = new Set(this._rows().map((r) => r.url.trim()));
      const fresh = lines.urls.filter((u) => !known.has(u));
      if (fresh.length === 0) {
        this._message.set(VIDEOS_TEXTS.pasteNothing);
        return;
      }
      const taken = fresh.slice(0, Math.max(0, this.room()));
      if (taken.length === 0) {
        this._message.set(VIDEOS_TEXTS.listFull(MAX_ROWS));
        return;
      }
      this._rows.update((rows) => [
        ...rows.filter((r) => !isBlank(r)),
        ...taken.map((u) => this.blank(u)),
      ]);
      this._message.set(
        VIDEOS_TEXTS.pasted(taken.length, lines.skipped + lines.urls.length - taken.length),
      );
      void this.check();
    } catch (err) {
      this._message.set(errorText(toAppError(err)));
    }
  }

  /**
   * Links dragged from a browser onto the window: every one becomes a row, named after the
   * title the drag carried for it. Without the network – a row without a name waits for
   * "Suggest names". `files`: the drag (also) carried files.
   */
  async dropLinks(drop: DropInput, files = false): Promise<void> {
    if (this.processing()) {
      return;
    }
    const nothing = files ? VIDEOS_TEXTS.dropFiles : VIDEOS_TEXTS.dropNothing;
    // titles alone make no row: without a line of text there is nothing to ask Rust about
    if (drop.uriList.trim() === '' && drop.plain.trim() === '') {
      this._message.set(nothing);
      return;
    }
    try {
      const { links, skipped } = await this.jobs.parseDroppedLinks(drop);
      if (this.processing()) {
        // a job started while Rust looked at the drop: the list is its list now
        return;
      }
      const known = new Set(this._rows().map((r) => r.url.trim()));
      const fresh = links.filter((l) => !known.has(l.url));
      if (fresh.length === 0) {
        this._message.set(links.length > 0 ? VIDEOS_TEXTS.dropKnown(links.length) : nothing);
        return;
      }
      const taken = fresh.slice(0, Math.max(0, this.room()));
      if (taken.length === 0) {
        this._message.set(VIDEOS_TEXTS.listFull(MAX_ROWS));
        return;
      }
      const rows = taken.map((l) => ({
        ...newRow(`r${this.nextId++}`, l.url, l.suggestedName),
        title: l.title === '' ? null : l.title,
      }));
      this._rows.update((old) => [...old.filter((r) => !isBlank(r)), ...rows]);
      this._selectedId.set(rows[0].id);
      const added = VIDEOS_TEXTS.dropped(taken.length, skipped + links.length - taken.length);
      const unnamed = rows.filter((r) => r.targetName === '').length;
      this._message.set(unnamed ? `${added} · ${VIDEOS_TEXTS.dropNoNames(unnamed)}` : added);
      void this.check();
    } catch (err) {
      this._message.set(errorText(toAppError(err)));
    }
  }

  /** "Add files…": the file dialog of the system; every chosen video becomes a row. */
  async addFiles(): Promise<void> {
    if (this.processing()) {
      return;
    }
    try {
      const { files: picked, skipped } = await this.jobs.pickVideoFiles();
      if (picked.length === 0 && skipped === 0) {
        return;
      }
      const known = new Set(
        this._rows()
          .filter((r) => r.file)
          .map((r) => r.url),
      );
      const fresh = picked.filter((p) => !known.has(p.path));
      if (fresh.length > 0) {
        this._rows.update((rows) => [
          ...rows.filter((r) => !isBlank(r)),
          ...fresh.map((p) => ({
            ...newRow(`r${this.nextId++}`, p.path, p.suggestedName, true),
            title: p.title,
          })),
        ]);
        void this.check();
      }
      const added = VIDEOS_TEXTS.filesAdded(fresh.length, picked.length - fresh.length);
      this._message.set(skipped ? `${added} · ${VIDEOS_TEXTS.filesSkipped(skipped)}` : added);
    } catch (err) {
      this._message.set(errorText(toAppError(err)));
    }
  }

  /** The choice of "Cookies from browser"; `null` = none. Not while a job runs. */
  setCookiesBrowser(browser: CookieBrowser | null): void {
    if (!this.busy()) {
      this._cookiesBrowser.set(browser);
    }
  }

  /** "Suggest names": asks for the titles of the rows without a name – goes to the network. */
  async suggestNames(): Promise<void> {
    if (!this.canSuggest()) {
      return;
    }
    const rows = this._rows()
      .filter((r) => !r.file && r.url.trim() !== '' && r.targetName.trim() === '')
      .map((r) => ({ id: r.id, url: r.url.trim() }));
    if (rows.length === 0) {
      return;
    }
    await this.run(
      'suggestNames',
      { kind: 'suggestNames', rows, cookiesBrowser: this._cookiesBrowser() },
      new Set(rows.map((r) => r.id)),
    );
  }

  /** "Start". With an AI provider that was not confirmed yet, the consent dialog opens first. */
  async start(): Promise<void> {
    if (!this.canStart()) {
      return;
    }
    const ai = this.settings.settings().ai;
    // a consent counts for the text it was given for – an older one is asked for again
    const confirmed = consentCovers(ai) && ai.consent.includes(ai.provider);
    if (ai.provider !== 'off' && !confirmed) {
      this._consentFor.set(ai.provider);
      return;
    }
    const rows = startable(this._rows());
    await this.run(
      'process',
      {
        kind: 'process',
        targetDir: this.targetDir(),
        rows: rows.map(toInput),
        cookiesBrowser: this._cookiesBrowser(),
      },
      new Set(rows.map((r) => r.id)),
    );
  }

  /** The answer of the consent dialog: `true` remembers it and starts. */
  async answerConsent(yes: boolean): Promise<void> {
    const provider = this._consentFor();
    this._consentFor.set(null);
    if (!yes || !provider) {
      return;
    }
    const s = this.settings.settings();
    try {
      // what other providers were told before today's text does not carry over
      const others = consentCovers(s.ai) ? s.ai.consent : [];
      await this.settings.save({
        ...s,
        ai: {
          ...s.ai,
          consent: [...others.filter((p) => p !== provider), provider],
          consentVersion: CONSENT_VERSION,
          // the dialog named the pictures exactly when they are sent
          consentImages: s.ai.images,
        },
      });
    } catch (err) {
      this._message.set(errorText(toAppError(err)));
      return;
    }
    await this.start();
  }

  private async run(
    kind: JobKind,
    spec: Parameters<JobsApi['start']>[0],
    ids: ReadonlySet<string>,
  ): Promise<void> {
    this._job.set({ id: null, kind });
    this._message.set(null);
    this._rows.update((rows) =>
      rows.map((r) =>
        ids.has(r.id)
          ? {
              ...r,
              inJob: true,
              running: null,
              progress: null,
              stages: {},
              error: null,
              cancelled: false,
            }
          : r,
      ),
    );
    try {
      const id = await this.jobs.start(spec, (event) => this.onEvent(event));
      // the job may have ended before its id arrived
      this._job.update((j) => (j ? { ...j, id } : j));
    } catch (err) {
      this.end(VIDEOS_TEXTS.jobEnd.failed, toAppError(err), false);
    }
  }

  private onEvent(event: JobEvent): void {
    if (event.type === 'row') {
      this.patch(event.rowId, (r) => applyEvent(r, event));
      return;
    }
    this.end(VIDEOS_TEXTS.jobEnd[event.state], event.error ?? null, event.state === 'cancelled');
  }

  private end(text: string, error: AppError | null, cancelled: boolean): void {
    const wasProcess = this.processing();
    this._job.set(null);
    this._rows.update((rows) =>
      rows.map((r) =>
        r.inJob
          ? {
              ...r,
              inJob: false,
              running: null,
              progress: null,
              cancelled: cancelled && r.stages.remakePrompt === undefined && !r.error,
            }
          : r,
      ),
    );
    this._message.set(wasProcess || error ? (error ? `${text} ${errorText(error)}` : text) : null);
    this._revision.update((n) => n + 1);
    void this.check();
  }

  async cancel(): Promise<void> {
    const id = this._job()?.id;
    if (id !== null && id !== undefined) {
      await this.jobs.cancel(id).catch(() => undefined);
    }
  }

  /** "Choose…": the folder dialog of the system. */
  async pickTarget(): Promise<void> {
    if (this.busy()) {
      return;
    }
    try {
      const dir = await this.settingsApi.pickTargetDir();
      if (dir !== null) {
        this.settings.setTargetDir(dir);
        void this.check();
      }
    } catch (err) {
      this._message.set(errorText(toAppError(err)));
    }
  }

  /** "Show folder": the folder of the selected video, else the target folder. */
  async showFolder(): Promise<void> {
    const name = this.selected()?.targetName.trim() || null;
    try {
      await this.results.showFolder(this.targetDir(), name);
    } catch (err) {
      this._message.set(errorText(toAppError(err)));
    }
  }
}
