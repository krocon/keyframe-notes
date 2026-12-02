import { DiskAccessApi } from '../app/core/diskaccess/disk-access-api';
import { DiskAccess } from '../app/core/diskaccess/disk-access.models';

/**
 * Test double for {@link DiskAccessApi} – never import in production code. Each call to
 * `status()` waits until the test answers it (by call index), so tests decide the order in
 * which answers arrive.
 */
export class FakeDiskAccessApi extends DiskAccessApi {
  readonly calls: { resolve: (s: DiskAccess) => void; reject: (e: unknown) => void }[] = [];
  opened = 0;
  /** What `openSettings()` rejects with, if anything. */
  openError: unknown = null;

  status(): Promise<DiskAccess> {
    return new Promise((resolve, reject) => this.calls.push({ resolve, reject }));
  }

  async openSettings(): Promise<void> {
    this.opened++;
    if (this.openError) {
      throw this.openError;
    }
  }
}
