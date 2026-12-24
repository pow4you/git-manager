# Checks

Guards for the whole backend. All but `bench.rs` and `split_eval.rs` run with `cargo test` only.

| File | What it checks |
|---|---|
| `layer_rules.rs` | The rework's rules (commands thin, services on `RepoCtx`, no statics, no JSON files or databases outside the store, no decisions on git's wording). A count per rule that may only go down. |
| `fixture_tests.rs` | Whole operations against throwaway repositories. |
| `opening_tests.rs` | A repository opens with what the last run saved, before git has answered. |
| `look_tests.rs` | After a change the window is told once what is different, and reading alone never sets that off. |
| `preview_tests.rs` | What the previews before risky actions say, and what the actions then do. |
| `stacks_tests.rs` | Stacks, checks and bisect against throwaway repositories, a local remote and a stub forge; also how many git calls a trial takes. |
| `surgery_tests.rs` | Absorbing staged changes into earlier commits, and conflicts resolved from a recording. |
| `test_git.rs` | Helper: runs git in those test repositories. |
| `bench.rs` | `--bench <repo>`: times what opening a repository asks git for. Part of the app, not a test. |
| `split_eval.rs` | `--split-eval <repo>`: squashes real commits, splits them again and scores the result, per rule. `scripts/split-eval` runs it on a fixed set. Part of the app, not a test. |
