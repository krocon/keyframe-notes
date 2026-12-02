import { describe, expect, it } from 'vitest';
import { changedCells, TableView, VideoTableRow } from './video-table-model';

function row(over: Partial<VideoTableRow> = {}): VideoTableRow {
  return {
    id: 'a',
    n: 1,
    url: 'https://www.youtube.com/watch?v=a',
    file: false,
    targetName: 'a',
    duration: '',
    title: '',
    status: 'ready',
    detail: '',
    kind: 'ready',
    percent: null,
    ...over,
  };
}

const A = row();
const B = row({ id: 'b', n: 2, url: 'https://www.youtube.com/watch?v=b', targetName: 'b' });

function view(over: Partial<TableView> = {}): TableView {
  return { rows: [A, B], selectedId: null, locked: false, ...over };
}

const cells = (before: TableView | null, after: TableView) => {
  const changes = changedCells(before, after);
  return changes === 'all' ? 'all' : changes.map((c) => `${c.rowIndex}:${c.column}`);
};

describe('changedCells', () => {
  it('draws everything the first time', () => {
    expect(cells(null, view())).toBe('all');
  });

  it('draws nothing when the rows are new objects that show the same', () => {
    expect(cells(view(), view({ rows: [{ ...A }, { ...B }] }))).toEqual([]);
  });

  it('touches one cell for a key typed into it', () => {
    const typed = { ...A, url: 'https://www.youtube.com/watch?v=ab' };
    expect(cells(view(), view({ rows: [typed, B] }))).toEqual(['0:url']);
    const named = { ...B, targetName: 'bb' };
    expect(cells(view(), view({ rows: [A, named] }))).toEqual(['1:targetName']);
  });

  it('follows what the check says about a row', () => {
    const invalid = { ...A, url: 'x', status: 'not a YouTube address', kind: 'invalid' as const };
    expect(cells(view(), view({ rows: [invalid, B] }))).toEqual(['0:url', '0:status']);
  });

  it('draws the progress of the running row – and nothing while the number stays', () => {
    const running = { ...A, status: 'Download', kind: 'running' as const, percent: 10 };
    const before = view({ rows: [running, B], locked: true });
    const more = { ...running, percent: 11 };
    expect(cells(before, view({ rows: [more, B], locked: true }))).toEqual(['0:percent']);
    // an event that changes nothing to see (a bar without a number goes on moving)
    const busy = { ...running, percent: -1 };
    expect(
      cells(
        view({ rows: [busy, B], locked: true }),
        view({ rows: [{ ...busy }, B], locked: true }),
      ),
    ).toEqual([]);
    // the next stage: its name is the text of the row and the label of the bar
    const next = { ...running, status: 'Slides' };
    expect(cells(before, view({ rows: [next, B], locked: true }))).toEqual([
      '0:status',
      '0:percent',
    ]);
    // what the probe found: the title is the tooltip of the address
    const probed = { ...running, title: 'A talk', duration: '12:34' };
    expect(cells(before, view({ rows: [probed, B], locked: true }))).toEqual([
      '0:url',
      '0:duration',
    ]);
  });

  it('moves the mark of the selected row: every cell of the two rows, no other', () => {
    const all = (i: number) =>
      ['n', 'url', 'targetName', 'duration', 'status', 'percent', 'remove'].map((c) => `${i}:${c}`);
    expect(cells(view(), view({ selectedId: 'b' }))).toEqual(all(1));
    expect(cells(view({ selectedId: 'b' }), view({ selectedId: 'a' }))).toEqual([
      ...all(0),
      ...all(1),
    ]);
  });

  it('locks and unlocks what can be edited or removed, in every row', () => {
    const locked = ['0:url', '0:targetName', '0:remove', '1:url', '1:targetName', '1:remove'];
    expect(cells(view(), view({ locked: true }))).toEqual(locked);
    expect(cells(view({ locked: true }), view())).toEqual(locked);
  });

  it('draws everything when rows come, go or change places', () => {
    const c = row({ id: 'c', n: 3 });
    expect(cells(view(), view({ rows: [A, B, c] }))).toBe('all');
    expect(cells(view(), view({ rows: [{ ...B, n: 1 }] }))).toBe('all');
    expect(
      cells(
        view(),
        view({
          rows: [
            { ...B, n: 1 },
            { ...A, n: 2 },
          ],
        }),
      ),
    ).toBe('all');
    expect(cells(view(), view({ rows: [] }))).toBe('all');
  });
});
