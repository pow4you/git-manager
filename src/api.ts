// Re-exports src/gateway/ and src/format.ts while views and stores still import "@/api".
// Goes when the last group has moved (see src/gateway/README.md).
import { repositoriesApi } from "./gateway/repositories";
import { branchesApi } from "./gateway/branches";
import { historyApi } from "./gateway/history";
import { changesApi } from "./gateway/changes";
import { rewriteApi } from "./gateway/rewrite";
import { undoApi } from "./gateway/undo";
import { runsApi } from "./gateway/runs";
import { syncApi } from "./gateway/sync";
import { tagsApi } from "./gateway/tags";
import { remotesApi } from "./gateway/remotes";
import { worktreesApi } from "./gateway/worktrees";
import { queueApi } from "./gateway/queue";
import { forgeApi } from "./gateway/forge";
import { accountsApi } from "./gateway/accounts";
import { appApi } from "./gateway/app";

export * from "./gateway/repositories";
export * from "./gateway/branches";
export * from "./gateway/history";
export * from "./gateway/changes";
export * from "./gateway/rewrite";
export * from "./gateway/undo";
export * from "./gateway/runs";
export * from "./gateway/sync";
export * from "./gateway/tags";
export * from "./gateway/remotes";
export * from "./gateway/worktrees";
export * from "./gateway/queue";
export * from "./gateway/forge";
export * from "./gateway/accounts";
export * from "./gateway/app";
export * from "./format";

/** Every backend command in one object, as before the split. */
export const api = {
  ...repositoriesApi,
  ...branchesApi,
  ...historyApi,
  ...changesApi,
  ...rewriteApi,
  ...undoApi,
  ...runsApi,
  ...syncApi,
  ...tagsApi,
  ...remotesApi,
  ...worktreesApi,
  ...queueApi,
  ...forgeApi,
  ...accountsApi,
  ...appApi,
};
