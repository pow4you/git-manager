// Gateway: Tags, local and on the remotes.
import { invoke } from "@tauri-apps/api/core";

/** What tags the remotes had when last asked (`git ls-remote --tags`), and the local ones. */
export interface RemoteTags {
  /** Remote name to tag name to object. */
  remotes: Record<string, Record<string, string>>;
  /** Local tag name to object. */
  local: Record<string, string>;
  /** When the remotes were asked, unix seconds; 0 when never. */
  checked: number;
  /** Remotes that could not be reached on the last check. */
  errors: Record<string, string>;
}

export const tagsApi = {
  /** The cached answer of the remotes; no network. */
  remoteTags: (repo: string) => invoke<RemoteTags>("remote_tags", { repo }),
  /** Asks every remote for its tags. */
  refreshRemoteTags: (repo: string) => invoke<RemoteTags>("refresh_remote_tags", { repo }),
  tagNameProblem: (repo: string, name: string) => invoke<string | null>("tag_name_problem", { repo, name }),
  createTag: (repo: string, name: string, target: string, message: string) =>
    invoke<string>("create_tag", { repo, name, target, message }),
  deleteTag: (repo: string, name: string) => invoke<string>("delete_tag", { repo, name }),
  pushTag: (repo: string, remote: string, name: string) => invoke<string>("push_tag", { repo, remote, name }),
  pushAllTags: (repo: string, remote: string) => invoke<string>("push_all_tags", { repo, remote }),
  deleteRemoteTag: (repo: string, remote: string, name: string) => invoke<string>("delete_remote_tag", { repo, remote, name }),
};
