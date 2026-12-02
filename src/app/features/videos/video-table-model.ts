import { StatusKind } from './videos-logic';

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
  /** The technical line behind a failure (foreign text) – the tooltip of the status. */
  readonly detail: string;
  readonly kind: StatusKind;
  /** 0–100, -1 = busy without a number, `null` = no bar. */
  readonly percent: number | null;
}

/** The columns of the list in the order they are drawn – a cell is named by row and column. */
export const COLUMNS = [
  'n',
  'url',
  'targetName',
  'duration',
  'status',
  'percent',
  'remove',
] as const;
export type Column = (typeof COLUMNS)[number];

export type EditField = 'url' | 'targetName';

/** The cells with an `<input>` that lives as long as its row is in view. */
export function isEditField(column: Column): column is EditField {
  return column === 'url' || column === 'targetName';
}

/** Everything the table draws from. */
export interface TableView {
  readonly rows: readonly VideoTableRow[];
  readonly selectedId: string | null;
  /** A job runs: nothing can be edited or removed. */
  readonly locked: boolean;
}

export interface CellChange {
  readonly rowIndex: number;
  readonly column: Column;
}

/**
 * What a cell is drawn from. Keep in step with the renderers in `video-table.ts`: a value a
 * renderer reads and this list does not name would stay on the screen as it was.
 */
function drawnFrom(column: Column, row: VideoTableRow, view: TableView): readonly unknown[] {
  const selected = row.id === view.selectedId;
  switch (column) {
    case 'n':
      return [selected, row.n];
    case 'url':
      return [selected, row.url, row.file, row.title, row.n, view.locked];
    case 'targetName':
      return [selected, row.targetName, row.n, view.locked];
    case 'duration':
      return [selected, row.duration];
    case 'status':
      return [selected, row.status, row.kind, row.detail];
    case 'percent':
      // the status is the label of the bar – where there is no bar, it is not drawn
      return [selected, row.percent, row.percent === null ? '' : row.status];
    case 'remove':
      return [selected, row.n, view.locked];
  }
}

function same(a: readonly unknown[], b: readonly unknown[]): boolean {
  return a.length === b.length && a.every((v, i) => v === b[i]);
}

/**
 * The cells that show something else in `after` than in `before` – `'all'` when the table has
 * to be drawn as a whole: the first time, or when rows came, went or changed places.
 *
 * A key typed into a cell, a step of the progress, another selected row: each changes a few
 * cells. Only those are drawn again, so an input keeps its focus and its caret, and a bar
 * that moves goes on moving.
 */
export function changedCells(
  before: TableView | null,
  after: TableView,
): readonly CellChange[] | 'all' {
  if (
    !before ||
    before.rows.length !== after.rows.length ||
    before.rows.some((row, i) => row.id !== after.rows[i].id)
  ) {
    return 'all';
  }
  const changes: CellChange[] = [];
  after.rows.forEach((row, rowIndex) => {
    const old = before.rows[rowIndex];
    for (const column of COLUMNS) {
      if (!same(drawnFrom(column, old, before), drawnFrom(column, row, after))) {
        changes.push({ rowIndex, column });
      }
    }
  });
  return changes;
}
