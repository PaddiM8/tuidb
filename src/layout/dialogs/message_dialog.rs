use crossterm::event::KeyEvent;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Clear, Paragraph, Wrap},
};

use crate::{
    keymap::Keymap,
    layout::{
        Action, Command, CommandKind, CopyKind, components::Component, dialogs::build_dialog_action,
    },
    theme::Theme,
};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum MessageKind {
    Info,
    Warning,
    Error,
}

pub struct MessageDialog {
    keymap: Keymap,
    message: Option<String>,
}

impl MessageDialog {
    pub fn new(keymap: Keymap) -> Self {
        Self {
            keymap: keymap,
            message: None,
        }
    }

    pub fn render(
        &mut self,
        frame: &mut Frame,
        theme: &Theme,
        area: Rect,
        block: Block,
        title: &str,
        message: &str,
        kind: MessageKind,
    ) {
        self.message = Some(message.to_string());

        let area = super::centered(area, area.width.min(40), area.height.min(5));
        frame.render_widget(
            Block::new().style(Style::default().add_modifier(Modifier::DIM)),
            frame.area(),
        );

        frame.render_widget(Clear, area);

        let color = match kind {
            MessageKind::Info => theme.blue,
            MessageKind::Warning => theme.yellow,
            MessageKind::Error => theme.red,
        };

        let block = block.title::<&str>(title).border_style(color);

        let inner = block.inner(area);
        frame.render_widget(block, area);

        let button_text = "OK";
        let [message_area, bottom_area] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
        let [_, button_area] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(button_text.len() as u16 + 2),
        ])
        .areas(bottom_area);

        let message = Paragraph::new(message).wrap(Wrap { trim: false });
        frame.render_widget(message, message_area);

        let button = Paragraph::new(format!(" {} ", button_text)).style(Style::new().bg(color));
        frame.render_widget(button, button_area);
    }
}

impl Component for MessageDialog {
    type Output = Action;

    fn handle_key(&mut self, event: KeyEvent) -> Vec<Action> {
        self.keymap
            .resolve_event(event)
            .into_iter()
            .map(|c| self.handle_command(c))
            .flatten()
            .collect()
    }

    fn handle_command(&mut self, command: Command) -> Vec<Action> {
        let base_action = build_dialog_action(&command.kind);
        if let Some(base_action) = base_action {
            return vec![base_action];
        }

        match command.kind {
            CommandKind::Copy => {
                return vec![Action::Copy(CopyKind::Value(
                    self.message.clone().unwrap_or(String::new()),
                ))];
            }
            CommandKind::Submit | CommandKind::CloseDialog => {
                return vec![Action::CloseDialog];
            }
            _ => return Vec::new(),
        };
    }
}
