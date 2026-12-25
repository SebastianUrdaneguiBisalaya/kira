//! Dictation and its speech models.

use kira_voice::{Dictation, DictationEvent, DictationModel, ModelProgress, ModelStatus};
use tauri::{State, ipc::Channel};
use tokio::sync::oneshot;

use crate::{
    error::{CommandError, CommandResult, ErrorCode},
    state::{AppState, lock},
};

/// The speech models on offer, how large they are and whether they are
/// downloaded.
#[tauri::command]
pub(super) async fn voice_models(state: State<'_, AppState>) -> CommandResult<Vec<ModelStatus>> {
    Ok(state.voice_models.status().await)
}

/// Downloads a speech model. Refused while a download is running.
#[tauri::command]
pub(super) async fn download_voice_model(
    state: State<'_, AppState>,
    model: DictationModel,
    progress: Channel<ModelProgress>,
) -> CommandResult<()> {
    let cancelled = {
        let mut running = lock(&state.voice_download);
        if running.as_ref().is_some_and(|cancel| !cancel.is_closed()) {
            return Err(CommandError::new(
                ErrorCode::Busy,
                "a model is already downloading",
            ));
        }
        let (cancel, cancelled) = oneshot::channel();
        *running = Some(cancel);
        cancelled
    };
    state
        .cancellable(async {
            tokio::select! {
                result = state.voice_models.download(model, |report| {
                    // Losing a progress report changes nothing.
                    let _ = progress.send(report);
                }) => result.map_err(CommandError::from),
                _ = cancelled => Err(CommandError::new(ErrorCode::Cancelled, "download cancelled")),
            }
        })
        .await
}

/// Stops the download, if one is running.
#[tauri::command]
pub(super) async fn cancel_voice_download(state: State<'_, AppState>) -> CommandResult<()> {
    drop(lock(&state.voice_download).take());
    Ok(())
}

/// Ends any dictation and removes a speech model. Refused while a download is
/// running, since the models share a file.
#[tauri::command]
pub(super) async fn delete_voice_model(
    state: State<'_, AppState>,
    model: DictationModel,
) -> CommandResult<()> {
    if lock(&state.voice_download)
        .as_ref()
        .is_some_and(|cancel| !cancel.is_closed())
    {
        return Err(CommandError::new(ErrorCode::Busy, "a model is downloading"));
    }
    drop(lock(&state.dictation).take());
    Ok(state.voice_models.delete(model).await?)
}

/// Starts dictating with the saved model and language, replacing any dictation in progress.
#[tauri::command]
pub(super) async fn start_dictation(
    state: State<'_, AppState>,
    events: Channel<DictationEvent>,
) -> CommandResult<()> {
    drop(lock(&state.dictation).take());
    let settings = state.storage.settings().await?;
    let models = state.voice_models.clone();
    // Opening the microphone blocks, and may wait for the system to ask the user.
    let dictation = tauri::async_runtime::spawn_blocking(move || {
        Dictation::start(
            &models,
            settings.dictation_model,
            settings.dictation_language,
            move |event| {
                let _ = events.send(event);
            },
        )
    })
    .await
    .map_err(CommandError::other)??;
    *lock(&state.dictation) = Some(dictation);
    Ok(())
}

/// Closes the microphone. What was said is still delivered, then `finished`.
#[tauri::command]
pub(super) async fn stop_dictation(state: State<'_, AppState>) -> CommandResult<()> {
    if let Some(dictation) = lock(&state.dictation).as_ref() {
        dictation.stop();
    }
    Ok(())
}
