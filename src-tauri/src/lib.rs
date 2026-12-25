//! Git Manager's Rust backend: the Tauri app and the commands the Vue frontend invokes.
//!
//! The frontend calls the commands in [`commands`] over IPC, one file per group. A command is a
//! thin adapter: it gets the repository's context from [`services::AppServices`], calls one
//! function of its group's service off the main thread with [`blocking`], and returns a
//! serializable result or an error string that the frontend shows in its error bar.
//!
//! [`services`] do the work, one folder per group; [`core`] is what they stand on: the git CLI,
//! a repository's context, the shared state, the databases and the logs. The app's data is in
//! `app.db` in the config dir, and what can be loaded again in `cache.db` in the cache dir (see
//! [`core::store`]). [`core::logging`] writes leveled, rotating log files to `<config dir>/logs`
//! (see that module for levels and the `GIT_MANAGER_LOG` override), and [`core::redact`] masks
//! credentials before anything is logged.
//!
//! Started with `--bench <repo>...`, it times the reads it makes when a repository opens and
//! prints them (see [`bench`]); with `--split-eval <repo>...` it scores the commit split against
//! real history (see [`split_eval`]).
//!
//! Started with `--run-queue` (by Windows Task Scheduler), the binary runs due queue items
//! headless and exits without opening a window; see [`queue::headless`].
//!
//! Browse these docs with `cargo doc --document-private-items --open`: every module is
//! private to the crate.

// The crate docs link to its private modules, which `--document-private-items` renders.
#![allow(rustdoc::private_intra_doc_links)]

mod checks;
mod commands;
mod core;
mod services;

use tauri::{AppHandle, Emitter, Manager};

use checks::{bench, split_eval};
use crate::core::{logging, redact};
use services::app::feedback;
use services::{AppServices, queue};

/// Run blocking git work off the main thread.
///
/// Errors are logged at `warn` with the command's source location (the caller of this
/// function), so that every failure the frontend shows also lands in the log file; a panic in
/// the work is logged by the panic hook and reaches the frontend as an error.
#[track_caller]
fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> impl std::future::Future<Output = Result<T, String>> {
    let caller = std::panic::Location::caller();
    async move {
        let result = tauri::async_runtime::spawn_blocking(f)
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
        if let Err(e) = &result {
            log::warn!(
                "command at {}:{} failed: {}",
                caller.file(),
                caller.line(),
                redact::secrets(e)
            );
        }
        result
    }
}

/// Runs due queue items every 20 seconds while the app is open and tells the window.
fn start_queue_runner(app: AppHandle) {
    std::thread::spawn(move || {
        let Ok(queue) = app.state::<AppServices>().queue() else {
            return;
        };
        queue.keep_running(std::time::Duration::from_secs(20), |outcomes| {
            let _ = app.emit("queue-ran", outcomes);
        })
    });
}

/// Start the app: set up logging and the panic hook, then either run the queue headless
/// (`--run-queue`) or open the window and serve the frontend's commands.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // `--bench <repo>...`: time the reads the app makes when it opens a repository, no window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--bench") {
        bench::run(&args);
        return;
    }
    // `--split-eval <repo>...`: score the commit split against real history, no window.
    if args.iter().any(|a| a == "--split-eval") {
        split_eval::run(&args);
        return;
    }
    // Started by Windows Task Scheduler while the app is closed: run the queue, no window.
    if std::env::args().any(|a| a == "--run-queue") {
        let services = AppServices::new();
        let dir = queue::config_dir_without_app();
        let level = services.settings().ok().map(|s| s.log_level);
        logging::init(dir.as_deref(), logging::Process::Queue, level.as_deref());
        logging::install_panic_hook();
        match services.queue() {
            Ok(queue) => queue::headless(&queue),
            Err(e) => log::error!("the queue was not run: {e}"),
        }
        log::info!("queue run finished");
        log::logger().flush();
        return;
    }
    let handler: Box<dyn Fn(tauri::ipc::Invoke) -> bool + Send + Sync> = Box::new(tauri::generate_handler![
        commands::accounts::add_forge_account,
        commands::accounts::login_platforms,
        commands::accounts::start_login,
        commands::accounts::finish_login,
        commands::accounts::cancel_login,
        commands::accounts::token_login,
        commands::accounts::sign_out,
        commands::accounts::signed_in_profiles,
        commands::accounts::list_profiles,
        commands::accounts::save_profile,
        commands::accounts::delete_profile,
        commands::accounts::repo_identity,
        commands::accounts::use_profile,
        commands::app::git_log,
        commands::app::open_log_folder,
        commands::app::system_display,
        commands::app::get_settings,
        commands::app::save_settings,
        commands::app::set_title_bar_color,
        commands::app::detect_ides,
        commands::app::resolve_ide,
        commands::app::open_in_ide,
        commands::app::open_in_terminal,
        commands::app::open_folder,
        commands::app::open_file,
        commands::app::test_ide,
        commands::app::about_info,
        commands::app::update_status,
        commands::app::install_tool,
        commands::app::git_call_history,
        commands::app::log_frontend,
        commands::app::take_crash_reports,
        commands::app::report_context,
        commands::app::send_feedback,
        commands::branches::list_branches,
        commands::branches::cleanup_candidates,
        commands::branches::delete_branches,
        commands::branches::restore_branch,
        commands::branches::branch_name_problem,
        commands::branches::branch_name_problems,
        commands::branches::create_branch,
        commands::branches::set_branch_parent,
        commands::branches::set_branch_off,
        commands::branches::rename_branch,
        commands::branches::delete_branch,
        commands::branches::branch_name_for,
        commands::branches::branch_name_preview,
        commands::branches::branch_groups,
        commands::branches::switch_branch,
        commands::changes::working_status,
        commands::changes::file_diff,
        commands::changes::file_sides,
        commands::changes::file_bytes,
        commands::changes::apply_lines,
        commands::changes::stage_files,
        commands::changes::unstage_files,
        commands::changes::commit_receipt,
        commands::changes::discard_preview,
        commands::changes::discard_changes,
        commands::changes::commit,
        commands::changes::suggest_message,
        commands::changes::commit_plan,
        commands::changes::commit_plan_message,
        commands::changes::commit_plan_apply,
        commands::changes::commit_plan_stage,
        commands::changes::absorb_plan,
        commands::changes::absorb_check,
        commands::changes::absorb_apply,
        commands::changes::suggest_branches,
        commands::changes::remove_lock,
        commands::forge::forge_avatar,
        commands::forge::author_logins,
        commands::forge::forge_status,
        commands::forge::cached_forge_status,
        commands::forge::forge_sign_in,
        commands::forge::forge_sign_in_again,
        commands::forge::fetch_request_head,
        commands::forge::check_out_fork_request,
        commands::forge::run_pipeline_again,
        commands::forge::pipeline_choices,
        commands::forge::run_pipeline,
        commands::forge::create_workflow,
        commands::forge::release_draft,
        commands::forge::create_release,
        commands::forge::release_text,
        commands::forge::edit_release,
        commands::forge::publish_release,
        commands::forge::delete_release_draft,
        commands::forge::attach_release_files,
        commands::forge::check_release_files,
        commands::forge::cancel_release_upload,
        commands::forge::delete_release_file,
        commands::forge::push_receipt,
        commands::forge::secret_lines,
        commands::forge::branch_protected,
        commands::forge::push_branch,
        commands::forge::pr_draft,
        commands::forge::create_pr,
        commands::forge::ask_reviewers,
        commands::history::search_commits,
        commands::history::list_files,
        commands::history::graph_search,
        commands::history::load_graph,
        commands::history::graph_marks,
        commands::history::change_of,
        commands::history::change_history,
        commands::history::version_difference,
        commands::history::version_patch,
        commands::history::diverged_changes,
        commands::history::commit_detail,
        commands::history::commit_file_diff,
        commands::queue::queue_list,
        commands::queue::queue_push,
        commands::queue::drip_source,
        commands::queue::queue_drip,
        commands::queue::queue_commit,
        commands::queue::queue_cancel,
        commands::queue::queue_run_now,
        commands::queue::queue_clear_finished,
        commands::remotes::list_remotes,
        commands::remotes::set_main_remote,
        commands::remotes::remove_remote,
        commands::repositories::list_repos,
        commands::repositories::add_repo,
        commands::repositories::remove_repo,
        commands::repositories::repo_details,
        commands::repositories::gitignore_templates,
        commands::repositories::create_repo,
        commands::repositories::remote_repos,
        commands::repositories::clone_repo,
        commands::repositories::cancel_clone,
        commands::repositories::remote_heads,
        commands::repositories::clone_folders,
        commands::repositories::set_clone_folders,
        commands::repositories::clone_state,
        commands::repositories::clone_size,
        commands::repositories::complete_clone,
        commands::repositories::repo_health,
        commands::repositories::run_maintenance,
        commands::repositories::schedule_maintenance,
        commands::repositories::publish_info,
        commands::repositories::publish_repo,
        commands::rewrite::redate_load,
        commands::rewrite::redate_apply,
        commands::rewrite::commit_context,
        commands::rewrite::move_commit,
        commands::rewrite::copy_commit,
        commands::rewrite::check_restore_version,
        commands::rewrite::restore_version,
        commands::rewrite::revert_commit,
        commands::rewrite::check_commit_targets,
        commands::rewrite::check_revert,
        commands::rewrite::check_reshape,
        commands::rewrite::reshape_receipt,
        commands::rewrite::patch_changes,
        commands::rewrite::conflict_radar,
        commands::rewrite::reset_to,
        commands::rewrite::checkout_commit,
        commands::rewrite::reshape_load,
        commands::rewrite::reshape_apply,
        commands::rewrite::operation_state,
        commands::rewrite::operation_continue,
        commands::rewrite::operation_abort,
        commands::rewrite::undo_recorded,
        commands::rewrite::list_recordings,
        commands::rewrite::forget_recordings,
        commands::rewrite::resplit_load,
        commands::rewrite::resplit_preview,
        commands::rewrite::resplit_create,
        commands::rewrite::merge_preview,
        commands::rewrite::merge_branch,
        commands::runs::run_on_commit,
        commands::runs::judge_command,
        commands::runs::stop_run,
        commands::runs::delete_run_folder,
        commands::runs::check_commits,
        commands::runs::bisect_step,
        commands::runs::bisect_run,
        commands::runs::bisect_files,
        commands::stacks::stack_fits,
        commands::stacks::stack_commits,
        commands::stacks::stack_checks,
        commands::stacks::sync_stack_preview,
        commands::stacks::sync_stack,
        commands::stacks::stack_requests,
        commands::stacks::open_stack_requests,
        commands::sync::fetch_all,
        commands::sync::background_fetch,
        commands::sync::watch_repo,
        commands::sync::unwatch_repo,
        commands::sync::look_again,
        commands::sync::settled,
        commands::sync::pull_check,
        commands::sync::pull,
        commands::sync::pull_branch,
        commands::sync::update_check,
        commands::sync::divergence_story,
        commands::sync::rebase_receipt,
        commands::sync::check_rebase,
        commands::sync::update_from,
        commands::sync::stash_list,
        commands::sync::stash_save,
        commands::sync::stash_apply,
        commands::sync::stash_drop,
        commands::sync::stash_restore,
        commands::tags::remote_tags,
        commands::tags::refresh_remote_tags,
        commands::tags::tag_name_problem,
        commands::tags::create_tag,
        commands::tags::delete_tag,
        commands::tags::push_tag,
        commands::tags::push_all_tags,
        commands::tags::delete_remote_tag,
        commands::undo::undo_last,
        commands::undo::redo_last,
        commands::undo::archive_list,
        commands::undo::archive_restore,
        commands::undo::archive_forget,
        commands::undo::timeline_list,
        commands::undo::timeline_at,
        commands::undo::timeline_restore,
        commands::undo::timeline_restore_branch,
        commands::undo::timeline_restore_work,
        commands::undo::timeline_untracked,
        commands::undo::lost_list,
        commands::undo::lost_restore,
        commands::worktrees::list_worktrees,
        commands::worktrees::worktree_changes,
        commands::worktrees::worktree_default_path,
        commands::worktrees::add_worktree,
        commands::worktrees::remove_worktree,
        commands::worktrees::prune_worktrees,
    ]);
    tauri::Builder::default()
        .manage(AppServices::new())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let services = app.state::<AppServices>();
            let dir = services.app().ok().map(|a| a.config_dir().to_path_buf());
            let settings = services.settings().ok();
            logging::init(
                dir.as_deref(),
                logging::Process::App,
                settings.as_ref().map(|s| s.log_level.as_str()),
            );
            if let Some(dir) = &dir {
                feedback::install(dir);
            }
            logging::install_panic_hook();
            start_queue_runner(app.handle().clone());
            let window = app.handle().clone();
            services.on_state_changed(move |change| drop(window.emit("state-changed", change)));
            Ok(())
        })
        // Log every IPC command by name before it runs (its result is logged where it fails).
        .invoke_handler(move |invoke| {
            let command = invoke.message.command();
            if command != "log_frontend" {
                log::debug!("ipc {command}");
            }
            handler(invoke)
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            log::error!("the app stopped with an error: {e}");
            log::logger().flush();
            panic!("error while running tauri application: {e}");
        });
}
