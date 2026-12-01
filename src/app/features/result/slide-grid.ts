import {
  ChangeDetectionStrategy,
  Component,
  effect,
  input,
  output,
  signal,
  untracked,
  ViewEncapsulation,
} from '@angular/core';
import { TableSignalComponent } from '@guiexpert/angular-table';
import {
  AreaIdent,
  AreaModelIf,
  CellRendererIf,
  CoverGridFactory,
  CoverGridTableModel,
  DomServiceIf,
  FocusModelIf,
  GeCellActivateEvent,
  RendererCleanupFnType,
  TableApi,
  TableOptionsIf,
} from '@guiexpert/table';
import { SlideView } from '../../core/results/results.models';
import { clock } from '../videos/videos-logic';
import { RESULT_TEXTS } from './result-texts';
import { SlidePictures } from './slide-pictures';

/** The wanted width of a tile; the grid stretches the tiles until a row is full. */
const TILE_WIDTH = 208;
/** The line below the picture: number and time. */
const CAPTION_HEIGHT = 26;
const ASPECT = 9 / 16;
/** Small pictures (480 px): a few screens of tiles stay decoded. */
const PICTURES = 120;

/**
 * The slides of a video as a grid of small pictures (the cover grid of the GuiExpert Table) –
 * to look through many at once and sort out what is no slide. The grid has no selection of its
 * own: the tile with the focus is the one the buttons and keys act on. `Enter`, a double click,
 * `Delete` and `Backspace` ask to sort the tile out (or to take it back in).
 * A picture's address is an opaque string from Rust; the caption is a text node.
 */
@Component({
  selector: 'app-slide-grid',
  imports: [TableSignalComponent],
  template: `
    <guiexpert-table-signal
      class="table"
      [tableModel]="model"
      [tableOptions]="options"
      [(tableApi)]="api"
      (focusChanged)="onFocus($event)"
      (cellActivated)="onActivated($event)"
    />
  `,
  styleUrl: './slide-grid.css',
  // the tiles are built by the table core: component styles would not reach them
  encapsulation: ViewEncapsulation.None,
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '(keydown)': 'onKey($event)' },
})
export class SlideGrid {
  readonly slides = input.required<readonly SlideView[]>();

  /** The slide whose tile has the focus (`null`: none). */
  readonly currentSlide = output<SlideView | null>();
  /** Sort this slide out, or take it back in. */
  readonly toggleSlide = output<SlideView>();

  protected readonly api = signal<TableApi | undefined>(undefined);
  /**
   * The pictures drawn last – see {@link SlidePictures}. A picture that is the same keeps its
   * address (Rust), so the cache needs no clearing: another address is another element.
   */
  private readonly pictures = new SlidePictures(PICTURES);
  private focused: number | null = null;

  protected readonly model: CoverGridTableModel<SlideView> = CoverGridFactory.createCoverGridModel(
    [] as SlideView[],
    this.renderer(),
    TILE_WIDTH,
    Math.round(TILE_WIDTH * ASPECT) + CAPTION_HEIGHT,
  );

  protected readonly options: TableOptionsIf = {
    ...CoverGridFactory.createCoverGridDefaultOptions(
      Math.round(TILE_WIDTH * ASPECT) + CAPTION_HEIGHT,
    ),
    coverGridFill: { tileWidth: TILE_WIDTH, aspectRatio: ASPECT, extraHeight: CAPTION_HEIGHT },
    // the tile with the focus is the one that is acted on: show it after a click too
    focusFrame: 'always',
    // every video has other slides: no scroll position is carried over
    autoRestoreOptions: undefined,
    overlayOptions: {
      noRowsText: RESULT_TEXTS.noSlides,
      loadingText: '…',
      loadingDelayInMs: 150,
    },
  };

  constructor() {
    effect(() => {
      const api = this.api();
      const slides = this.slides();
      if (api) {
        untracked(() => this.show(api, slides));
      }
    });
  }

  /** New slides (or the same ones with other marks): the tiles are drawn again. */
  private show(api: TableApi, slides: readonly SlideView[]): void {
    const body = this.model.bodyModel;
    const list = [...slides];
    const sameSet =
      body.items.length === list.length && body.items.every((s, i) => s.n === list[i].n);
    if (!sameSet) {
      // another folder: its tile with the focus is none of ours
      this.focused = null;
      this.currentSlide.emit(null);
    }
    body.items = list;
    body.filteredItems = list;
    api.repaintHard();
    if (sameSet && this.focused !== null) {
      // the marks changed: the buttons follow the slide as it is now
      this.currentSlide.emit(list.find((s) => s.n === this.focused) ?? null);
    }
  }

  private renderer(): CellRendererIf {
    return {
      render: (
        cell: HTMLDivElement,
        _r: number,
        _c: number,
        _a: AreaIdent,
        _m: AreaModelIf,
        value: unknown,
        dom: DomServiceIf,
      ): RendererCleanupFnType | undefined => {
        const slide = value as SlideView | undefined;
        if (!slide) {
          return undefined; // the tiles after the last slide are empty
        }
        dom.addClass(cell, 'kn-tile');
        if (slide.excluded) {
          dom.addClass(cell, 'kn-tile-excluded');
        }
        // TODO(guiexpert): until 1.1.120 the table builds every visible tile again on each
        // scroll step; the cache of elements keeps the pictures from flickering.
        const img = this.pictures.get(slide.thumbUrl, () =>
          dom.createElement<HTMLImageElement>('img'),
        );
        img.alt = slide.excluded
          ? RESULT_TEXTS.slideExcludedAlt(slide.n)
          : RESULT_TEXTS.slideAlt(slide.n);
        dom.appendChild(cell, img);
        const caption = dom.createElement<HTMLSpanElement>('span');
        dom.addClass(caption, 'kn-tile-caption');
        // what an AI said about the picture – texts of ours, never text of the answer
        if (slide.key) {
          dom.addClass(cell, 'kn-tile-key');
          const star = dom.createElement<HTMLElement>('i');
          star.className = 'fa fa-star';
          dom.setAttribute(star, 'title', RESULT_TEXTS.keySlide);
          dom.setAttribute(star, 'aria-label', RESULT_TEXTS.keySlide);
          dom.appendChild(caption, star);
        }
        const speaker = slide.kind === 'speaker' ? ` · ${RESULT_TEXTS.speaker}` : '';
        if (speaker) {
          dom.addClass(cell, 'kn-tile-speaker');
        }
        dom.appendChild(
          caption,
          dom.createText(`${slide.key ? ' ' : ''}${slide.n} · ${clock(slide.time)}${speaker}`),
        );
        dom.appendChild(cell, caption);
        return undefined;
      },
    };
  }

  private slideAt(cell: readonly [number, number] | undefined): SlideView | null {
    if (!cell) {
      return null;
    }
    const value = this.model.bodyModel.getValueAt(cell[0], cell[1]) as SlideView | undefined;
    return value ?? null;
  }

  protected onFocus(focus: FocusModelIf): void {
    const slide = this.slideAt(focus.getFocus());
    this.focused = slide?.n ?? null;
    this.currentSlide.emit(slide);
  }

  /** `Enter` and a double click. */
  protected onActivated(evt: GeCellActivateEvent): void {
    const slide = evt.value as SlideView | undefined;
    if (evt.areaIdent === 'body' && slide) {
      this.toggleSlide.emit(slide);
    }
  }

  /** `Delete` and `Backspace` on the tile with the focus. */
  protected onKey(evt: KeyboardEvent): void {
    // one press, one change: a key that is held down (or part of a shortcut) does nothing
    if (
      (evt.key !== 'Delete' && evt.key !== 'Backspace') ||
      evt.repeat ||
      evt.metaKey ||
      evt.ctrlKey ||
      evt.altKey
    ) {
      return;
    }
    const slide = this.slideAt(this.api()?.getActiveCell());
    if (slide) {
      evt.preventDefault();
      this.toggleSlide.emit(slide);
    }
  }
}
