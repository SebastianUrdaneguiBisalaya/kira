//! Integrated terminals.

use std::{path::PathBuf, sync::Arc};

use kira_terminal::{Size, Terminal, TerminalConfig, TerminalEvent};
use tauri::{
    State,
    ipc::{Channel, InvokeResponseBody},
};

use crate::{
    error::{CommandError, CommandResult},
    state::{AppState, lock},
};

const MAX_TERMINALS: usize = 16;

fn find(state: &AppState, id: u32) -> CommandResult<Arc<Terminal>> {
    lock(&state.terminals)
        .get(&id)
        .cloned()
        .ok_or_else(|| CommandError::not_found("terminal"))
}

/// Opens the user's shell in `dir`. `output` receives bytes while it runs and,
/// last, the exit code as a number.
#[tauri::command]
pub(super) async fn terminal_open(
    state: State<'_, AppState>,
    dir: PathBuf,
    size: Size,
    output: Channel<InvokeResponseBody>,
) -> CommandResult<u32> {
    if lock(&state.terminals).len() >= MAX_TERMINALS {
        return Err(CommandError::other("close a terminal to open another"));
    }
    let config = TerminalConfig {
        dir,
        size,
        program: None,
    };
    let (terminal, mut events) = Terminal::open(config).await?;
    let id = state.next_id();
    let terminals = Arc::clone(&state.terminals);
    lock(&terminals).insert(id, Arc::new(terminal));
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            let message = match event {
                TerminalEvent::Output(bytes) => InvokeResponseBody::Raw(bytes),
                TerminalEvent::Exited { code } => InvokeResponseBody::Json(code.to_string()),
            };
            if output.send(message).is_err() {
                break;
            }
        }
        lock(&terminals).remove(&id);
    });
    Ok(id)
}

#[tauri::command]
pub(super) async fn terminal_write(
    state: State<'_, AppState>,
    id: u32,
    data: String,
) -> CommandResult<()> {
    Ok(find(&state, id)?.write(data.into_bytes()).await?)
}

#[tauri::command]
pub(super) async fn terminal_resize(
    state: State<'_, AppState>,
    id: u32,
    size: Size,
) -> CommandResult<()> {
    Ok(find(&state, id)?.resize(size)?)
}

/// Closing a terminal that already exited does nothing.
#[tauri::command]
pub(super) async fn terminal_close(state: State<'_, AppState>, id: u32) -> CommandResult<()> {
    let terminal = lock(&state.terminals).remove(&id);
    match terminal.map(Arc::try_unwrap) {
        Some(Ok(terminal)) => Ok(terminal.close().await?),
        // Still in use by a write: dropping the last reference kills it.
        Some(Err(_)) | None => Ok(()),
    }
}
