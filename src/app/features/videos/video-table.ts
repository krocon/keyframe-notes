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
import {
  changedCells,
  COLUMNS,
  EditField,
  isEditField,
  TableView,
  VideoTableRow,
} from './video-table-model';
import { STATUS_KINDS } from './videos-logic';
import { VIDEOS_TEXTS } from './videos-texts';

export type { EditField, VideoTableRow } from './video-table-model';

const ROW_HEIGHT = 34;
const px = (v: number) => new Size(v, 'px');

function rowAt(areaModel: AreaModelIf, rowIndex: number): VideoTableRow | undefined {
  return areaModel.getRowByIndex(rowIndex) as VideoTableRow | undefined;
}

type Render = (cell: HTMLDivElement, row: VideoTableRow, dom: DomServiceIf) => void;

const SELECTED = 'kn-row-selected';

/**
 * A renderer from a function: text nodes and attributes only – never markup from data.
 *
 * The table hands a cell that is drawn again (`updateCells`) the same `<div>`, emptied but
 * with its classes and attributes. So whatever a renderer puts on the cell itself, it sets
 * **or takes away** – never only adds.
 */
class Cell implements CellRendererIf {
  constructor(
    private readonly draw: Render,
    private readonly selected: () => string | null,
  ) {}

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
    cellDiv.classList.toggle(SELECTED, !!row && row.id === this.selected());
    if (row) {
      this.draw(cellDiv, row, dom);
    }
    return undefined;
  }
}

function text(dom: DomServiceIf, parent: HTMLElement, value: string): void {
  dom.appendChild(parent, dom.createText(value));
  if (value) {
    dom.setAttribute(parent, 'title', value);
  } else {
    parent.removeAttribute('title');
  }
}

/**
 * What an input shows of its row – for a new input and for one that is on the screen already.
 * The text is only written when the input shows another one (a suggested name, a pasted
 * list): the input that is typed in says what the row says, so its caret is never touched –
 * and where the text does change under the caret, the caret stays where it was.
 */
export function fillInput(
  el: HTMLInputElement,
  row: VideoTableRow,
  field: EditField,
  locked: boolean,
): void {
  const value = field === 'url' ? row.url : row.targetName;
  if (el.value !== value) {
    const caret = document.activeElement === el ? [el.selectionStart, el.selectionEnd] : null;
    el.value = value;
    if (caret) {
      el.setSelectionRange(caret[0], caret[1]);
    }
  }
  const file = field === 'url' && row.file;
  el.readOnly = locked || file;
  el.dataset['row'] = row.id;
  el.dataset['field'] = field;
  el.setAttribute(
    'aria-label',
    field === 'url' ? VIDEOS_TEXTS.urlOf(row.n) : VIDEOS_TEXTS.nameOf(row.n),
  );
  // a file the user picked: a long path – its end (the file name) tells files apart
  el.classList.toggle('kn-input-file', file);
  const title = file ? row.url : field === 'url' ? row.title : '';
  if (title) {
    el.title = title;
  } else {
    el.removeAttribute('title');
  }
}

/** An editable cell: a plain text input that is there as long as its row is in view. */
function inputCell(field: EditField, locked: () => boolean): Render {
  return (cell, row, dom) => {
    const el = dom.createElement<HTMLInputElement>('input');
    el.type = 'text';
    el.spellcheck = false;
    el.autocomplete = 'off';
    el.className = 'kn-input';
    fillInput(el, row, field, locked());
    if (field === 'url' && row.file) {
      // once it is laid out: show the end of the path
      requestAnimationFrame(() => (el.scrollLeft = el.scrollWidth));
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

/**
 * What the status hangs on its cell: the colour of its kind and, behind a failure, what the
 * program said as a tooltip. The same cell comes back for the next state of the row, so
 * whatever is not set again is taken away.
 */
export function markStatus(cell: HTMLElement, row: VideoTableRow): void {
  for (const kind of STATUS_KINDS) {
    cell.classList.toggle(`kn-status-${kind}`, kind === row.kind);
  }
  if (row.detail) {
    cell.title = row.detail;
  } else {
    cell.removeAttribute('title');
  }
}

const statusCell: Render = (cell, row, dom) => {
  markStatus(cell, row);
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

/**
 * The rows of the list. They are replaced as a whole, never written into: `updateCells` asks
 * the table to draw a cell again, the value it carries is not used.
 */
class BodyModel extends AreaModelObjectArrayWithColumndefs<VideoTableRow> {
  constructor(columnDefs: ColumnDefIf[]) {
    super('body', [], columnDefs, ROW_HEIGHT);
  }

  /**
   * Other row objects for the same rows (same ids, same order) – without telling the table,
   * which would build every cell again. The caller draws the cells that changed.
   */
  swap(rows: readonly VideoTableRow[]): void {
    this.setRows([...rows]);
  }

  override setValue(): boolean {
    return true;
  }
}

/**
 * The list of videos as a GuiExpert Table: # | URL | target name | duration | stage |
 * progress | remove. "URL" and "target name" are editable cells – plain inputs the cell
 * renderer puts there, so typing, pasting and Tab work as in any form.
 *
 * Only what changed is drawn again (`video-table-model.ts` says which cells): an input is
 * adjusted where it stands, the other cells go through `updateCells`. So typing, a step of
 * the progress or another selected row build no input again – focus and caret simply stay.
 * Rows that come, go or change places draw the table as a whole; then the input (or button)
 * that had the focus gets it back. Nothing is drawn while a text is being composed.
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
  /** What the table shows now, and which table that is (a new language builds a new one). */
  private shown: { readonly api: TableApi; readonly view: TableView } | null = null;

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
      const view = this.view();
      if (api) {
        untracked(() => this.show(api, view));
      }
    });
  }

  private view(): TableView {
    return { rows: this.rows(), selectedId: this.selectedId(), locked: this.locked() };
  }

  private build(): { model: TableModelIf; options: TableOptionsIf; body: BodyModel } {
    const t = VIDEOS_TEXTS;
    const start = ['ge-table-text-align-start'];
    const end = ['ge-table-text-align-end'];
    const locked = () => this.locked();
    const selected = () => this.selectedId();
    const col = (
      property: (typeof COLUMNS)[number],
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
        bodyRenderer: new Cell(draw, selected),
        headerClasses: classes,
        bodyClasses: classes,
      });
    // the order of `COLUMNS`: a cell is named by its index there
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
    const body = new BodyModel(columnDefs);
    const model = TableFactory.createTableModel({
      bodyAreaModel: body,
      columnDefs,
      tableOptions: options,
    });
    return { model, options, body };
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
        this.show(api, this.view());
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

  /** Brings the table to `view`: the cells that changed, or – if rows came or went – all. */
  private show(api: TableApi, view: TableView): void {
    if (this.composing) {
      this.stale = true;
      return;
    }
    const changes = changedCells(this.shown?.api === api ? this.shown.view : null, view);
    this.shown = { api, view };
    if (changes === 'all') {
      this.swapRows(api, view.rows);
      return;
    }
    if (!changes.length) {
      return;
    }
    // the renderers read the row from the model: a row that scrolls into view is drawn right
    this.model().body.swap(view.rows);
    const el = this.host.nativeElement;
    const inputs = [...el.querySelectorAll<HTMLInputElement>('input[data-field]')];
    const drawn = changes.filter((change) => {
      if (!isEditField(change.column)) {
        return true;
      }
      const row = view.rows[change.rowIndex];
      const field = change.column;
      // not in view: nothing to adjust, the renderer builds it from the model
      const input = inputs.find((i) => i.dataset['row'] === row.id && i.dataset['field'] === field);
      if (input) {
        fillInput(input, row, field, view.locked);
        input.parentElement?.classList.toggle(SELECTED, row.id === view.selectedId);
      }
      return false;
    });
    if (drawn.length) {
      api.updateCells(
        drawn.map((change) => ({
          area: 'body' as const,
          rowIndex: change.rowIndex,
          columnIndex: COLUMNS.indexOf(change.column),
          value: null,
          cssClasses: {},
        })),
      );
    }
  }

  /**
   * Rows came, went or changed places (or the table is new): every cell is built again. The
   * input (or button) that had the focus gets it back, with its caret – a click on "Add row"
   * leaves the focus where it was.
   */
  private swapRows(api: TableApi, rows: readonly VideoTableRow[]): void {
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
