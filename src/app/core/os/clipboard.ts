import { Injectable } from '@angular/core';

/**
 * The text of the system clipboard. Read only when the user presses a button – never when
 * something opens. (Taken from Files and Folders, `core/os/clipboard.ts`, reduced to reading.)
 */
export abstract class ClipboardApi {
  /** Rejects when the system refuses. */
  abstract readText(): Promise<string>;
  abstract writeText(text: string): Promise<void>;
}

@Injectable()
export class WebClipboardApi extends ClipboardApi {
  readText(): Promise<string> {
    return navigator.clipboard.readText();
  }

  writeText(text: string): Promise<void> {
    return navigator.clipboard.writeText(text);
  }
}
