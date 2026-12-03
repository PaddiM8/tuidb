use crossterm::event::{KeyCode, KeyEvent};

use crate::{
    app::ConnectionKey,
    database::{
        DatabaseConnection, QueryResult, QuerySorting, RowDeletion, RowUpdate, SchemaResult,
    },
    layout::{
        components::data_grid::DataGridSelection, dialogs::message_dialog::MessageKind,
        main_view::TabId,
    },
};

pub mod components;
pub mod dialogs;
pub mod main_view;
pub mod start_view;

#[derive(
    Copy, Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    Visual,
    Search,
}

impl Mode {
    pub fn all() -> Vec<Self> {
        vec![Mode::Normal, Mode::Insert, Mode::Visual, Mode::Search]
    }
}

pub trait View {
    fn handle_key(&mut self, event: KeyEvent) -> Vec<Action>;

    fn handle_command(&mut self, command: Command) -> Vec<Action>;
}

#[derive(Clone, Debug)]
pub struct Command {
    pub kind: CommandKind,
    pub multiplier: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandKind {
    Unresolved(Vec<KeyEvent>),
    Nop,

    Copy,
    Refresh,

    // Global
    Quit,
    #[serde(skip)]
    WaitForNextKey(Box<CommandKind>),
    RawKey(KeyCode),

    // Main
    FocusQuery,
    RunQuery,
    NewTab,
    CloseCommandBar,

    // Editor
    NormalMode,

    // Navigation
    ToggleFullscreen,
    FocusLeft,
    FocusUp,
    FocusRight,
    FocusDown,
    Left,
    Up,
    Right,
    Down,
    Submit,
    HalfPageDown,
    HalfPageUp,
    PageTop,
    PageBottom,

    // Grid
    Sort,
    EditCell,
    DeleteRow,
    ApplyUpdates,

    // Dialogs
    CloseDialog,
    FindConnection,
    FindTab,
    FindTable,
    FindColumn,
    OpenCopyDialog,
}

#[derive(Clone, Debug)]
pub enum CopyKind {
    Value(String),
    FilterQuery,
    UpdateQuery,
    ResultAsCsv,
    ResultAsQuery,
}

#[derive(Clone, Debug)]
pub enum Action {
    Handled,

    // Global
    Quit,
    WaitForNextKey(CommandKind),
    HandleCommand(CommandKind),
    HandleCommandString(String),
    Copy(CopyKind),

    // Main
    CloseCommandBar,
    OpenTab(TabId),
    OpenConnection(String),
    OpenTable(String),
    SelectColumn(String),
    RefreshTable,
    RefreshTableList,

    // Grid
    Db(TabId, ConnectionKey, DbEvent),
    RunRawQuery(String),
    Filter(String),
    Sort(Option<QuerySorting>),
    ApplyUpdates(Vec<RowUpdate>, Vec<RowDeletion>),

    // Dialogs
    SubmitDialog,
    CloseDialog,
    OpenMessageDialog(String, String, MessageKind),
    OpenConnectionsDialog,
    OpenTabDialog,
    OpenTableDialog,
    OpenColumnDialog,
    OpenCopyDialog,
}

#[derive(Clone, Debug)]
pub enum DbResult<T> {
    NewData(T),
    KeepExistingData,
    NoData,
}

#[derive(Clone, Debug)]
pub enum DbEvent {
    Connected(DatabaseConnection),
    ConnectionFailed(String),
    Tables(Vec<String>),
    Queried(
        QueryResult,
        DbResult<SchemaResult>,
        Option<DataGridSelection>,
    ),
    QueryFailed(String),
    UpdateFailed(String),
    Updated,
}
