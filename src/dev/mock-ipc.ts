// Dev only: lets the UI run in a plain browser (`pnpm dev`, no Tauri) using backend output
// recorded from a real repository. Regenerate fixture.json with the `dump_ui_fixture` test in
// src-tauri/src/fixture_tests.rs. Deletions and restores only pretend to succeed.
import { mockIPC } from "@tauri-apps/api/mocks";
import fixture from "./fixture.json";

type Args = Record<string, unknown>;

export function installMockIpc() {
  const repo = { path: fixture.repo, name: "demo (mock)" };
  mockIPC((cmd: string, args?: unknown) => {
    const a = (args ?? {}) as Args;
    switch (cmd) {
      case "list_repos":
      case "add_repo":
      case "remove_repo":
        return [repo];
      case "list_branches":
        return fixture.branches;
      case "load_graph":
        return fixture.graph;
      case "commit_detail":
        return (fixture.details as Record<string, unknown>)[a.hash as string];
      case "cleanup_candidates":
        return fixture.candidates;
      case "delete_branches":
        return (a.targets as { branch: string; remote: string | null }[]).map((t) => ({
          target: t,
          ok: true,
          message: `Deleted ${t.remote ? `${t.remote}/` : ""}${t.branch} (mock)`,
        }));
      case "restore_branch":
        return `Restored (mock)`;
      case "fetch_all":
        return "";
      case "working_status":
        return fixture.status;
      case "file_diff":
        return (fixture.diffs as Record<string, unknown>)[a.path as string];
      case "apply_lines":
      case "stage_files":
      case "unstage_files":
        console.info(cmd, a);
        return null;
      case "commit":
        return fixture.graph.rows[0].hash;
      case "open_in_webstorm":
        console.info("open_in_webstorm", a);
        return null;
      case "plugin:dialog|open":
        return null;
      default:
        throw new Error(`mock-ipc: no handler for ${cmd}`);
    }
  });
}
