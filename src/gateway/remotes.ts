// Gateway: Remotes.
import { invoke } from "@tauri-apps/api/core";

/** One remote of the repository (`remotes::Remote`). */
export interface Remote {
  name: string;
  /** Where git fetches from, without a password. */
  url: string;
  /** The one whose forge and default branch the app goes by. */
  main: boolean;
  /** How many of its branches are known here. */
  branches: number;
  /** Local branches that follow one of its branches. */
  trackedBy: string[];
}

export const remotesApi = {
  listRemotes: (repo: string) => invoke<Remote[]>("list_remotes", { repo }),
  setMainRemote: (repo: string, name: string) => invoke<string>("set_main_remote", { repo, name }),
  removeRemote: (repo: string, name: string) => invoke<string>("remove_remote", { repo, name }),
};
