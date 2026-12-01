import { ChangeDetectionStrategy, Component, inject, output, signal } from '@angular/core';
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
import { SETTINGS_TEXTS } from './settings-texts';

/**
 * The settings: programs, slide detection, AI provider, API key and the production rules.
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

      <fieldset>
        <legend>{{ t.general }}</legend>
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
      </fieldset>

      <fieldset>
        <legend>{{ t.tools }}</legend>
        @for (key of toolKeys; track key) {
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
        }
      </fieldset>

      <fieldset>
        <legend>{{ t.whisper }}</legend>
        <p class="hint">{{ t.whisperHint }}</p>
        <span>{{ t.whisperInstall }}</span>
        <app-copy-line [text]="hints.whisperMac" />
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
        <span>{{ t.whisperModels }}</span>
        <app-copy-line [text]="hints.whisperModelsUrl" />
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
          <button type="button" class="btn" (click)="pickModel()">{{ t.whisperChoose }}</button>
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
      </fieldset>

      <fieldset>
        <legend>{{ t.slides }}</legend>
        @for (f of slideNumbers; track f.key) {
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
        }
        <label class="check">
          <input
            type="checkbox"
            [checked]="draft().slides.mergeGrowing"
            (change)="slide('mergeGrowing', $any($event.target).checked)"
          />
          <span>{{ t.mergeGrowing }}</span>
        </label>
      </fieldset>

      <fieldset>
        <legend>{{ t.ai }}</legend>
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
        <label class="check">
          <input
            type="checkbox"
            [checked]="draft().ai.images"
            (change)="ai('images', $any($event.target).checked)"
          />
          <span>{{ t.images }}</span>
        </label>
        <label class="check">
          <input
            type="checkbox"
            [checked]="draft().ai.fallbacks"
            (change)="ai('fallbacks', $any($event.target).checked)"
          />
          <span>{{ t.fallbacks }}</span>
        </label>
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
            <button type="button" class="btn" (click)="deleteKey()">{{ t.keyDelete }}</button>
          }
        </p>
      </fieldset>

      <fieldset class="rules">
        <legend>{{ t.rules }}</legend>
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
      </fieldset>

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
