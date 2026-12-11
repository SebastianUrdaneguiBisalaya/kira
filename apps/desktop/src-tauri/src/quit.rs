//! Quitting: from the window, the menu, `Cmd+Q` or a signal.

use tauri::{AppHandle, Manager};

use crate::state::{AppState, Feed, lock};

/// The user asked to quit. Active sessions are only abandoned once the UI
/// confirms; without a UI to ask, Kira just quits.
pub(crate) fn request(app: &AppHandle) {
    let state = app.state::<AppState>();
    let active = state.sessions.active_sessions();
    if active > 0
        && let Some(watcher) = lock(&state.watcher).as_ref()
    {
        let question = Feed::QuitRequested {
            active_sessions: u32::try_from(active).unwrap_or(u32::MAX),
        };
        if watcher.channel.send(question).is_ok() {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
            return;
        }
    }
    app.exit(0);
}

/// Quits without asking when the terminal or the system says so.
pub(crate) fn on_signals(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        if let Err(error) = signal().await {
            eprintln!("cannot listen for signals: {error}");
            return;
        }
        app.exit(0);
    });
}

#[cfg(unix)]
async fn signal() -> std::io::Result<()> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut hangup = signal(SignalKind::hangup())?;
    tokio::select! {
        _ = interrupt.recv() => {}
        _ = terminate.recv() => {}
        _ = hangup.recv() => {}
    }
    Ok(())
}

#[cfg(not(unix))]
async fn signal() -> std::io::Result<()> {
    tokio::signal::ctrl_c().await
}
