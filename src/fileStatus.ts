import type { FileStatus } from "./api";
import type { MessageKey } from "./i18n";
import { t } from "./i18n";

const KEYS: Record<string, MessageKey> = {
  A: "common.fileStatus.A",
  M: "common.fileStatus.M",
  D: "common.fileStatus.D",
  R: "common.fileStatus.R",
  C: "common.fileStatus.C",
  T: "common.fileStatus.T",
  U: "common.fileStatus.U",
  "?": "common.fileStatus.?",
};

/** "Added" for A, and so on; an unknown letter is shown as it is. */
export function statusTitle(letter: string): string {
  const key = KEYS[letter];
  return key ? t(key) : letter;
}

/** The one letter shown for an uncommitted file: U for a conflict, ? for a new file, else its
 * work tree change, else its staged change. */
export function workTreeLetter(f: FileStatus): string {
  if (f.conflicted) return "U";
  if (f.untracked) return "?";
  return f.worktree !== "." ? f.worktree : f.index;
}
