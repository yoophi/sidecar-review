mod application;
mod domain;
mod feedback;
mod adapters {
    pub mod agent_cli;
    pub mod file_repo;
    pub mod mcp_http;
    pub mod tauri_ui;
}

use std::sync::Arc;

use tauri::Manager;

use adapters::{file_repo::FileRepo, mcp_http, tauri_ui};
use application::ReviewService;

const ADDR: &str = "127.0.0.1:7437";

// composition root: wires the adapters to the application
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // bind here so a busy port fails the launch loudly instead of leaving a dead MCP endpoint
            let listener = std::net::TcpListener::bind(ADDR)?;
            listener.set_nonblocking(true)?;
            let skill_path = app.path().resolve(
                "skills/sidecar-review/SKILL.md",
                tauri::path::BaseDirectory::Resource,
            )?;
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let service = Arc::new(ReviewService::new(
                Box::new(FileRepo::open(dir.join("documents.json"))?),
                Box::new(tauri_ui::TauriNotifier(app.handle().clone())),
            ));
            service.recover_cli().map_err(std::io::Error::other)?;
            app.manage(service.clone());
            tauri::async_runtime::spawn(adapters::agent_cli::watch(service.clone()));

            tauri::async_runtime::spawn(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                axum::serve(listener, mcp_http::router(service, skill_path))
                    .await
                    .unwrap();
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tauri_ui::documents,
            tauri_ui::bind_agent,
            tauri_ui::submit_feedback,
            tauri_ui::edit_feedback,
            tauri_ui::cancel_feedback
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
