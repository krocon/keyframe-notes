import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  DOCUMENT,
  inject,
  signal,
} from '@angular/core';
import { hasFiles, looksLikeLink, readDrop } from './drop-data';
import { VIDEOS_TEXTS } from './videos-texts';
import { VideosStore } from './videos.store';

/**
 * A drag that hovers reports itself several times a second. One that was not heard of for
 * this long is gone, whatever the count of entered elements says.
 */
export const HINT_TIMEOUT_MS = 700;
/** A drag from inside the window that was not heard of for this long has ended. */
export const INNER_TIMEOUT_MS = 1500;

/**
 * The whole window as the target for links dragged from a browser (design 007). It listens
 * at the document, before anything else:
 *
 * - **Every drag from outside is taken away from the page** (`preventDefault` and no further
 *   propagation), also when the window takes nothing right now. So nothing dropped lands in
 *   an input field or the editor, and the web view never follows a dropped link or file.
 *   Rust refuses such a navigation as well (`navigation.rs`).
 * - A drag that began inside the window (text moved in the editor) is left alone.
 * - Nothing is taken while videos are processed or a dialog is open. The hint says so: the
 *   pointer of the system cannot (on macOS the web view shows "copy" whatever the page asks
 *   for – wry, `drag_drop.rs`), and the drop still arrives and is dropped here.
 *
 * What a drop holds is read by `readDrop` and judged in Rust; this component knows no URL.
 */
@Component({
  selector: 'app-link-drop',
  template: `
    @if (state() !== 'off') {
      <div class="hint" [class.locked]="state() === 'locked'" aria-hidden="true">
        <span class="text">
          <i
            class="fa"
            [class.fa-arrow-down]="state() === 'take'"
            [class.fa-ban]="state() === 'locked'"
            aria-hidden="true"
          ></i>
          {{ state() === 'locked' ? t.dropLocked : t.dropHint }}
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
  /**
   * What the hint says while a drag from outside that may hold a link hovers: the window
   * would take it, or it takes nothing right now.
   */
  protected readonly state = signal<'off' | 'take' | 'locked'>('off');
  /** Elements entered and not left yet. */
  private depth = 0;
  /** When the drag that began in this window was last heard of; `null` = there is none. */
  private inner: number | null = null;
  private watchdog: ReturnType<typeof setTimeout> | null = null;

  constructor() {
    const win = this.doc.defaultView;
    const destroyed = inject(DestroyRef);
    // in the capture phase: no element of the page can keep a drag from being seen here
    const listen = (target: EventTarget | null, type: string, fn: (e: Event) => void): void => {
      target?.addEventListener(type, fn, true);
      destroyed.onDestroy(() => target?.removeEventListener(type, fn, true));
    };
    listen(this.doc, 'dragstart', () => (this.inner = performance.now()));
    listen(this.doc, 'dragend', () => {
      this.inner = null;
      this.reset();
    });
    // a new press of the mouse is a fresh start, whatever became of the last drag
    listen(this.doc, 'mousedown', () => (this.inner = null));
    listen(this.doc, 'dragenter', (e) => this.onEnter(e as DragEvent));
    listen(this.doc, 'dragover', (e) => this.onOver(e as DragEvent));
    listen(this.doc, 'dragleave', (e) => this.onLeave(e as DragEvent));
    listen(this.doc, 'drop', (e) => this.onDrop(e as DragEvent));
    // the drag went to another window or was given up there
    listen(win, 'blur', () => this.reset());
    destroyed.onDestroy(() => this.disarm());
  }

  /** Nothing is taken right now. */
  private locked(): boolean {
    return this.store.processing() || this.doc.querySelector('dialog[open]') !== null;
  }

  private disarm(): void {
    if (this.watchdog !== null) {
      clearTimeout(this.watchdog);
      this.watchdog = null;
    }
  }

  private reset(): void {
    this.disarm();
    this.depth = 0;
    this.state.set('off');
  }

  /**
   * The drag is ours to handle: the page and the web view get nothing of it. A drag from
   * inside is not – as long as it is heard of: when its element vanished, no `dragend`
   * ever comes, and what arrives later is a drag from outside.
   */
  private take(e: DragEvent): boolean {
    if (this.inner !== null) {
      const now = performance.now();
      if (now - this.inner <= INNER_TIMEOUT_MS) {
        this.inner = now;
        return false;
      }
      this.inner = null;
    }
    e.preventDefault();
    e.stopPropagation();
    return true;
  }

  /** Shows what a drop would do now, and expects to hear of the drag again soon. */
  private show(e: DragEvent): boolean {
    const locked = this.locked();
    const link = e.dataTransfer !== null && looksLikeLink(e.dataTransfer);
    this.state.set(!link ? 'off' : locked ? 'locked' : 'take');
    // an element that is redrawn under the pointer never says that it was left: the count
    // alone would leave the hint behind
    this.disarm();
    this.watchdog = setTimeout(() => this.reset(), HINT_TIMEOUT_MS);
    return locked;
  }

  private onEnter(e: DragEvent): void {
    if (this.take(e)) {
      this.depth += 1;
      this.show(e);
    }
  }

  private onOver(e: DragEvent): void {
    if (this.take(e)) {
      const locked = this.show(e);
      if (e.dataTransfer) {
        e.dataTransfer.dropEffect = locked ? 'none' : 'copy';
      }
    }
  }

  private onLeave(e: DragEvent): void {
    if (this.take(e)) {
      this.depth = Math.max(0, this.depth - 1);
      if (this.depth === 0) {
        this.reset();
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
