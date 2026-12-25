// Which sections of the sidebar are open when nobody chose: the local branches always, the remote ones
// when a few rows of both fit, then the others by importance while all of their rows still fit (pipelines
// while a few do: the newest are on top, and one that failed should be seen). What the
// user opened or folded stays that way and counts first.

export interface Room<Id extends string> {
  /** The sections shown, the most important first: local, remote, then the rest. */
  order: readonly Id[];
  /** Rows each has now; one that is missing has none. */
  rows: Partial<Record<Id, number>>;
  opened: readonly Id[];
  closed: readonly Id[];
  /** Pixels for all sections together (0: not measured yet) and for one row. */
  height: number;
  row: number;
}

/** Below the rows of an open section: its padding and lower edge. */
const EDGE = 12;
const LOCAL = "local";
const REMOTE = "remote";
const PIPELINES = "pipelines";

/** The height of an open section with this many rows, its header included. */
const tall = (rows: number, row: number) => (Math.max(rows, 1) + 1) * row + EDGE;

/** However little room there is, an open section keeps this many rows: more for local branches. */
export const leastRows = (id: string, rows: number) => Math.min(Math.max(rows, 1), id === LOCAL ? 5 : 3);

export function openSections<Id extends string>({ order, rows, opened, closed, height, row }: Room<Id>): Set<Id> {
  const open = new Set(order.filter((id) => opened.includes(id) || (id === LOCAL && !closed.includes(id))));
  const count = (id: Id) => rows[id] ?? 0;
  const fits = (more: Id, size: (id: Id) => number) =>
    order.reduce((sum, id) => sum + (open.has(id) || id === more ? size(id) : row), 0) <= height;

  for (const id of order) {
    if (open.has(id) || closed.includes(id)) continue;
    const fewFit = () => fits(id, (i) => tall(leastRows(i, count(i)), row));
    if (id === REMOTE) {
      // Nothing less important opens in its place.
      if (height && !fewFit()) break;
      open.add(id);
    } else if (id === PIPELINES) {
      if (height && count(id) && fewFit()) open.add(id);
    } else if (height && count(id) && fits(id, (i) => tall(count(i), row))) open.add(id);
  }
  return open;
}

/** The least height of the local branches: more than half of what the other open sections can spare, so
 * that hundreds of remote branches do not squeeze them. */
export function localHeight<Id extends string>(room: Room<Id>, open: ReadonlySet<Id>): number {
  const rows = (id: Id) => room.rows[id] ?? 0;
  const local = room.order.find((id) => id === LOCAL);
  const own = local ? rows(local) : 0;
  const others = room.order.reduce(
    (sum, id) => sum + (id === LOCAL ? 0 : open.has(id) ? tall(leastRows(id, rows(id)), room.row) : room.row),
    0,
  );
  const share = Math.max(tall(leastRows(LOCAL, own), room.row), (room.height - others) * 0.6);
  return Math.round(Math.min(tall(own, room.row), share));
}
