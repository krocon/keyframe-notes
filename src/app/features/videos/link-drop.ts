import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  DOCUMENT,
  inject,
  signal,
} from '@angular/core';
import { hasFiles, readDrop } from './drop-data';
import { VIDEOS_TEXTS } from './videos-texts';
import { VideosStore } from './videos.store';

/**
 * The whole window as the target for links dragged from a browser (design 007). It listens
 * at the document, before anything else:
 *
 * - **Every drag from outside is taken away from the page** (`preventDefault` and no further
 *   propagation), also when the window takes nothing right now. So nothing dropped lands in
 *   an input field or the editor, and the web view never follows a dropped link or file.
 *   Rust refuses such a navigation as well (`navigation.rs`).
 * - A drag that began inside the window (text moved in the editor) is left alone.
 * - Nothing is taken while videos are processed or a dialog is open: the pointer says so.
 *
 * What a drop holds is read by `readDrop` and judged in Rust; this component knows no URL.
 */
@Component({
  selector: 'app-link-drop',
  template: `
    @if (over()) {
      <div class="hint" aria-hidden="true">
        <span class="text">
          <i class="fa fa-arrow-down" aria-hidden="true"></i> {{ t.dropHint }}
        </span>
      </div>
    }
  `,
  styleUrl: './link-drop.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class LinkDrop {
  private readonly store = inject(VideosStore);
  private readonly doc = inject(DOCUMENT);
  protected readonly t = VIDEOS_TEXTS;
  /** A drag from outside hovers over the window, and the window would take it. */
  protected readonly over = signal(false);
  /** Elements entered and not left yet. */
  private depth = 0;
  /** The drag under way began in this window. */
  private inner = false;

  constructor() {
    const win = this.doc.defaultView;
    const destroyed = inject(DestroyRef);
    // in the capture phase: no element of the page can keep a drag from being seen here
    const listen = (target: EventTarget | null, type: string, fn: (e: Event) => void): void => {
      target?.addEventListener(type, fn, true);
      destroyed.onDestroy(() => target?.removeEventListener(type, fn, true));
    };
    listen(this.doc, 'dragstart', () => (this.inner = true));
    listen(this.doc, 'dragend', () => {
      this.inner = false;
      this.reset();
    });
    // a drag whose element vanished never ends: the next press of the mouse is a fresh start
    listen(this.doc, 'mousedown', () => (this.inner = false));
    listen(this.doc, 'dragenter', (e) => this.onEnter(e as DragEvent));
    listen(this.doc, 'dragover', (e) => this.onOver(e as DragEvent));
    listen(this.doc, 'dragleave', (e) => this.onLeave(e as DragEvent));
    listen(this.doc, 'drop', (e) => this.onDrop(e as DragEvent));
    // the drag went to another window or was given up there
    listen(win, 'blur', () => this.reset());
  }

  /** Nothing is taken right now. */
  private locked(): boolean {
    return this.store.processing() || this.doc.querySelector('dialog[open]') !== null;
  }

  private reset(): void {
    this.depth = 0;
    this.over.set(false);
  }

  /** The drag is ours to handle: the page and the web view get nothing of it. */
  private take(e: DragEvent): boolean {
    if (this.inner) {
      return false;
    }
    e.preventDefault();
    e.stopPropagation();
    return true;
  }

  private onEnter(e: DragEvent): void {
    if (this.take(e)) {
      this.depth += 1;
      this.over.set(!this.locked());
    }
  }

  private onOver(e: DragEvent): void {
    if (!this.take(e)) {
      return;
    }
    const locked = this.locked();
    if (e.dataTransfer) {
      e.dataTransfer.dropEffect = locked ? 'none' : 'copy';
    }
    this.over.set(!locked);
  }

  private onLeave(e: DragEvent): void {
    if (this.take(e)) {
      this.depth = Math.max(0, this.depth - 1);
      if (this.depth === 0) {
        this.over.set(false);
      }
    }
  }

  private onDrop(e: DragEvent): void {
    if (!this.take(e)) {
      return;
    }
    this.reset();
    const data = e.dataTransfer;
    if (this.locked() || !data) {
      return;
    }
    // a drag hands out its data only now, inside the event
    void this.store.dropLinks(readDrop(data), hasFiles(data));
  }
}
