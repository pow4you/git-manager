# Opening files in the IDE

Detection (`src-tauri/src/services/app/ide.rs`) looks in Program Files (and its `JetBrains` folder), `%LOCALAPPDATA%\Programs`, JetBrains Toolbox (`%LOCALAPPDATA%\JetBrains\Toolbox\apps` and its `scripts` folder) and PATH; on macOS in `/Applications` and `~/Applications`. The newest version of each product wins. Without a choice in Settings the app uses WebStorm if installed, else the first IDE found. `cargo test show_detected_ides -- --ignored --nocapture` prints what this machine has.

How a file at a line is opened:

| IDE | Arguments |
|---|---|
| JetBrains | `<repo> --line N <file>` |
| VS Code, Cursor | `<repo> -g <file>:N` |
| Zed, Sublime Text | `<repo> <file>:N` |
| Custom | the command with `{repo}`, `{file}`, `{line}` filled in; without a file, words containing `{file}` or `{line}` and a flag right before them are left out |

A launcher that exits with an error within two seconds is reported in the app.
