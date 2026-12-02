import {
  ChangeDetectionStrategy,
  Component,
  computed,
  ElementRef,
  inject,
  output,
  signal,
} from '@angular/core';
import { AppError, errorText, toAppError } from '../../core/error/app-error';
import { SettingsApi } from '../../core/settings/settings-api';
import {
  AiLanguage,
  AiProviderKind,
  MAX_HEIGHTS,
  MODELS,
  Settings,
  UiLanguage,
} from '../../core/settings/settings.models';
import { SettingsStore } from '../../core/settings/settings.store';
import { INSTALL_HINTS } from '../../core/tools/install-hints';
import { ToolsStore } from '../../core/tools/tools.store';
import { CopyLine } from '../../shared/copy-line/copy-line';
import { Modal } from '../../shared/dialog/modal';
import { TextView } from '../../shared/text-view/text-view';
import { hitCount, RowKey, searchSettings, SECTION_IDS, SectionId } from './settings-logic';
import { SETTINGS_TEXTS } from './settings-texts';

/**
 * The settings: programs, slide detection, AI provider, API key and the production rules –
 * one tab each (APG, vertical: the arrow keys move, the tab in use is the only tab stop) and
 * a search over all of them. Layout and search follow the settings of Files and Folders
 * (`src/app/features/settings/settings-dialog.ts`, same author, MIT); unlike there, the tabs
 * stay while a search runs: it leaves the tabs with a hit and, in them, the rows it found.
 *
 * Every panel stays in the document and is only hidden, so what was typed in one tab is
 * still there after a look at another.
 * Works on a copy; "Save" hands it to Rust, which pulls every value into its range. The key
 * only travels towards Rust – the dialog never gets it back, only whether one is stored.
 */
@Component({
  selector: 'app-settings-dialog',
  imports: [CopyLine, Modal, TextView],
  template: `
    <app-modal [heading]="t.title" (dismissed)="closed.emit()">
      @if (store.problems().includes('newer')) {
        <p class="problem" role="alert">{{ t.newer }}</p>
      } @else if (store.problems().length) {
        <p class="problem" role="alert">{{ t.problems }}</p>
      }
      @if (error(); as e) {
        <p class="problem" role="alert">{{ text(e) }}</p>
      }

      <div class="settings">
        <input
          class="field search"
          type="search"
          spellcheck="false"
          autocomplete="off"
          [attr.aria-label]="t.search"
          [placeholder]="t.searchPlaceholder"
          [value]="query()"
          (input)="search($any($event.target).value)"
          (keydown.enter)="toFirstHit($event)"
        />
        <p class="sr-only" aria-live="polite">{{ liveText() }}</p>
        <div class="sections">
          <div
            class="tabs"
            role="tablist"
            aria-orientation="vertical"
            [attr.aria-label]="t.sections"
          >
            @for (id of sectionIds; track id) {
              <button
                type="button"
                role="tab"
                class="tab"
                [id]="'kn-set-tab-' + id"
                [attr.aria-controls]="'kn-set-panel-' + id"
                [attr.aria-selected]="current() === id"
                [tabindex]="current() === id ? 0 : -1"
                [disabled]="!reachable(id)"
                (click)="chosen.set(id)"
                (keydown)="onTabKey($event)"
              >
                <span>{{ t.tabs[id] }}</span>
                @if (found(id); as n) {
                  <span class="count" aria-hidden="true">{{ n }}</span>
                }
              </button>
            }
          </div>

          @if (nothingFound()) {
            <p class="empty">{{ t.noResults }}</p>
          }

          <div
            class="panel"
            role="tabpanel"
            id="kn-set-panel-general"
            aria-labelledby="kn-set-tab-general"
            [hidden]="!open('general')"
          >
            <div class="row" [hidden]="!show('uiLanguage')">
              <label>
                <span>{{ t.uiLanguage }}</span>
                <select
                  class="field"
                  [value]="draft().ui.language"
                  (change)="ui($any($event.target).value)"
                >
                  @for (l of uiLanguages; track l) {
                    <option [value]="l" [selected]="draft().ui.language === l">
                      {{ t.uiLanguages[l] }}
                    </option>
                  }
                </select>
              </label>
            </div>
            <div class="row" [hidden]="!show('maxHeight')">
              <label>
                <span>{{ t.maxHeight }}</span>
                <select class="field" (change)="download(+$any($event.target).value)">
                  @for (h of heights; track h) {
                    <option [value]="h" [selected]="draft().download.maxHeight === h">
                      {{ t.heightOf(h) }}
                    </option>
                  }
                </select>
              </label>
            </div>
          </div>

          <div
            class="panel"
            role="tabpanel"
            id="kn-set-panel-tools"
            aria-labelledby="kn-set-tab-tools"
            [hidden]="!open('tools')"
          >
            <div class="row" [hidden]="!show('toolsHint')">
              <p class="hint">{{ t.toolsHint }}</p>
            </div>
            @for (key of toolKeys; track key) {
              <div class="row" [hidden]="!show(key)">
                <label>
                  <span>{{ t[key] }}</span>
                  <input
                    class="field wide"
                    type="text"
                    spellcheck="false"
                    [placeholder]="t.pathPlaceholder"
                    [value]="draft().tools[key]"
                    (input)="tool(key, $any($event.target).value)"
                  />
                </label>
              </div>
            }
          </div>

          <div
            class="panel"
            role="tabpanel"
            id="kn-set-panel-whisper"
            aria-labelledby="kn-set-tab-whisper"
            [hidden]="!open('whisper')"
          >
            <div class="row" [hidden]="!show('whisperHint')">
              <p class="hint">{{ t.whisperHint }}</p>
            </div>
            <div class="row" [hidden]="!show('whisperInstall')">
              <span>{{ t.whisperInstall }}</span>
              <app-copy-line [text]="hints.whisperMac" />
            </div>
            <div class="row" [hidden]="!show('whisperPath')">
              <label>
                <span>{{ t.whisperPath }}</span>
                <input
                  class="field wide"
                  type="text"
                  spellcheck="false"
                  [placeholder]="t.pathPlaceholder"
                  [value]="draft().tools.whisperPath"
                  (input)="tool('whisperPath', $any($event.target).value)"
                />
              </label>
            </div>
            <div class="row" [hidden]="!show('whisperModels')">
              <span>{{ t.whisperModels }}</span>
              <app-copy-line [text]="hints.whisperModelsUrl" />
            </div>
            <div class="row" [hidden]="!show('whisperModel')">
              <label for="kn-whisper-model">{{ t.whisperModel }}</label>
              <span class="picked">
                <input
                  id="kn-whisper-model"
                  class="field wide"
                  type="text"
                  readonly
                  [value]="store.settings().whisper.modelPath"
                  [title]="store.settings().whisper.modelPath"
                  [placeholder]="t.whisperNoModel"
                />
                <button type="button" class="btn" (click)="pickModel()">
                  {{ t.whisperChoose }}
                </button>
                <button
                  type="button"
                  class="btn"
                  [disabled]="store.settings().whisper.modelPath === ''"
                  (click)="clearModel()"
                >
                  {{ t.whisperRemove }}
                </button>
              </span>
              <p class="hint">
                {{ t.whisperModelHint(hints.whisperModel, hints.whisperSmallModel) }}
              </p>
            </div>
          </div>

          <div
            class="panel"
            role="tabpanel"
            id="kn-set-panel-slides"
            aria-labelledby="kn-set-tab-slides"
            [hidden]="!open('slides')"
          >
            @for (f of slideNumbers; track f.key) {
              <div class="row" [hidden]="!show(f.label)">
                <label>
                  <span>{{ t[f.label] }}</span>
                  <input
                    class="field number"
                    type="number"
                    [min]="f.min"
                    [max]="f.max"
                    [step]="f.step"
                    [value]="draft().slides[f.key]"
                    (input)="slide(f.key, +$any($event.target).value)"
                  />
                </label>
              </div>
            }
            <div class="row" [hidden]="!show('mergeGrowing')">
              <label class="check">
                <input
                  type="checkbox"
                  [checked]="draft().slides.mergeGrowing"
                  (change)="slide('mergeGrowing', $any($event.target).checked)"
                />
                <span>{{ t.mergeGrowing }}</span>
              </label>
            </div>
          </div>

          <div
            class="panel"
            role="tabpanel"
            id="kn-set-panel-ai"
            aria-labelledby="kn-set-tab-ai"
            [hidden]="!open('ai')"
          >
            <div class="row" [hidden]="!show('provider')">
              <label>
                <span>{{ t.provider }}</span>
                <select class="field" (change)="ai('provider', $any($event.target).value)">
                  @for (p of providers; track p) {
                    <option [value]="p" [selected]="draft().ai.provider === p">
                      {{ t.providers[p] }}
                    </option>
                  }
                </select>
              </label>
            </div>
            <div class="row" [hidden]="!show('model')">
              <label>
                <span>{{ t.model }}</span>
                <input
                  class="field"
                  type="text"
                  list="kn-models"
                  spellcheck="false"
                  [value]="draft().ai.model"
                  (input)="ai('model', $any($event.target).value)"
                />
                <datalist id="kn-models">
                  @for (m of models; track m) {
                    <option [value]="m"></option>
                  }
                </datalist>
              </label>
            </div>
            <div class="row" [hidden]="!show('aiLanguage')">
              <label>
                <span>{{ t.aiLanguage }}</span>
                <select class="field" (change)="ai('language', $any($event.target).value)">
                  @for (l of aiLanguages; track l) {
                    <option [value]="l" [selected]="draft().ai.language === l">
                      {{ t.aiLanguages[l] }}
                    </option>
                  }
                </select>
              </label>
            </div>
            <div class="row" [hidden]="!show('images')">
              <label class="check">
                <input
                  type="checkbox"
                  [checked]="draft().ai.images"
                  (change)="ai('images', $any($event.target).checked)"
                />
                <span>{{ t.images }}</span>
              </label>
            </div>
            <div class="row" [hidden]="!show('fallbacks')">
              <label class="check">
                <input
                  type="checkbox"
                  [checked]="draft().ai.fallbacks"
                  (change)="ai('fallbacks', $any($event.target).checked)"
                />
                <span>{{ t.fallbacks }}</span>
              </label>
            </div>
            <div class="row" [hidden]="!show('key')">
              <label>
                <span>{{ t.key }}</span>
                <input
                  class="field wide"
                  type="password"
                  autocomplete="off"
                  [placeholder]="t.keyPlaceholder"
                  [value]="newKey()"
                  (input)="newKey.set($any($event.target).value)"
                />
              </label>
              <p class="hint">
                {{ hasKey() ? t.keyStored : t.keyMissing }}
                @if (hasKey()) {
                  <button type="button" class="btn" (click)="deleteKey()">
                    {{ t.keyDelete }}
                  </button>
                }
              </p>
            </div>
          </div>

          <div
            class="panel rules"
            role="tabpanel"
            id="kn-set-panel-rules"
            aria-labelledby="kn-set-tab-rules"
            [hidden]="!open('rules')"
          >
            <p class="hint">{{ t.rulesHint }}</p>
            @if (rulesLoaded()) {
              <app-text-view
                class="rules-editor"
                [value]="rulesAtOpen()"
                [readonly]="false"
                [label]="t.rules"
                (valueChange)="rules.set($event)"
              />
            }
          </div>
        </div>
      </div>

      <ng-container actions>
        <button type="button" class="btn" (click)="closed.emit()">{{ t.cancel }}</button>
        <button type="button" class="btn btn-primary" [disabled]="saving()" (click)="save()">
          {{ t.save }}
        </button>
      </ng-container>
    </app-modal>
  `,
  styleUrl: './settings-dialog.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class SettingsDialog {
  protected readonly store = inject(SettingsStore);
  private readonly api = inject(SettingsApi);
  private readonly tools = inject(ToolsStore);
  protected readonly t = SETTINGS_TEXTS;
  protected readonly hints = INSTALL_HINTS;
  private readonly host: ElementRef<HTMLElement> = inject(ElementRef);

  readonly closed = output<void>();

  protected readonly uiLanguages: readonly UiLanguage[] = ['system', 'en', 'de'];
  protected readonly aiLanguages: readonly AiLanguage[] = ['video', 'de', 'en'];
  protected readonly providers: readonly AiProviderKind[] = ['off', 'anthropic', 'claudeCli'];
  protected readonly heights = MAX_HEIGHTS;
  protected readonly models = MODELS;
  protected readonly toolKeys = ['ytDlpPath', 'ffmpegPath', 'jsRuntimePath'] as const;
  protected readonly slideNumbers = [
    { key: 'changeThreshold', label: 'changeThreshold', min: 1, max: 60, step: 1 },
    { key: 'minDwellSeconds', label: 'minDwellSeconds', min: 1, max: 60, step: 0.5 },
    { key: 'sameThreshold', label: 'sameThreshold', min: 0, max: 32, step: 1 },
    { key: 'max', label: 'maxSlides', min: 1, max: 1000, step: 1 },
  ] as const;

  protected readonly draft = signal<Settings>(this.store.settings());
  /** The rules as they were when the dialog opened – the editor starts from them. */
  protected readonly rulesAtOpen = signal('');
  protected readonly rules = signal('');
  protected readonly rulesLoaded = signal(false);
  protected readonly hasKey = signal(false);
  protected readonly newKey = signal('');
  protected readonly saving = signal(false);
  protected readonly error = signal<AppError | null>(null);

  protected readonly text = errorText;

  protected readonly sectionIds = SECTION_IDS;
  /** The tab the user chose; a search may show another one, see `current`. */
  protected readonly chosen = signal<SectionId>('general');
  protected readonly query = signal('');
  protected readonly searching = computed(() => this.query().trim() !== '');
  private readonly hits = computed(() => searchSettings(this.query()));
  protected readonly nothingFound = computed(() => this.searching() && this.hits().length === 0);
  /** The tab that is shown: the chosen one, or the first with a hit if the chosen has none. */
  protected readonly current = computed<SectionId>(() => {
    const hits = this.hits();
    const chosen = this.chosen();
    return hits.length === 0 || hits.some((h) => h.id === chosen) ? chosen : hits[0].id;
  });
  /** The rows a search leaves; `null` without a search – then every row is shown. */
  private readonly rows = computed<ReadonlySet<RowKey> | null>(() =>
    this.searching() ? new Set(this.hits().flatMap((h) => h.rows)) : null,
  );
  protected readonly liveText = computed(() =>
    !this.searching()
      ? ''
      : this.nothingFound()
        ? this.t.noResults
        : this.t.results(hitCount(this.hits())),
  );

  constructor() {
    this.api
      .loadRules()
      .then((text) => {
        this.rulesAtOpen.set(text);
        this.rules.set(text);
      })
      .catch((err) => this.error.set(toAppError(err)))
      .finally(() => this.rulesLoaded.set(true));
    this.api
      .hasKey()
      .then((has) => this.hasKey.set(has))
      .catch(() => this.hasKey.set(false));
  }

  /** A search leads to the first tab with a hit – and leaves the user there when it ends. */
  protected search(query: string): void {
    this.query.set(query);
    this.chosen.set(this.current());
  }

  protected show(row: RowKey): boolean {
    return this.rows()?.has(row) ?? true;
  }

  /** Hits in this tab while a search runs, else 0. */
  protected found(id: SectionId): number {
    return this.hits().find((h) => h.id === id)?.rows.length ?? 0;
  }

  protected reachable(id: SectionId): boolean {
    return !this.searching() || this.found(id) > 0;
  }

  protected open(id: SectionId): boolean {
    return this.current() === id && !this.nothingFound();
  }

  /** APG tabs (vertical): ↑/↓ move and select, Home/End the first/last – past tabs without a hit. */
  protected onTabKey(evt: KeyboardEvent): void {
    const ids = this.sectionIds.filter((id) => this.reachable(id));
    const step = evt.key === 'ArrowDown' ? 1 : evt.key === 'ArrowUp' ? -1 : 0;
    const to =
      evt.key === 'Home'
        ? ids[0]
        : evt.key === 'End'
          ? ids[ids.length - 1]
          : step !== 0
            ? ids[(ids.indexOf(this.current()) + step + ids.length) % ids.length]
            : undefined;
    if (!to) {
      return;
    }
    evt.preventDefault();
    this.chosen.set(to);
    this.host.nativeElement.querySelector<HTMLElement>(`#kn-set-tab-${to}`)?.focus();
  }

  /** Enter in the search field: on to the first control the search found. */
  protected toFirstHit(evt: Event): void {
    evt.preventDefault();
    this.host.nativeElement
      .querySelector<HTMLElement>(
        '.panel:not([hidden]) .row:not([hidden]) :is(input, select, textarea, button)',
      )
      ?.focus();
  }

  protected ui(language: UiLanguage): void {
    this.draft.update((d) => ({ ...d, ui: { language } }));
  }

  protected download(maxHeight: number): void {
    this.draft.update((d) => ({ ...d, download: { maxHeight } }));
  }

  protected tool(key: keyof Settings['tools'], value: string): void {
    this.draft.update((d) => ({ ...d, tools: { ...d.tools, [key]: value } }));
  }

  protected slide(key: keyof Settings['slides'], value: number | boolean): void {
    this.draft.update((d) => ({ ...d, slides: { ...d.slides, [key]: value } }));
  }

  protected ai(key: keyof Settings['ai'], value: string | boolean): void {
    this.draft.update((d) => ({ ...d, ai: { ...d.ai, [key]: value } }));
  }

  /** "Choose…": the file dialog of the system – Rust remembers the model at once. */
  protected async pickModel(): Promise<void> {
    try {
      const path = await this.api.pickWhisperModel();
      if (path !== null) {
        this.store.setWhisperModel(path);
      }
      this.error.set(null);
    } catch (err) {
      this.error.set(toAppError(err));
    }
  }

  protected async clearModel(): Promise<void> {
    try {
      await this.api.clearWhisperModel();
      this.store.setWhisperModel('');
    } catch (err) {
      this.error.set(toAppError(err));
    }
  }

  protected async deleteKey(): Promise<void> {
    try {
      await this.api.deleteKey();
      this.hasKey.set(false);
    } catch (err) {
      this.error.set(toAppError(err));
    }
  }

  protected async save(): Promise<void> {
    this.saving.set(true);
    this.error.set(null);
    try {
      const key = this.newKey().trim();
      if (key !== '') {
        await this.api.setKey(key);
        this.newKey.set('');
      }
      await this.api.saveRules(this.rules());
      await this.store.save(this.draft());
      // other paths may find other programs
      void this.tools.refresh();
      this.closed.emit();
    } catch (err) {
      this.error.set(toAppError(err));
    }
    this.saving.set(false);
  }
}
