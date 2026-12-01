import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  input,
  signal,
  untracked,
  ViewEncapsulation,
} from '@angular/core';
import { TableSignalComponent } from '@guiexpert/angular-table';
import {
  AreaIdent,
  AreaModelIf,
  AreaModelObjectArrayWithColumndefs,
  CellRendererIf,
  ColumnDef,
  DomServiceIf,
  RendererCleanupFnType,
  SelectionModel,
  Size,
  TableApi,
  TableFactory,
  TableModelIf,
  TableOptions,
  TableOptionsIf,
} from '@guiexpert/table';
import { language } from '../../core/i18n/i18n';
import { SlideView } from '../../core/results/results.models';
import { clock } from '../videos/videos-logic';
import { RESULT_TEXTS } from './result-texts';
import { SlidePictures } from './slide-pictures';

const ROW_HEIGHT = 96;
const px = (v: number) => new Size(v, 'px');

type Draw = (cell: HTMLDivElement, slide: SlideView, dom: DomServiceIf) => void;

class Cell implements CellRendererIf {
  constructor(private readonly draw: Draw) {}

  render(
    cellDiv: HTMLDivElement,
    rowIndex: number,
    _c: number,
    _a: AreaIdent,
    areaModel: AreaModelIf,
    _v: unknown,
    dom: DomServiceIf,
  ): RendererCleanupFnType | undefined {
    const slide = areaModel.getRowByIndex(rowIndex) as SlideView | undefined;
    dom.addClass(cellDiv, 'kn-slide-cell');
    if (slide) {
      this.draw(cellDiv, slide, dom);
    }
    return undefined;
  }
}

/**
 * The slides of a video as a GuiExpert Table: time | picture | the text spoken until the
 * next slide. The picture's address is an opaque string from Rust and only ever becomes the
 * source of an image; the text is a text node.
 */
@Component({
  selector: 'app-slide-table',
  imports: [TableSignalComponent],
  template: `
    @if (model(); as m) {
      <guiexpert-table-signal
        class="table"
        [tableModel]="m.model"
        [tableOptions]="m.options"
        [(tableApi)]="api"
      />
    }
  `,
  styleUrl: './slide-table.css',
  // the cells are built by the table core: component styles would not reach them
  encapsulation: ViewEncapsulation.None,
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class SlideTable {
  readonly slides = input.required<readonly SlideView[]>();

  protected readonly api = signal<TableApi | undefined>(undefined);

  /** The pictures drawn last – see {@link SlidePictures}. */
  private readonly pictures = new SlidePictures();

  /** A new language means new header texts – and so a new table. */
  protected readonly model = computed(() => {
    language();
    return untracked(() => this.build());
  });

  constructor() {
    effect(() => {
      const api = this.api();
      const slides = this.slides();
      if (api) {
        untracked(() => {
          // a picture that is the same keeps its address: the cache needs no clearing
          api.setRows([...slides]);
          api.repaintHard();
        });
      }
    });
  }

  private build(): { model: TableModelIf; options: TableOptionsIf } {
    const t = RESULT_TEXTS;
    const start = ['ge-table-text-align-start'];
    const col = (property: string, headerLabel: string, width: Size, draw: Draw, minWidth?: Size) =>
      ColumnDef.create({
        property,
        headerLabel,
        width,
        minWidth,
        bodyRenderer: new Cell(draw),
        headerClasses: start,
        bodyClasses: start,
      });
    const columnDefs = [
      col('time', t.colTime, px(76), (cell, s, dom) => {
        dom.addClass(cell, 'kn-slide-time');
        dom.appendChild(cell, dom.createText(clock(s.time)));
      }),
      col('imageUrl', t.colPicture, px(170), (cell, s, dom) => {
        // TODO(guiexpert): the table builds every visible cell again on each scroll step; once it
        // keeps the cells of rows that stay in view, this cache of elements can go.
        const img = this.pictures.get(s.thumbUrl, () => dom.createElement<HTMLImageElement>('img'));
        img.alt = RESULT_TEXTS.slideAlt(s.n);
        dom.addClass(cell, 'kn-slide-picture');
        dom.appendChild(cell, img);
      }),
      col(
        'text',
        t.colText,
        new Size(1, 'weight'),
        (cell, s, dom) => {
          const p = dom.createElement<HTMLParagraphElement>('p');
          dom.appendChild(p, dom.createText(s.text));
          dom.setAttribute(p, 'title', s.text);
          dom.addClass(cell, 'kn-slide-text');
          dom.appendChild(cell, p);
        },
        px(240),
      ),
    ];
    const options: TableOptionsIf = {
      ...new TableOptions(),
      defaultRowHeights: { header: 30, body: ROW_HEIGHT, footer: 0 },
      hoverColumnVisible: false,
      hoverRowVisible: true,
      verticalBorderVisible: false,
      horizontalBorderVisible: true,
      headerSeparatorBorderVisible: true,
      getSelectionModel: () => new SelectionModel('none', 'single'),
      overlayOptions: { noRowsText: t.noSlides, loadingText: '…', loadingDelayInMs: 150 },
    };
    const body = new AreaModelObjectArrayWithColumndefs<SlideView>(
      'body',
      [],
      columnDefs,
      ROW_HEIGHT,
    );
    const model = TableFactory.createTableModel({
      bodyAreaModel: body,
      columnDefs,
      tableOptions: options,
    });
    return { model, options };
  }
}
