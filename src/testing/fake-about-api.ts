import { AboutApi } from '../app/core/about/about-api';
import { AppInfo } from '../app/core/about/about.models';

export const APP_INFO: AppInfo = {
  name: 'Keyframe Notes',
  version: '0.1.0',
  crateVersion: '0.1.0',
  tauriVersion: '2.0.0',
  os: 'macos',
  arch: 'aarch64',
  debug: true,
};

/** Test double for {@link AboutApi} – never import in production code. */
export class FakeAboutApi extends AboutApi {
  info: AppInfo = APP_INFO;
  error: unknown = null;

  async getAppInfo(): Promise<AppInfo> {
    if (this.error) {
      throw this.error;
    }
    return this.info;
  }
}
