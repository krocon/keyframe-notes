import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { SettingsStore } from '../../core/settings/settings.store';
import { Modal } from '../../shared/dialog/modal';
import { VideosStore } from '../videos/videos.store';
import { SETTINGS_TEXTS } from './settings-texts';

/**
 * Before the first request to an AI provider: what is sent where. The answer is remembered
 * per provider (`ai.consent`); without a yes nothing starts.
 */
@Component({
  selector: 'app-consent-dialog',
  imports: [Modal],
  template: `
    @if (videos.consentFor(); as provider) {
      <app-modal [heading]="t.consentTitle" (dismissed)="videos.answerConsent(false)">
        <p>{{ t.consentWhat(t.providers[provider], ai().model) }}</p>
        <ul>
          <li>{{ t.consentItems.transcript }}</li>
          <li>{{ t.consentItems.numbers }}</li>
          @if (provider === 'anthropic' && ai().images) {
            <li>{{ t.consentItems.images }}</li>
          }
        </ul>
        @if (provider === 'claudeCli') {
          <p>{{ t.consentCli }}</p>
        }
        <p class="muted">{{ t.consentOnce }}</p>
        <ng-container actions>
          <button type="button" class="btn" (click)="videos.answerConsent(false)">
            {{ t.cancel }}
          </button>
          <button type="button" class="btn btn-primary" (click)="videos.answerConsent(true)">
            {{ t.consentYes }}
          </button>
        </ng-container>
      </app-modal>
    }
  `,
  styles: `
    p,
    ul {
      margin: 0;
    }

    .muted {
      color: var(--color-muted);
    }
  `,
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class ConsentDialog {
  protected readonly videos = inject(VideosStore);
  private readonly settings = inject(SettingsStore);
  protected readonly t = SETTINGS_TEXTS;
  protected readonly ai = computed(() => this.settings.settings().ai);
}
