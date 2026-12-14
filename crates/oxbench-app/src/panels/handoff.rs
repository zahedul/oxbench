//! Work passed from one tool to another. A tool only sees its own `ui`, so requests wait in
//! the egui context until the receiving tool, or the app, takes them.

use eframe::egui;

use crate::panels::registry::ToolId;

const CLIPS_FOR_VAULT: &str = "handoff_clips_for_vault";
const MOVED_CLIPS: &str = "handoff_moved_clips";
const TOOL_REQUESTS: &str = "handoff_tool_requests";

/// A saved clip on its way to the Vault as a secure note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipForVault {
    pub clip_id: String,
    pub label: String,
    pub text: String,
}

/// Hands the clip to the Vault and asks the app to open it.
pub fn send_clip_to_vault(ctx: &egui::Context, clip: ClipForVault) {
    push(ctx, CLIPS_FOR_VAULT, clip);
    push(ctx, TOOL_REQUESTS, ToolId::Vault);
    ctx.request_repaint();
}

pub fn take_clips_for_vault(ctx: &egui::Context) -> Vec<ClipForVault> {
    take(ctx, CLIPS_FOR_VAULT)
}

/// Tells Saved Clips that the vault saved this clip, so the clip can be deleted.
pub fn report_clip_moved(ctx: &egui::Context, clip_id: String) {
    push(ctx, MOVED_CLIPS, clip_id);
    ctx.request_repaint();
}

pub fn take_moved_clips(ctx: &egui::Context) -> Vec<String> {
    take(ctx, MOVED_CLIPS)
}

pub fn take_tool_requests(ctx: &egui::Context) -> Vec<ToolId> {
    take(ctx, TOOL_REQUESTS)
}

fn push<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, queue: &str, item: T) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<T>>(egui::Id::unique(queue))
            .push(item);
    });
}

fn take<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, queue: &str) -> Vec<T> {
    ctx.data_mut(|data| {
        data.remove_temp::<Vec<T>>(egui::Id::unique(queue))
            .unwrap_or_default()
    })
}
