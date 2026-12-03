use std::{fmt::Display, sync::LazyLock};

use ratatui::layout::{Constraint, Layout, Rect};

use crate::layout::{Action, CommandKind, CopyKind, main_view::TabId};

pub mod find_dialog;
pub mod message_dialog;

#[derive(Clone)]
pub struct TabDialogEntry {
    pub tab_id: TabId,
    pub name: String,
}

impl Display for TabDialogEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name.as_str())
    }
}

pub static COPY_DIALOG_ENTRIES: LazyLock<Vec<CopyDialogEntry>> = LazyLock::new(|| {
    vec![
        CopyDialogEntry::new(String::from("Filter Query"), CopyKind::FilterQuery),
        CopyDialogEntry::new(String::from("Update Query"), CopyKind::UpdateQuery),
        CopyDialogEntry::new(String::from("Results as CSV"), CopyKind::ResultAsCsv),
        CopyDialogEntry::new(String::from("Results as Query"), CopyKind::ResultAsQuery),
    ]
});

#[derive(Clone)]
pub struct CopyDialogEntry {
    pub name: String,
    pub choice: CopyKind,
}

impl CopyDialogEntry {
    pub fn new(name: String, choice: CopyKind) -> Self {
        Self { name, choice }
    }
}

impl Display for CopyDialogEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name.as_str())
    }
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let [_, v, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(h),
        Constraint::Fill(1),
    ])
    .areas(area);

    let [_, c, _] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(w),
        Constraint::Fill(1),
    ])
    .areas(v);

    c
}

fn build_dialog_action(action: &CommandKind) -> Option<Action> {
    match action {
        CommandKind::Submit => Some(Action::SubmitDialog),
        CommandKind::CloseDialog => Some(Action::CloseDialog),
        _ => None,
    }
}
