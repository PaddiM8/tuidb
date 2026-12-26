use std::collections::{HashMap, HashSet};

use crossterm::event::{KeyCode, KeyEvent};
use edtui::{EditorEventHandler, EditorMode, EditorState, EditorTheme, EditorView};
use ratatui::{
    Frame,
    layout::{Constraint, Offset, Rect, Size},
    style::Stylize,
    text::Text,
    widgets::{Block, Clear, Paragraph, Wrap},
};
use ratatui_table::{Cell, Row, Table, TableState};

use crate::{
    database::{GridCell, QuerySorting, QueryStatus, RowDeletion, RowInsertion, RowUpdate},
    keymap::Keymap,
    layout::{
        Action, Command, CommandKind, CopyKind, DbResult, Mode,
        components::{Component, build_edtui_key_handler},
        dialogs::message_dialog::MessageKind,
    },
    theme::Theme,
};

pub struct DataGrid {
    header: Vec<String>,
    rows: Vec<Vec<GridCell>>,
    primary_key: Option<Vec<String>>,
    is_editable: bool,
    edited_cells: HashMap<(i32, i32), GridCell>,
    inserted_rows: HashSet<usize>,
    deleted_rows: HashSet<usize>,
    state: TableState,
    input: Option<EditorState>,
    input_events: EditorEventHandler,
    status: Option<QueryStatus>,
    keymap: Keymap,
    sorting: Option<QuerySorting>,
    visible_column_count: usize,
    total_column_count: usize,
    row_count: usize,
    horizontal_scroll: usize,
    rendered_width: u16,
    rendered_height: u16,
    selected_column_name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DataGridSelection {
    pub row: usize,
    pub column: usize,
    pub vertical_scroll: usize,
    pub horizontal_scroll: usize,
}

#[derive(Debug)]
pub struct DataGridChanges {
    pub updates: Vec<RowUpdate>,
    pub insertion_columns: Vec<String>,
    pub insertions: Vec<RowInsertion>,
    pub deletions: Vec<RowDeletion>,
}

impl Default for DataGridChanges {
    fn default() -> Self {
        DataGridChanges {
            updates: Vec::new(),
            insertion_columns: Vec::new(),
            insertions: Vec::new(),
            deletions: Vec::new(),
        }
    }
}

impl DataGrid {
    pub fn new(keymap: Keymap, is_editable: bool) -> Self {
        let key_handler = build_edtui_key_handler();
        let event_handler = EditorEventHandler::new(key_handler);

        Self {
            header: Vec::new(),
            rows: Vec::new(),
            primary_key: None,
            is_editable: is_editable,
            edited_cells: HashMap::new(),
            inserted_rows: HashSet::new(),
            deleted_rows: HashSet::new(),
            state: TableState::default(),
            input: None,
            input_events: event_handler,
            status: None,
            keymap: keymap,
            sorting: None,
            visible_column_count: 0,
            total_column_count: 0,
            row_count: 0,
            horizontal_scroll: 0,
            rendered_width: 0,
            rendered_height: 0,
            selected_column_name: None,
        }
    }

    pub fn header(&self) -> &Vec<String> {
        &self.header
    }

    pub fn changes(&self) -> Result<DataGridChanges, String> {
        // Updates
        let mut edited_by_row: HashMap<i32, Vec<(i32, GridCell)>> = HashMap::new();
        for (position, edited_cell) in &self.edited_cells {
            edited_by_row
                .entry(position.0)
                .or_default()
                .push((position.1, edited_cell.clone()));
        }

        let Some(primary_key) = &self.primary_key else {
            return Err(String::from("Cannot update a table with no primary key."));
        };

        let primary_key_indices: Vec<usize> = primary_key
            .iter()
            .filter_map(|name| {
                self.header
                    .iter()
                    .position(|s| s == name)
                    .map(|i| i as usize)
            })
            .collect();
        let mut updates = Vec::new();
        for (row_index, items) in edited_by_row {
            let update = RowUpdate {
                column_values: items
                    .iter()
                    .filter_map(|item| {
                        self.header
                            .get(item.0 as usize)
                            .map(|column_name| (column_name.clone(), item.1.clone()))
                    })
                    .collect(),
                primary_key: primary_key_indices
                    .iter()
                    .map(|i| {
                        (
                            primary_key[*i].clone(),
                            self.rows[row_index as usize][*i].clone(),
                        )
                    })
                    .collect(),
            };

            updates.push(update);
        }

        // Insertions
        let insertions = self
            .inserted_rows
            .iter()
            .filter_map(|i| self.rows.get(*i).cloned())
            .map(|row| RowInsertion { values: row })
            .collect();

        // Deletions
        let mut deletions = Vec::new();
        for row_index in &self.deleted_rows {
            let deletion = RowDeletion {
                primary_key: primary_key_indices
                    .iter()
                    .map(|i| {
                        (
                            primary_key[*i].clone(),
                            self.rows[*row_index as usize][*i].clone(),
                        )
                    })
                    .collect(),
            };

            deletions.push(deletion);
        }

        Ok(DataGridChanges {
            updates,
            insertion_columns: self.header.clone(),
            insertions,
            deletions,
        })
    }

    pub fn clear_changes(&mut self) {
        self.edited_cells.clear();
        self.inserted_rows.clear();
        self.deleted_rows.clear();
    }

    pub fn set_content(
        &mut self,
        header: Vec<String>,
        rows: Vec<Vec<GridCell>>,
        primary_key: DbResult<Vec<String>>,
    ) {
        self.header = header;
        self.rows = rows;
        self.clear_changes();

        match primary_key {
            DbResult::NewData(primary_key) => self.primary_key = Some(primary_key),
            DbResult::KeepExistingData => (),
            DbResult::NoData => self.primary_key = None,
        };
    }

    pub fn selected(&self) -> Option<DataGridSelection> {
        if let Some(y) = self.state.selected() {
            Some(DataGridSelection {
                row: y,
                column: self.state.selected_column().unwrap_or(0),
                vertical_scroll: self.state.offset(),
                horizontal_scroll: self.horizontal_scroll,
            })
        } else {
            None
        }
    }

    pub fn select(&mut self, position: DataGridSelection) {
        self.state.select(Some(position.row));
        self.state.select_column(Some(position.column));
        *self.state.offset_mut() = position.vertical_scroll;
        self.horizontal_scroll = position.horizontal_scroll;
    }

    pub fn clear_selection(&mut self) {
        self.horizontal_scroll = 0;
        self.state.select(None);
        self.state.select_column(None);
    }

    pub fn select_column(&mut self, index: usize) {
        self.state.select_column(Some(index));
    }

    pub fn change_count(&self) -> usize {
        self.edited_cells.len() + self.inserted_rows.len() + self.deleted_rows.len()
    }

    pub fn mode(&self) -> Mode {
        match self.input.as_ref().map(|editor| editor.mode) {
            Some(EditorMode::Normal) => Mode::Normal,
            Some(EditorMode::Insert) => Mode::Insert,
            Some(EditorMode::Search) => Mode::Search,
            Some(EditorMode::Visual) => Mode::Visual,
            None => Mode::Normal,
        }
    }

    pub fn render(&mut self, frame: &mut Frame, theme: &Theme, area: Rect, block: Block) {
        self.rendered_width = block.inner(area).width;
        self.rendered_height = block.inner(area).height;
        self.total_column_count = self.header.len();
        self.row_count = self.rows.len();

        match &self.status {
            Some(QueryStatus::ConnectionError(message) | QueryStatus::QueryError(message)) => {
                let paragraph = Paragraph::new(message.as_str())
                    .fg(theme.red)
                    .wrap(Wrap { trim: true })
                    .block(block);
                frame.render_widget(paragraph, area);

                return;
            }
            Some(QueryStatus::Loading) => {
                let paragraph = Paragraph::new("Loading...")
                    .fg(theme.dark_gray)
                    .wrap(Wrap { trim: true })
                    .block(block);
                frame.render_widget(paragraph, area);

                return;
            }
            None => (),
        }

        const COLUMN_WIDTH: u16 = 20;
        let inner_width = block.inner(area).width;
        let mut columns_to_show = inner_width / (COLUMN_WIDTH + 1);
        let mut edge_column_width = inner_width % (COLUMN_WIDTH + 1);

        if edge_column_width > 1 {
            columns_to_show += 1;
        }

        if columns_to_show as usize > self.header.len() {
            columns_to_show = self.header.len() as u16;
            edge_column_width = COLUMN_WIDTH;
        }

        // If the areas width as increased, scroll to the left to show more columns if relevant
        if self.header.len().saturating_sub(self.horizontal_scroll) < columns_to_show as usize {
            self.horizontal_scroll = self.header.len().saturating_sub(columns_to_show as usize);
        }

        self.visible_column_count = columns_to_show as usize;
        if self.header.len().saturating_sub(self.horizontal_scroll) < columns_to_show as usize {
            self.visible_column_count = self.header.len().saturating_sub(self.horizontal_scroll);
            edge_column_width = COLUMN_WIDTH;
        }

        let mut widths = vec![COLUMN_WIDTH; self.visible_column_count];

        // If the leftover space is not visible, remove the column meant for it.
        // If the last visible column is selected, truncate the first column.
        // Otherwise, truncate the last column.
        let mut right_align_first_column = false;
        if edge_column_width <= 1 {
            self.visible_column_count = self.visible_column_count.saturating_sub(1);
            widths.pop();
        } else if let Some(selected_column) = self.state.selected_column()
            && selected_column == self.visible_column_count.saturating_sub(1)
        {
            if widths.len() > 0 {
                widths[0] = edge_column_width;
            }

            right_align_first_column = true;
        } else if self.visible_column_count > 0 {
            widths[self.visible_column_count - 1] = edge_column_width;
        }

        let header_cells = self
            .header
            .iter()
            .skip(self.horizontal_scroll)
            .take(self.visible_column_count)
            .enumerate()
            .map(|(i, c)| {
                let is_primary_key = self
                    .primary_key
                    .as_ref()
                    .map_or(false, |primary_key| primary_key.iter().any(|x| x == c));
                build_header_cell(
                    c,
                    &self.sorting,
                    widths[i],
                    right_align_first_column && i == 0,
                    is_primary_key,
                )
            });
        let constraints = widths.iter().map(|w| Constraint::Length(*w));
        let inner_block = block.inner(area);
        let selected_cell = self.state.selected_cell();
        let table = Table::lazy_rows(self.rows.len(), constraints, |i| {
            build_row(
                &self.rows,
                selected_cell,
                &self.edited_cells,
                self.inserted_rows.contains(&i),
                self.deleted_rows.contains(&i),
                i,
                self.horizontal_scroll,
                self.visible_column_count,
                widths.as_slice(),
                right_align_first_column,
                theme,
            )
        })
        .header(Row::new(header_cells).bold())
        .block(block);
        frame.render_stateful_widget(table, area, &mut self.state);

        self.selected_column_name = self
            .header
            .get(self.horizontal_scroll + self.state.selected_column().unwrap_or(0))
            .cloned();

        // Render input field
        let Some(selected_cell) = self.state.selected_cell() else {
            return;
        };

        // Find the offset of the selected cell
        let offset_x = selected_cell.1;
        let offset_y = selected_cell.0.saturating_sub(self.state.offset());

        let mut x = 0;
        let y = offset_y + 1;
        for i in 0..offset_x {
            x += widths[i] + 1;
        }

        let input_area = inner_block
            .offset(Offset::new(x as i32, y as i32))
            .resize(Size::new(widths[offset_x], 1));

        if let Some(input) = &mut self.input {
            let theme = EditorTheme::default()
                .base(theme.item_editing)
                .hide_status_line();
            let view = EditorView::new(input).theme(theme).single_line(true);
            frame.render_widget(Clear, input_area);
            frame.render_widget(view, input_area);
        }
    }

    pub fn set_status(&mut self, status: Option<QueryStatus>) {
        self.status = status;
    }

    fn focus_left(&mut self) {
        if let Some(selected_column) = self.state.selected_column()
            && selected_column == 0
        {
            self.horizontal_scroll = self.horizontal_scroll.saturating_sub(1);
        } else {
            self.state.select_previous_column();
        }

        if self.state.selected().is_none() {
            self.state.select_next();
        }
    }

    fn focus_right(&mut self) {
        if let Some(selected_column) = self.state.selected_column()
            && selected_column == self.visible_column_count - 1
        {
            self.horizontal_scroll = (self.horizontal_scroll + 1)
                .min(self.total_column_count - self.visible_column_count);
        } else {
            self.state.select_next_column();
        }

        if self.state.selected().is_none() {
            self.state.select_next();
        }
    }

    fn insert_row(&mut self, index: usize, row: Vec<GridCell>) {
        self.rows.insert(index, row);

        let old_edited_cells = std::mem::take(&mut self.edited_cells);
        self.edited_cells = old_edited_cells
            .into_iter()
            .map(|(k, v)| {
                // For every row after the newly inserted one, increment the
                // row index by one
                let new_key = if k.0 as usize >= index {
                    (k.0 + 1, k.1)
                } else {
                    k
                };
                (new_key, v)
            })
            .collect();

        let old_inserted_rows = std::mem::take(&mut self.inserted_rows);
        self.inserted_rows = old_inserted_rows
            .into_iter()
            .map(|i| if i >= index { i + 1 } else { i })
            .collect();

        let old_deleted_rows = std::mem::take(&mut self.deleted_rows);
        self.deleted_rows = old_deleted_rows
            .into_iter()
            .map(|i| if i >= index { i + 1 } else { i })
            .collect();

        self.inserted_rows.insert(index);
    }

    fn delete_row(&mut self, index: usize) {
        self.rows.remove(index);
        self.inserted_rows.remove(&index);

        let old_edited_cells = std::mem::take(&mut self.edited_cells);
        self.edited_cells = old_edited_cells
            .into_iter()
            .map(|(k, v)| {
                // For every row after the newly inserted one, decrement the
                // row index by one
                let new_key = if k.0 as usize >= index {
                    (k.0.saturating_sub(1), k.1)
                } else {
                    k
                };
                (new_key, v)
            })
            .collect();

        let old_inserted_rows = std::mem::take(&mut self.inserted_rows);
        self.inserted_rows = old_inserted_rows
            .into_iter()
            .map(|i| if i >= index { i.saturating_sub(1) } else { i })
            .collect();

        let old_deleted_rows = std::mem::take(&mut self.deleted_rows);
        self.deleted_rows = old_deleted_rows
            .into_iter()
            .map(|i| if i >= index { i.saturating_sub(1) } else { i })
            .collect();
    }
}

impl Component for DataGrid {
    type Output = Action;

    fn handle_key(&mut self, event: KeyEvent) -> Vec<Action> {
        if self.input.is_some() {
            if event.code == KeyCode::Enter
                && let Some(input) = self.input.take()
                && let Some(selected_cell) = self.state.selected_cell()
            {
                let selected_row_index = selected_cell.0;
                let selected_column_index = selected_cell.1 + self.horizontal_scroll;
                let existing_cell = self
                    .rows
                    .get(selected_row_index)
                    .and_then(|row| row.get(selected_column_index));
                let new_value = &input.lines.to_string();

                // If the value is the same, don't mark it as edited
                let selection = (selected_row_index as i32, selected_column_index as i32);
                if existing_cell
                    .and_then(|c| c.text())
                    .map_or(false, |x| &x == new_value)
                {
                    self.edited_cells.remove(&selection);

                    return Vec::new();
                }

                let new_cell = existing_cell.map(|cell| cell.with_value(Some(&new_value)));
                match new_cell {
                    Some(Ok(new_cell)) => {
                        // If the row hasn't been applied to the database yet, update it in-place.
                        // Otherwise, add it to the "to be updated" list (edited_cells).
                        if self.inserted_rows.contains(&(selection.0 as usize)) {
                            self.rows[selection.0 as usize][selection.1 as usize] = new_cell;
                        } else {
                            self.edited_cells.insert(selection, new_cell);
                        }
                    }
                    // TODO: Handle Some(Err(_))
                    _ => (),
                }

                return Vec::new();
            }

            self.input
                .as_mut()
                .map(|input| self.input_events.on_key_event(event, input));

            return Vec::new();
        }

        self.keymap
            .resolve_event(event)
            .into_iter()
            .map(|c| self.handle_command(c))
            .flatten()
            .collect()
    }

    fn handle_command(&mut self, command: Command) -> Vec<Action> {
        let mut actions = Vec::new();
        match command.kind {
            CommandKind::Refresh => actions.push(Action::RefreshTable),
            CommandKind::EditCell => {
                if !self.is_editable {
                    return actions;
                }

                if let Some(selected_cell) = self.state.selected_cell() {
                    let mut selected_value = self
                        .rows
                        .get(selected_cell.0)
                        .and_then(|row| row.get(selected_cell.1 + self.horizontal_scroll))
                        .and_then(|cell| cell.text())
                        .unwrap_or(String::new());

                    if let Some(edited_cell) = self.edited_cells.get(&(
                        selected_cell.0 as i32,
                        (selected_cell.1 + self.horizontal_scroll) as i32,
                    )) {
                        selected_value = edited_cell.text().unwrap_or(String::new());
                    }

                    let mut editor_state = EditorState::new(selected_value.into());
                    editor_state.mode = edtui::EditorMode::Insert;
                    editor_state.execute(edtui::actions::MoveToEndOfLine());

                    self.input = Some(editor_state)
                }
            }
            CommandKind::NewRowAbove => {
                let Some(selected) = self.state.selected() else {
                    return Vec::new();
                };

                for _ in 0..command.multiplier {
                    let row = self.rows[selected]
                        .iter()
                        .map(|cell| cell.as_null())
                        .collect();

                    self.insert_row(selected, row);
                    self.state.select_previous();
                }
            }
            CommandKind::NewRowBelow => {
                let Some(selected) = self.state.selected() else {
                    return Vec::new();
                };

                for _ in 0..command.multiplier {
                    let row = self.rows[selected]
                        .iter()
                        .map(|cell| cell.as_null())
                        .collect();
                    self.insert_row(selected + 1, row);
                    self.state.select_next();
                }
            }
            CommandKind::DeleteRow => {
                for _ in 0..command.multiplier {
                    let Some(selected) = self.state.selected() else {
                        break;
                    };

                    // If the row has not yet been applied to the database, remove it immediately,
                    // otherwise add it to the "to be deleted" set
                    if self.inserted_rows.get(&selected).is_some() {
                        self.delete_row(selected);
                    } else {
                        self.deleted_rows.insert(selected);
                    }
                }
            }
            CommandKind::ApplyUpdates => match self.changes() {
                Ok(changes) => actions.push(Action::ApplyUpdates(changes)),
                Err(error) => {
                    return vec![Action::OpenMessageDialog(
                        String::from("Error"),
                        error,
                        MessageKind::Error,
                    )];
                }
            },
            CommandKind::Left => {
                for _ in 0..command.multiplier {
                    self.focus_left();
                }
            }
            CommandKind::Down => {
                for _ in 0..command.multiplier {
                    self.state.select_next();
                }

                if self.state.selected_column().is_none() {
                    self.state.select_next_column();
                }
            }
            CommandKind::Right => {
                for _ in 0..command.multiplier {
                    self.focus_right();
                }
            }
            CommandKind::Up => {
                for _ in 0..command.multiplier {
                    self.state.select_previous();
                }

                if self.state.selected_column().is_none() {
                    self.state.select_next_column();
                }
            }
            CommandKind::HalfPageDown => {
                for _ in 0..command.multiplier {
                    let offset =
                        self.state.selected().unwrap_or(0) as u16 + self.rendered_height / 2;
                    self.state
                        .select(Some((offset as usize).min(self.row_count)));
                }
            }
            CommandKind::HalfPageUp => {
                for _ in 0..command.multiplier {
                    let offset =
                        self.state.selected().unwrap_or(0) as i32 - self.rendered_height as i32 / 2;
                    self.state.select(Some(offset.max(0) as usize));
                }
            }
            CommandKind::PageTop => {
                self.state.select_first();
            }
            CommandKind::PageBottom => {
                self.state.select_last();
            }
            CommandKind::Copy => match &self.status {
                Some(QueryStatus::ConnectionError(message)) => {
                    actions.push(Action::Copy(CopyKind::Value(message.clone())));
                }
                Some(QueryStatus::QueryError(message)) => {
                    actions.push(Action::Copy(CopyKind::Value(message.clone())));
                }
                Some(QueryStatus::Loading) => (),
                None => (),
            },
            CommandKind::OpenCopyDialog => {
                actions.push(Action::OpenCopyDialog);
            }
            CommandKind::Sort => {
                let Some(column_to_sort) = &self.selected_column_name else {
                    return Vec::new();
                };

                match &self.sorting {
                    // Same column: Ascending -> Descending
                    // New column: Ascending -> Ascending
                    Some(QuerySorting::Ascending(currently_sorted)) => {
                        let new_sorting = if column_to_sort == currently_sorted {
                            QuerySorting::Descending(column_to_sort.to_string())
                        } else {
                            QuerySorting::Ascending(column_to_sort.to_string())
                        };

                        self.sorting = Some(new_sorting.clone());
                        actions.push(Action::Sort(Some(new_sorting)));
                    }
                    // Same column: Descending -> None
                    // New column: Descending -> Descending
                    Some(QuerySorting::Descending(currently_sorted)) => {
                        let new_sorting = if column_to_sort == currently_sorted {
                            None
                        } else {
                            Some(QuerySorting::Descending(column_to_sort.to_string()))
                        };

                        self.sorting = new_sorting.clone();
                        actions.push(Action::Sort(new_sorting));
                    }
                    // None -> Ascending
                    None => {
                        let new_sorting = QuerySorting::Ascending(column_to_sort.to_string());

                        self.sorting = Some(new_sorting.clone());
                        actions.push(Action::Sort(Some(new_sorting)));
                    }
                }
            }
            _ => return Vec::new(),
        }

        if actions.len() == 0 {
            return vec![Action::Handled];
        }

        actions
    }
}

fn build_row<'a>(
    items: &'a Vec<Vec<GridCell>>,
    selected_cell: Option<(usize, usize)>,
    edited_cells: &'a HashMap<(i32, i32), GridCell>,
    is_new: bool,
    is_deleted: bool,
    row_index: usize,
    horizontal_scroll: usize,
    column_count: usize,
    widths: &'a [u16],
    right_align_first_column: bool,
    theme: &Theme,
) -> Row<'a> {
    let selected_x = selected_cell.map(|pair| pair.1);
    let selected_y = selected_cell.map(|pair| pair.0);
    let is_row_selected = selected_y.map_or(false, |y| y == row_index);
    let cells = items[row_index]
        .iter()
        .skip(horizontal_scroll)
        .take(column_count)
        .enumerate()
        .map(|(column_index, c)| {
            let is_column_selected = selected_x.map_or(false, |x| x == column_index);

            let edited_cell = edited_cells.get(&(
                row_index as i32,
                column_index.saturating_add(horizontal_scroll) as i32,
            ));
            let is_edited = edited_cell.is_some();
            let cell = edited_cell.unwrap_or(c);

            let cell = build_cell(
                cell,
                widths[column_index],
                right_align_first_column && column_index == 0,
                is_column_selected,
                is_row_selected,
                is_edited,
                theme,
            );

            match (is_new, is_deleted) {
                (true, false) => match (is_column_selected, is_row_selected) {
                    (true, true) => cell.style(theme.item_new_selected),
                    (true, false) | (false, true) => cell.style(theme.item_new_selected_secondary),
                    (false, false) => cell.style(theme.item_new),
                },
                (false, true) => match (is_column_selected, is_row_selected) {
                    (true, true) => cell.style(theme.item_removed_selected),
                    (true, false) | (false, true) => {
                        cell.style(theme.item_removed_selected_secondary)
                    }
                    (false, false) => cell.style(theme.item_removed),
                },
                _ => cell,
            }
        });

    match (is_new, is_deleted) {
        (true, false) => match is_row_selected {
            true => Row::new(cells).style(theme.item_new_selected_secondary),
            false => Row::new(cells).style(theme.item_new),
        },
        (false, true) => match is_row_selected {
            true => Row::new(cells).style(theme.item_removed_selected_secondary),
            false => Row::new(cells).style(theme.item_removed),
        },
        _ => Row::new(cells),
    }
}

fn build_header_cell<'a>(
    name: &'a str,
    sorting: &Option<QuerySorting>,
    width: u16,
    is_cut_off_to_left: bool,
    is_primary_key: bool,
) -> Cell<'a> {
    let name = if is_primary_key {
        format!("{}*", name)
    } else {
        name.to_string()
    };

    let arrow = match sorting {
        Some(QuerySorting::Ascending(column_name)) if column_name == &name => " ▲",
        Some(QuerySorting::Descending(column_name)) if column_name == &name => " ▼",
        _ => return build_aligned_cell(&name, width, is_cut_off_to_left),
    };

    let width = width.saturating_sub(2) as usize;
    let name: String = name.chars().take(width).collect();
    let formatted = format!("{name:<width$}{arrow}");

    build_aligned_cell(&formatted, width as u16, is_cut_off_to_left)
}

fn build_cell<'a>(
    cell: &'a GridCell,
    width: u16,
    is_cut_off_to_left: bool,
    is_column_selected: bool,
    is_row_selected: bool,
    is_edited: bool,
    theme: &Theme,
) -> Cell<'a> {
    match cell {
        GridCell::Error(message) => {
            build_aligned_cell(message.as_str(), width, is_cut_off_to_left).fg(theme.red)
        }
        _ => {
            let built_cell = if let Some(text) = cell.text() {
                build_aligned_cell(text.as_str(), width, is_cut_off_to_left)
            } else {
                build_null_cell(width, is_cut_off_to_left, theme)
            };

            match (is_column_selected, is_row_selected) {
                (true, true) => {
                    if is_edited {
                        built_cell.style(theme.item_edited_selected)
                    } else {
                        built_cell.style(theme.item_selected)
                    }
                }
                (true, false) | (false, true) => {
                    if is_edited {
                        built_cell.style(theme.item_edited_selected_secondary)
                    } else {
                        built_cell.style(theme.item_selected_secondary)
                    }
                }
                (false, false) => {
                    if is_edited {
                        built_cell.style(theme.item_edited)
                    } else {
                        built_cell
                    }
                }
            }
        }
    }
}

fn build_null_cell<'a>(width: u16, is_cut_off_to_left: bool, theme: &Theme) -> Cell<'a> {
    build_aligned_cell("null", width, is_cut_off_to_left).fg(theme.gray)
}

fn build_aligned_cell(text: &str, width: u16, is_cut_off_to_left: bool) -> Cell<'static> {
    if is_cut_off_to_left {
        let text = format!("{text:<width$}", text = text, width = width as usize);
        Cell::from(Text::from(text).right_aligned())
    } else {
        Cell::from(text.to_string())
    }
}
