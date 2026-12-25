//! The commands the frontend invokes, one file per group (backend rework, step 3), the same
//! groups as `src/gateway/` in the frontend. A command is a thin adapter: it takes the IPC
//! arguments, gets the repository's [`RepoCtx`](crate::core::repo_ctx::RepoCtx) from
//! [`AppServices`](crate::services::AppServices), calls one service function off the main thread
//! with [`blocking`](crate::blocking), and returns its result. No work of its own: the
//! `commands_with_work` rule in `layer_rules.rs` counts the ones that still do some.

pub mod accounts;
pub mod app;
pub mod branches;
pub mod changes;
pub mod forge;
pub mod history;
pub mod queue;
pub mod remotes;
pub mod repositories;
pub mod rewrite;
pub mod runs;
pub mod stacks;
pub mod sync;
pub mod tags;
pub mod undo;
pub mod worktrees;

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Runtime};

use crate::core::repo_ctx::RepoCtx;

/// `ctx` for work the user waits for: how far along it is comes as `work-progress` events.
fn waited_for<R: Runtime>(app: AppHandle<R>, ctx: &RepoCtx) -> RepoCtx {
    ctx.telling(Arc::new(move |told| drop(app.emit("work-progress", told))))
}

/// Sending real IPC calls to commands in tests, through Tauri's mock runtime: the same
/// argument names, managed state and errors the frontend gets.
#[cfg(test)]
pub mod testing {
    use serde_json::Value;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };
    use tauri::webview::InvokeRequest;
    use tauri::{Emitter, Listener, Manager, WebviewWindow, WebviewWindowBuilder};

    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, channel};

    use crate::services::AppServices;
    use crate::checks::test_git::sh;

    /// A repository on `main` with one commit (`a.txt`), in a folder of its own that goes when
    /// this is dropped.
    pub struct TestRepo {
        pub root: PathBuf,
        /// The work tree, `<root>/repo`.
        pub dir: PathBuf,
    }

    impl TestRepo {
        /// `name` tells the tests' folders apart.
        pub fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("git-manager-cmd-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let dir = root.join("repo");
            std::fs::create_dir_all(&dir).unwrap();
            sh(&dir, &["init", "-q", "-b", "main"]);
            for (key, value) in [
                ("user.name", "Test"),
                ("user.email", "test@example.invalid"),
                ("commit.gpgsign", "false"),
                ("core.autocrlf", "false"),
            ] {
                sh(&dir, &["config", key, value]);
            }
            let repo = Self { root, dir };
            repo.commit("a.txt", "one\n", "first");
            repo
        }

        /// The path, as the frontend sends it.
        pub fn path(&self) -> String {
            self.dir.to_string_lossy().into_owned()
        }

        pub fn git(&self, args: &[&str]) -> String {
            sh(&self.dir, args)
        }

        pub fn write(&self, file: &str, text: &str) {
            let path = self.dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).unwrap();
            std::fs::write(path, text).unwrap();
        }

        /// Writes a file and commits it; the new commit's hash.
        pub fn commit(&self, file: &str, text: &str, message: &str) -> String {
            self.write(file, text);
            self.git(&["add", file]);
            self.git(&["commit", "-q", "-m", message]);
            self.git(&["rev-parse", "HEAD"])
        }

        /// A bare repository next to it, added as the remote `origin` with `main` pushed.
        pub fn with_origin(self) -> Self {
            sh(
                &self.root,
                &["init", "-q", "--bare", "-b", "main", "origin.git"],
            );
            let origin = self.root.join("origin.git");
            self.git(&["remote", "add", "origin", &origin.to_string_lossy()]);
            self.git(&["push", "-q", "-u", "origin", "main"]);
            self
        }
    }

    impl Drop for TestRepo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// A mock app with [`AppServices`] and the given commands, and its window. Its config dir is
    /// an empty folder of its own, never the one of the app installed here.
    pub struct App {
        app: tauri::App<MockRuntime>,
        window: WebviewWindow<MockRuntime>,
        /// The config dir made for it, removed with it.
        config: Option<PathBuf>,
    }

    impl Drop for App {
        fn drop(&mut self) {
            self.app.state::<AppServices>().close();
            if let Some(dir) = &self.config {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }

    impl App {
        pub fn new(
            handler: impl Fn(tauri::ipc::Invoke<MockRuntime>) -> bool + Send + Sync + 'static,
        ) -> Self {
            static MADE: AtomicUsize = AtomicUsize::new(0);
            let config = std::env::temp_dir().join(format!(
                "git-manager-cmd-config-{}-{}",
                std::process::id(),
                MADE.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&config);
            let mut app = Self::with(AppServices::with_config_dir(&config), handler);
            app.config = Some(config);
            app
        }

        /// The same, with these services (a test config dir, say).
        pub fn with(
            services: AppServices,
            handler: impl Fn(tauri::ipc::Invoke<MockRuntime>) -> bool + Send + Sync + 'static,
        ) -> Self {
            let app = mock_builder()
                .manage(services)
                .invoke_handler(handler)
                .build(mock_context(noop_assets()))
                .expect("the mock app builds");
            let window = WebviewWindowBuilder::new(&app, "main", Default::default())
                .build()
                .expect("the mock window opens");
            let to = app.handle().clone();
            app.state::<AppServices>()
                .on_state_changed(move |change| drop(to.emit("state-changed", change)));
            Self {
                app,
                window,
                config: None,
            }
        }

        /// The payloads of an event, as they are sent from here on.
        pub fn listen(&self, event: &str) -> Receiver<Value> {
            let (send, received) = channel();
            self.app.listen_any(event, move |e| {
                let _ = send.send(serde_json::from_str(e.payload()).unwrap());
            });
            received
        }
    }

    /// Invokes `cmd` with `args`, as `invoke(cmd, args)` in the frontend does.
    pub fn invoke(app: &App, cmd: &str, args: Value) -> Result<Value, Value> {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        get_ipc_response(
            &app.window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.parse().unwrap(),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|body| body.deserialize::<Value>().unwrap())
    }
}
