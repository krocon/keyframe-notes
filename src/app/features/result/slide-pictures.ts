/** Pictures kept by default: a few screens of rows (a 1080p picture is about 8 MB once decoded). */
const DEFAULT_LIMIT = 32;
/** How often a picture that failed is asked for again while it is shown. */
const MAX_RETRIES = 3;
const RETRY_MS = 400;

/**
 * The `<img>` elements of the slides drawn last, by address.
 *
 * A repaint builds every visible cell again – and the slides are repainted whenever one of
 * them is sorted out or taken back in. A new `<img>` each time would ask Rust for the picture
 * again (the answer is `no-store`) and decode it again – every picture in view would be blank
 * in between. So the cell gets the element it had before: loaded, decoded, nothing to wait
 * for. (Scrolling needs none of this since GuiExpert Table 1.1.120: rows that stay in view
 * keep their cells. Measured with 1.1.121: a scroll step and a click keep every tile, sorting
 * one slide out builds all of them again.)
 */
export class SlidePictures {
  /** Insertion order = age: the first entry is the one drawn longest ago. */
  private readonly byUrl = new Map<string, HTMLImageElement>();

  constructor(private readonly limit = DEFAULT_LIMIT) {}

  get size(): number {
    return this.byUrl.size;
  }

  /** The element for `url`: the one from the last draw, else a new one from `create`. */
  get(url: string, create: () => HTMLImageElement): HTMLImageElement {
    let img = this.byUrl.get(url);
    if (img) {
      this.byUrl.delete(url);
    } else {
      img = this.load(url, create());
    }
    this.byUrl.set(url, img);
    if (this.byUrl.size > this.limit) {
      const oldest = this.byUrl.keys().next();
      if (!oldest.done) {
        this.byUrl.delete(oldest.value);
      }
    }
    return img;
  }

  clear(): void {
    this.byUrl.clear();
  }

  private load(url: string, img: HTMLImageElement): HTMLImageElement {
    let retries = 0;
    img.decoding = 'sync';
    img.addEventListener('error', () => {
      // "too many at once" (503) is over a moment later
      const shown = img.isConnected && this.byUrl.get(url) === img;
      if (!shown) {
        if (this.byUrl.get(url) === img) {
          this.byUrl.delete(url);
        }
        return;
      }
      if (retries < MAX_RETRIES) {
        retries++;
        setTimeout(() => (img.src = url), RETRY_MS * retries);
      } else if (this.byUrl.get(url) === img) {
        // it will not come: the next draw starts with a fresh element
        this.byUrl.delete(url);
      }
    });
    img.src = url;
    return img;
  }
}
