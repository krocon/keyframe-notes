import {
  ChangeDetectionStrategy,
  Component,
  computed,
  DestroyRef,
  effect,
  ElementRef,
  inject,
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
  AreaModelObjectArrayWithColumndefs,
  CellRendererIf,
  ColumnDef,
  ColumnDefIf,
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
import { StatusKind } from './videos-logic';
import { VIDEOS_TEXTS } from './videos-texts';

/** One row as the table shows it – texts only, built by the list. */
export interface VideoTableRow {
  readonly id: string;
  readonly n: number;
  readonly url: string;
  /** The source is a file the user picked: its text is shown, not typed over. */
  readonly file: boolean;
  readonly targetName: string;
  readonly duration: string;
  readonly title: string;
  readonly status: string;
  readonly kind: StatusKind;
  /** 0–100, -1 = busy without a number, `null` = no bar. */
  readonly percent: number | null;
}

export type EditField = 'url' | 'targetName';

const ROW_HEIGHT = 34;
const px = (v: number) => new Size(v, 'px');

function rowAt(areaModel: AreaModelIf, rowIndex: number): VideoTableRow | undefined {
  return areaModel.getRowByIndex(rowIndex) as VideoTableRow | undefined;
}

type Render = (cell: HTMLDivElement, row: VideoTableRow, dom: DomServiceIf) => void;

/** A renderer from a function: text nodes and attributes only – never markup from data. */
class Cell implements CellRendererIf {
  constructor(private readonly draw: Render) {}

  render(
    cellDiv: HTMLDivElement,
    rowIndex: number,
    _c: number,
    _a: AreaIdent,
    areaModel: AreaModelIf,
    _v: unknown,
    dom: DomServiceIf,
  ): RendererCleanupFnType | undefined {
    const row = rowAt(areaModel, rowIndex);
    dom.addClass(cellDiv, 'kn-cell');
    if (row) {
      this.draw(cellDiv, row, dom);
    }
    return undefined;
  }
}

function text(dom: DomServiceIf, parent: HTMLElement, value: string, title = value): void {
  dom.appendChild(parent, dom.createText(value));
  if (title) {
    dom.setAttribute(parent, 'title', title);
  }
}

/** An editable cell: a plain text input that is always there. */
function inputCell(field: EditField, locked: () => boolean): Render {
  return (cell, row, dom) => {
    const el = dom.createElement<HTMLInputElement>('input');
    el.type = 'text';
    el.spellcheck = false;
    el.autocomplete = 'off';
    el.className = 'kn-input';
    el.value = field === 'url' ? row.url : row.targetName;
    el.readOnly = locked() || (field === 'url' && row.file);
    el.dataset['row'] = row.id;
    el.dataset['field'] = field;
    el.setAttribute(
      'aria-label',
      field === 'url' ? VIDEOS_TEXTS.urlOf(row.n) : VIDEOS_TEXTS.nameOf(row.n),
    );
    if (field === 'url' && row.file) {
      // a long path: its end (the file name) is what tells files apart
      el.title = row.url;
      el.classList.add('kn-input-file');
      // once it is laid out: show the end of the path
      requestAnimationFrame(() => (el.scrollLeft = el.scrollWidth));
    } else if (field === 'url' && row.title) {
      el.title = row.title;
    }
    // typing belongs to the input – not to the keys of the table
    el.addEventListener('keydown', (evt) => {
      if (evt.key !== 'Tab' && evt.key !== 'Escape') {
        evt.stopPropagation();
      }
    });
    dom.addClass(cell, 'kn-input-cell');
    dom.appendChild(cell, el);
  };
}

const statusCell: Render = (cell, row, dom) => {
  dom.addClass(cell, `kn-status-${row.kind}`);
  text(dom, cell, row.status);
};

const barCell: Render = (cell, row, dom) => {
  dom.addClass(cell, 'kn-bar-cell');
  if (row.percent === null) {
    return;
  }
  const track = dom.createElement<HTMLDivElement>('div');
  dom.addClass(track, 'kn-track');
  dom.setAttribute(track, 'role', 'progressbar');
  dom.setAttribute(track, 'aria-label', row.status);
  dom.setAttribute(track, 'aria-valuemin', '0');
  dom.setAttribute(track, 'aria-valuemax', '100');
  const fill = dom.createElement<HTMLDivElement>('div');
  dom.addClass(fill, 'kn-fill');
  if (row.percent < 0) {
    dom.addClass(fill, 'kn-indeterminate');
  } else {
    dom.setAttribute(track, 'aria-valuenow', String(row.percent));
    dom.setStyle(fill, 'width', `${row.percent}%`);
  }
  dom.appendChild(track, fill);
  dom.appendChild(cell, track);
  if (row.percent >= 0) {
    const label = dom.createElement<HTMLSpanElement>('span');
    dom.addClass(label, 'kn-percent');
    dom.appendChild(label, dom.createText(`${row.percent} %`));
    dom.appendChild(cell, label);
  }
};

function removeCell(locked: () => boolean): Render {
  return (cell, row, dom) => {
    const button = dom.createElement<HTMLButtonElement>('button');
    button.type = 'button';
    button.className = 'kn-icon-button';
    button.disabled = locked();
    button.dataset['remove'] = row.id;
    button.setAttribute('aria-label', VIDEOS_TEXTS.removeRow(row.n));
    button.title = VIDEOS_TEXTS.removeRow(row.n);
    const icon = dom.createElement<HTMLElement>('i');
    icon.className = 'fa fa-times';
    icon.setAttribute('aria-hidden', 'true');
    dom.appendChild(button, icon);
    dom.appendChild(cell, button);
  };
}

class BodyModel extends AreaModelObjectArrayWithColumndefs<VideoTableRow> {
  constructor(
    columnDefs: ColumnDefIf[],
    private readonly selected: () => string | null,
  ) {
    super('body', [], columnDefs, ROW_HEIGHT);
  }

  override getCustomClassesAt(rowIndex: number, columnIndex: number): string[] {
    const row = this.getRowByIndex(rowIndex) as VideoTableRow | undefined;
    if (row === undefined) {
      return []; // never ask the core for a missing row
    }
    const classes = super.getCustomClassesAt(rowIndex, columnIndex);
    if (row.id === this.selected()) {
      classes.push('kn-row-selected');
    }
    return classes;
  }
}

/**
 * The list of videos as a GuiExpert Table: # | URL | target name | duration | stage |
 * progress | remove. "URL" and "target name" are editable cells – plain inputs the cell
 * renderer puts there, so typing, pasting and Tab work as in any form. Rows are swapped in
 * with `setRows`; a repaint rebuilds the cells, so the input that had the focus gets it back
 * with its caret (and nothing is repainted while a text is being composed).
 */
@Component({
  selector: 'app-video-table',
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
  styleUrl: './video-table.css',
  // the cells are built by the table core: component styles would not reach them
  encapsulation: ViewEncapsulation.None,
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class VideoTable {
  readonly rows = input.required<readonly VideoTableRow[]>();
  readonly selectedId = input<string | null>(null);
  /** A job runs: nothing can be edited or removed. */
  readonly locked = input(false);

  readonly edit = output<{ id: string; field: EditField; value: string }>();
  readonly remove = output<string>();
  readonly selectRow = output<string>();

  protected readonly api = signal<TableApi | undefined>(undefined);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);
  private composing = false;
  private stale = false;

  /** A new language means new header texts – and so a new table. */
  protected readonly model = computed(() => {
    language();
    return untracked(() => this.build());
  });

  constructor() {
    this.listen();
    effect((onCleanup) => {
      const api = this.api();
      if (!api) {
        return;
      }
      const unsubscribe = api.subscribe({
        onMouseClicked: (evt) => {
          if (evt.areaIdent === 'body' && evt.rowIndex >= 0) {
            const row = untracked(this.rows)[evt.rowIndex];
            if (row) {
              this.selectRow.emit(row.id);
            }
          }
        },
      });
      onCleanup(unsubscribe);
    });
    effect(() => {
      const api = this.api();
      const rows = this.rows();
      this.selectedId();
      this.locked();
      if (api) {
        untracked(() => this.swapRows(api, rows));
      }
    });
  }

  private build(): { model: TableModelIf; options: TableOptionsIf } {
    const t = VIDEOS_TEXTS;
    const start = ['ge-table-text-align-start'];
    const end = ['ge-table-text-align-end'];
    const locked = () => this.locked();
    const col = (
      property: string,
      headerLabel: string,
      width: Size,
      draw: Render,
      classes = start,
      minWidth?: Size,
    ) =>
      ColumnDef.create({
        property,
        headerLabel,
        width,
        minWidth,
        bodyRenderer: new Cell(draw),
        headerClasses: classes,
        bodyClasses: classes,
      });
    const columnDefs = [
      col('n', t.colNumber, px(44), (c, r, d) => text(d, c, String(r.n)), end),
      col('url', t.colUrl, new Size(3, 'weight'), inputCell('url', locked), start, px(220)),
      col(
        'targetName',
        t.colName,
        new Size(2, 'weight'),
        inputCell('targetName', locked),
        start,
        px(160),
      ),
      col('duration', t.colDuration, px(80), (c, r, d) => text(d, c, r.duration), end),
      col('status', t.colStage, new Size(2, 'weight'), statusCell, start, px(180)),
      col('percent', t.colProgress, px(150), barCell),
      // no header text: the button of each row says what it does
      col('remove', '', px(44), removeCell(locked), ['ge-table-text-align-center']),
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
      overlayOptions: { noRowsText: t.noRows, loadingText: '…', loadingDelayInMs: 150 },
    };
    const body = new BodyModel(columnDefs, () => this.selectedId());
    const model = TableFactory.createTableModel({
      bodyAreaModel: body,
      columnDefs,
      tableOptions: options,
    });
    return { model, options };
  }

  /** What happens inside the cells arrives here: typing, the remove button, the focus. */
  private listen(): void {
    const el = this.host.nativeElement;
    const field = (target: EventTarget | null): HTMLInputElement | null =>
      target instanceof HTMLInputElement && target.dataset['field'] ? target : null;
    const onInput = (evt: Event): void => {
      const input = field(evt.target);
      const id = input?.dataset['row'];
      if (input && id) {
        this.edit.emit({ id, field: input.dataset['field'] as EditField, value: input.value });
      }
    };
    const onClick = (evt: Event): void => {
      const button =
        evt.target instanceof Element
          ? evt.target.closest<HTMLElement>('button[data-remove]')
          : null;
      const id = button?.dataset['remove'];
      if (id) {
        this.remove.emit(id);
      }
    };
    const onFocus = (evt: Event): void => {
      const id = field(evt.target)?.dataset['row'];
      if (id) {
        this.selectRow.emit(id);
      }
    };
    const onCompose = (evt: Event): void => {
      this.composing = evt.type === 'compositionstart';
      const api = this.api();
      if (!this.composing && this.stale && api) {
        this.stale = false;
        this.swapRows(api, this.rows());
      }
    };
    const events: [string, (evt: Event) => void][] = [
      ['input', onInput],
      ['click', onClick],
      ['focusin', onFocus],
      ['compositionstart', onCompose],
      ['compositionend', onCompose],
    ];
    events.forEach(([name, fn]) => el.addEventListener(name, fn));
    inject(DestroyRef).onDestroy(() =>
      events.forEach(([name, fn]) => el.removeEventListener(name, fn)),
    );
  }

  /** New rows; the input (or button) that had the focus gets it back, with its caret. */
  private swapRows(api: TableApi, rows: readonly VideoTableRow[]): void {
    if (this.composing) {
      this.stale = true;
      return;
    }
    const el = this.host.nativeElement;
    const active = document.activeElement;
    const focused = active instanceof HTMLElement && el.contains(active) ? active : null;
    const keep = focused
      ? {
          row: focused.dataset['row'] ?? focused.dataset['remove'],
          field: focused.dataset['field'],
          caret:
            focused instanceof HTMLInputElement
              ? [focused.selectionStart, focused.selectionEnd]
              : null,
        }
      : null;
    api.setRows([...rows]);
    api.repaintHard();
    if (!keep?.row) {
      return;
    }
    const again = keep.field
      ? [...el.querySelectorAll<HTMLInputElement>('input[data-field]')].find(
          (i) => i.dataset['row'] === keep.row && i.dataset['field'] === keep.field,
        )
      : [...el.querySelectorAll<HTMLButtonElement>('button[data-remove]')].find(
          (b) => b.dataset['remove'] === keep.row,
        );
    if (again) {
      again.focus();
      if (again instanceof HTMLInputElement && keep.caret) {
        again.setSelectionRange(keep.caret[0], keep.caret[1]);
      }
    }
  }
}
