import { SettingsApi } from '../app/core/settings/settings-api';
import { DEFAULT_SETTINGS, Settings, SettingsFile } from '../app/core/settings/settings.models';

/** Test double for {@link SettingsApi} – never import in production code. */
export class FakeSettingsApi extends SettingsApi {
  file: SettingsFile = { settings: DEFAULT_SETTINGS, problems: [] };
  rules = '';
  key: string | null = null;
  picked: string | null = '/chosen';
  pickedModel: string | null = '/models/ggml-base.bin';
  readonly saved: Settings[] = [];
  error: unknown = null;

  async load(): Promise<SettingsFile> {
    if (this.error) {
      throw this.error;
    }
    return this.file;
  }

  async save(settings: Settings): Promise<Settings> {
    if (this.error) {
      throw this.error;
    }
    this.saved.push(settings);
    // like Rust: the model path of the file stays, whatever the window sent
    const kept = { ...settings, whisper: this.file.settings.whisper };
    this.file = { settings: kept, problems: [] };
    return kept;
  }

  async loadRules(): Promise<string> {
    return this.rules;
  }

  async saveRules(text: string): Promise<void> {
    if (this.error) {
      throw this.error;
    }
    this.rules = text;
  }

  async pickTargetDir(): Promise<string | null> {
    return this.picked;
  }

  async pickWhisperModel(): Promise<string | null> {
    if (this.error) {
      throw this.error;
    }
    if (this.pickedModel !== null) {
      this.setModel(this.pickedModel);
    }
    return this.pickedModel;
  }

  async clearWhisperModel(): Promise<void> {
    this.setModel('');
  }

  private setModel(modelPath: string): void {
    this.file = { ...this.file, settings: { ...this.file.settings, whisper: { modelPath } } };
  }

  async hasKey(): Promise<boolean> {
    return this.key !== null;
  }

  async setKey(key: string): Promise<void> {
    if (this.error) {
      throw this.error;
    }
    this.key = key;
  }

  async deleteKey(): Promise<void> {
    this.key = null;
  }
}
