// What a screen reader says for a row of the graph: the message first, then what the row shows with
// bubbles, marks and lines.
import type { Row } from "./gateway/history";
import { relativeTime, shortSha } from "./format";
import { bubbles } from "./graphRefs";
import { t } from "./i18n";

/** The id of a row's element, which the graph names as the active one. */
export const rowId = (hash: string) => `graph-${hash}`;

type State = { workTree?: boolean; changes?: number; unpushed?: boolean };

export function rowLabel(row: Row, state: State = {}): string {
  const other = row.worktree;
  if (other) return t("history.row.worktree", { name: other.name, n: other.changes }, other.changes);
  if (state.workTree) return t("history.row.work", { n: state.changes ?? 0 }, state.changes ?? 0);
  const parts = [row.subject];
  if (row.stash) parts.push(t("history.row.stash", { name: row.stash.name }));
  for (const b of bubbles(row.refs)) {
    const name = b.remote ? t("history.row.both", { name: b.text, remote: b.remote }) : b.text;
    parts.push(t(`history.row.${b.kind}`, { name }));
  }
  if (row.folded !== null) parts.push(t("history.row.folded", { n: row.folded }, row.folded));
  else if (row.parents.length > 1 && !row.stash) parts.push(t("history.row.merge"));
  if (state.unpushed) parts.push(t("history.row.unpushed"));
  if (row.shallow) parts.push(t("history.graph.shallow"));
  if (row.author) parts.push(t("history.row.by", { name: row.author }));
  parts.push(relativeTime(row.time));
  if (!row.stash) parts.push(t("history.row.commit", { sha: shortSha(row.hash) }));
  parts.push(t("history.row.lane", { n: row.col + 1 }));
  return parts.filter(Boolean).join(", ");
}
