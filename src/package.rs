//! MSIX package identity. ZIP and setup editions have none.
use std::sync::LazyLock;
use vrcq::model::Res;
use windows::{
    ApplicationModel::{
        Activation::ActivationKind, AppInstance, Package, StartupTask, StartupTaskState,
    },
    core::HSTRING,
};

/// Matches the TaskId in tools/msix.xml.
const TASK: &str = "VRCQ";

pub fn packaged() -> bool {
    static PACKAGED: LazyLock<bool> = LazyLock::new(|| Package::Current().is_ok());
    *PACKAGED
}

/// Windows starts the task without the watcher's command line argument.
pub fn started_at_sign_in() -> bool {
    packaged()
        && AppInstance::GetActivatedEventArgs()
            .and_then(|args| args.Kind())
            .is_ok_and(|kind| kind == ActivationKind::StartupTask)
}

fn task() -> windows::core::Result<StartupTask> {
    StartupTask::GetAsync(&HSTRING::from(TASK))?.get()
}

fn is_on(state: StartupTaskState) -> bool {
    matches!(
        state,
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy
    )
}

pub fn startup_allowed() -> bool {
    task().and_then(|t| t.State()).is_ok_and(is_on)
}

pub fn allow_startup(on: bool) -> Res<()> {
    let task = task().map_err(|e| e.to_string())?;
    if !on {
        return task.Disable().map_err(|e| e.to_string());
    }
    let state = task
        .RequestEnableAsync()
        .and_then(|request| request.get())
        .map_err(|e| e.to_string())?;
    // Windows never lets an app undo the user's choice in Task Manager.
    if is_on(state) {
        Ok(())
    } else {
        Err("Turn on VRCQ in Windows Settings > Apps > Startup.".into())
    }
}
