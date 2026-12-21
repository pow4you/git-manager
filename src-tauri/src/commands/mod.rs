//! The commands the frontend invokes, one file per group (backend rework, step 3), the same
//! groups as `src/gateway/` in the frontend. A command is a thin adapter: it takes the IPC
//! arguments, gets the repository's [`RepoCtx`](crate::repo_ctx::RepoCtx) from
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
pub mod repositories;
pub mod rewrite;
pub mod sync;
pub mod tags;
pub mod undo;
pub mod worktrees;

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
    use tauri::{WebviewWindow, WebviewWindowBuilder};

    use crate::services::AppServices;

    /// A mock app with [`AppServices`] and the given commands, and its window.
    pub struct App {
        _app: tauri::App<MockRuntime>,
        window: WebviewWindow<MockRuntime>,
    }

    impl App {
        pub fn new(
            handler: impl Fn(tauri::ipc::Invoke<MockRuntime>) -> bool + Send + Sync + 'static,
        ) -> Self {
            Self::with(AppServices::new(), handler)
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
            Self { _app: app, window }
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
