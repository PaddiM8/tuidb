#[derive(Clone)]
pub enum Action {
    Quit,
    OpenTable(String),
    RunQuery(String),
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
}
