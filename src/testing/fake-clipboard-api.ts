import { ClipboardApi } from '../app/core/os/clipboard';

/** Test double for {@link ClipboardApi} – never import in production code. */
export class FakeClipboardApi extends ClipboardApi {
  text = '';
  refuse = false;
  /** The system refuses to take a text. */
  refuseWrite = false;
  reads = 0;
  written: string[] = [];

  async readText(): Promise<string> {
    this.reads += 1;
    if (this.refuse) {
      throw new Error('denied');
    }
    return this.text;
  }

  async writeText(text: string): Promise<void> {
    if (this.refuseWrite) {
      throw new Error('denied');
    }
    this.written.push(text);
  }
}
