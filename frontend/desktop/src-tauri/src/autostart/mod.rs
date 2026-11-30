//! Launch at startup: registering the app to start when the user signs in.
//!
//! All decision logic lives in [`policy`] as pure functions, the persisted
//! preference lives in [`store`], and driving a login entry lives in
//! `registration`; the entry formats live in `run_key` (Windows) and
//! `launch_agent` (macOS). All of those are covered by tests. The OS calls
//! themselves are in the coverage-excluded `windows` and `macos` modules.
//!
//! This module is a thin adapter that prepares the login entry for the running
//! executable, drives it, and writes the reported state into the shared status.
//! It is excluded from coverage because every line of it is an unavoidable side
//! effect: see the coverage policy in `README.md`.
//!
//! Failures never stop the app. Preparing the entry happens on every
//! registration attempt, after the app has started, so a failure there is
//! logged like a failed OS call. Errors go to stderr, and the status carries
//! the registration state the OS actually reports, so the settings checkbox
//! never claims a registration that failed.

#[cfg(any(test, target_os = "macos"))]
mod launch_agent;
#[cfg(target_os = "macos")]
mod macos;
pub mod policy;
#[cfg(any(test, target_os = "windows", target_os = "macos"))]
mod registration;
#[cfg(any(test, target_os = "windows"))]
mod run_key;
mod store;
#[cfg(target_os = "windows")]
mod windows;

use tauri::{AppHandle, Manager};

use crate::paths::app_data_dir;
use crate::state::AppState;
use policy::{plan_startup, registration_outcome, reported_state, RegistrationOutcome};

/// Whether launch at startup is offered on this target.
///
/// Only Windows and macOS have a login entry. Elsewhere the setting is
/// reported as unsupported and the frontend hides it.
pub fn is_supported() -> bool {
    cfg!(any(target_os = "windows", target_os = "macos"))
}

/// Reconciles the OS registration with the stored preference and records the
/// resulting state in the shared status.
///
/// Must run before `keepawake::start_engine`, so the first broadcast already
/// carries the reconciled state. With no stored preference the default is
/// applied and persisted; an unresolvable data directory still applies the
/// default, but cannot persist it.
pub fn restore(app: &AppHandle) {
    if !is_supported() {
        return;
    }

    let dir = app_data_dir(app)
        .inspect_err(|error| eprintln!("insomniAPP: {error}"))
        .ok();
    let plan = plan_startup(dir.as_deref().and_then(store::load_launch_at_startup));

    if plan.persist_default {
        if let Some(dir) = &dir {
            if let Err(error) = store::save_launch_at_startup(dir, plan.desired) {
                eprintln!("insomniAPP: {error}");
            }
        }
    }

    let reported = apply(app, plan.desired);

    // The lock is taken only for the assignment, never across the file or OS
    // calls above, so a slow registration cannot stall the engine tick.
    app.state::<AppState>().record_launch_at_startup(reported);
}

/// Persists the user's `requested` preference and applies it to the OS.
///
/// Returns the registration state to report, or `None` when launch at startup
/// is unsupported on this target, in which case nothing is persisted. A failed
/// write is logged and the registration is still attempted, so the running
/// session reflects the click even if the next launch will not.
pub fn set_preference(app: &AppHandle, requested: bool) -> Option<bool> {
    if !is_supported() {
        return None;
    }

    if let Err(error) =
        app_data_dir(app).and_then(|dir| store::save_launch_at_startup(&dir, requested))
    {
        eprintln!("insomniAPP: {error}");
    }

    Some(apply(app, requested))
}

/// Brings the OS registration in line with `desired` and returns the state to
/// report.
///
/// Debug builds skip the OS entirely, so a development binary never registers
/// itself to launch at sign-in, and report `desired` as if it had succeeded.
fn apply(app: &AppHandle, desired: bool) -> bool {
    if cfg!(debug_assertions) {
        return reported_state(desired, RegistrationOutcome::Skipped);
    }

    let (change_succeeded, queried) = register(app, desired);

    reported_state(desired, registration_outcome(change_succeeded, queried))
}

/// Enables or disables the login entry, then queries the OS for the result.
///
/// Returns whether the change call succeeded and the queried state, or `None`
/// when the query failed. `enable` is called on every launch with the
/// preference on, which also rewrites the registered executable path after an
/// update; `disable` succeeds when nothing is registered.
#[cfg(target_os = "windows")]
fn register(_app: &AppHandle, desired: bool) -> (bool, Option<bool>) {
    registration::register(windows::RunKeyEntry::for_current_exe(), desired)
}

/// See the Windows variant. The Launch Agent lives under the user's home
/// directory and names the app's bundle identifier.
#[cfg(target_os = "macos")]
fn register(app: &AppHandle, desired: bool) -> (bool, Option<bool>) {
    let entry = app
        .path()
        .home_dir()
        .map_err(|error| format!("failed to resolve the home directory: {error}"))
        .and_then(|home| macos::LaunchAgentEntry::for_current_exe(&home, &app.config().identifier));

    registration::register(entry, desired)
}

/// Unsupported targets never reach this: [`restore`] and [`set_preference`]
/// return before applying anything. It exists only so [`apply`] compiles
/// everywhere without a login entry.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn register(_app: &AppHandle, _desired: bool) -> (bool, Option<bool>) {
    (false, None)
}
