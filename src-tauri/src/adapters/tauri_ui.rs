use std::sync::Arc;

use tauri::{AppHandle, Emitter};

use crate::application::{DocumentNotifier, ReviewService};
use crate::domain::Document;

// outbound: push every change to the webview
pub struct TauriNotifier(pub AppHandle);

impl DocumentNotifier for TauriNotifier {
    fn changed(&self, docs: &[Document]) {
        let _ = self.0.emit("documents", docs);
    }
}

// inbound: the webview asks for the current state on load
#[tauri::command]
pub fn documents(service: tauri::State<Arc<ReviewService>>) -> Vec<Document> {
    service.documents()
}

#[tauri::command]
pub fn bind_agent(
    service: tauri::State<Arc<ReviewService>>,
    session: String,
    expected: crate::domain::Origin,
    origin: crate::domain::Origin,
) -> Result<(), String> {
    service.bind(&session, &expected, origin)
}

#[tauri::command]
pub fn submit_feedback(
    service: tauri::State<Arc<ReviewService>>,
    address: crate::domain::Address,
    cwd: String,
    id: String,
    text: String,
    file: Option<String>,
    delivery: crate::domain::Delivery,
) -> Result<(), String> {
    service.submit(&address, &cwd, &id, text, file, delivery)
}

#[tauri::command]
pub fn edit_feedback(
    service: tauri::State<Arc<ReviewService>>,
    session: String,
    id: String,
    expected: String,
    text: String,
) -> Result<(), String> {
    service.edit_queued(&session, &id, &expected, text)
}

#[tauri::command]
pub fn cancel_feedback(
    service: tauri::State<Arc<ReviewService>>,
    session: String,
    id: String,
) -> Result<(), String> {
    service.cancel(&session, &id)
}
