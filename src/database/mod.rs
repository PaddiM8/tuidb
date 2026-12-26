use crate::{
    config::BackendDetails, database::sqlite::SqliteConnection,
    layout::components::data_grid::DataGridChanges,
};

pub mod sqlite;

pub enum QueryStatus {
    Loading,
    ConnectionError(String),
    QueryError(String),
}

#[derive(Clone, Debug)]
pub struct QueryOptions {
    pub filter: Option<String>,
    pub sorting: Option<QuerySorting>,
}

#[derive(Clone, Debug)]
pub enum QuerySorting {
    Ascending(String),
    Descending(String),
}

#[derive(Debug, Clone)]
pub struct QueryResult {
    pub header: Vec<String>,
    pub rows: Vec<Vec<GridCell>>,
    pub row_count: usize,
}

impl QueryResult {
    pub fn new(header: Vec<String>, rows: Vec<Vec<GridCell>>, row_count: usize) -> Self {
        Self {
            header,
            rows,
            row_count,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RowUpdate {
    pub primary_key: Vec<(String, GridCell)>,
    pub column_values: Vec<(String, GridCell)>,
}

#[derive(Debug, Clone)]
pub struct RowInsertion {
    pub values: Vec<GridCell>,
}

#[derive(Debug, Clone)]
pub struct RowDeletion {
    pub primary_key: Vec<(String, GridCell)>,
}

#[derive(Debug, Clone)]
pub enum GridCell {
    Error(String),
    Any(Option<String>),
    String(Option<String>),
    Bool(Option<bool>),
    Integer(Option<i64>),
    Float(Option<f64>),
    BigNumber(Option<String>),
    Bytes(Option<Vec<u8>>),
}

impl GridCell {
    pub fn with_value(&self, value: Option<&str>) -> Result<GridCell, String> {
        match self {
            GridCell::Error(_) => Err(String::from("Cell is not editable.")),
            GridCell::Any(_) => Ok(GridCell::Any(value.map(|v| v.to_string()))),
            GridCell::String(_) => Ok(GridCell::Any(value.map(|v| v.to_string()))),
            GridCell::Bool(_) => {
                let Some(value) = value else {
                    return Ok(GridCell::Bool(None));
                };

                if let Ok(bool_value) = value.parse() {
                    Ok(GridCell::Bool(Some(bool_value)))
                } else if value == "0" {
                    Ok(GridCell::Bool(Some(false)))
                } else if value == "1" {
                    Ok(GridCell::Bool(Some(true)))
                } else {
                    Ok(GridCell::String(Some(value.to_string())))
                }
            }
            GridCell::Integer(_) => {
                let Some(value) = value else {
                    return Ok(GridCell::Integer(None));
                };

                if let Ok(int_value) = value.parse() {
                    Ok(GridCell::Integer(Some(int_value)))
                } else {
                    Ok(GridCell::String(Some(value.to_string())))
                }
            }
            GridCell::Float(_) => {
                let Some(value) = value else {
                    return Ok(GridCell::Float(None));
                };

                if let Ok(float_value) = value.parse() {
                    Ok(GridCell::Float(Some(float_value)))
                } else {
                    Ok(GridCell::String(Some(value.to_string())))
                }
            }
            GridCell::BigNumber(_) => {
                let Some(value) = value else {
                    return Ok(GridCell::Float(None));
                };

                let is_numeric = value
                    .chars()
                    .into_iter()
                    .all(|c| c.is_numeric() || c == '.' || c == ',' || c == ' ');
                if is_numeric {
                    Ok(GridCell::BigNumber(Some(value.to_string())))
                } else {
                    Ok(GridCell::String(Some(value.to_string())))
                }
            }
            GridCell::Bytes(_) => {
                let Some(value) = value else {
                    return Ok(GridCell::Bytes(None));
                };

                if !value.starts_with("0x") || value.len() % 2 != 0 {
                    return Ok(GridCell::String(Some(value.to_string())));
                }

                let result = (0..value.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&value[i..i + 2], 16))
                    .collect();

                if let Ok(bytes) = result {
                    Ok(GridCell::Bytes(Some(bytes)))
                } else {
                    Err(String::from("Could not parse hex."))
                }
            }
        }
    }

    pub fn text(&self) -> Option<String> {
        match &self {
            GridCell::Error(value) => Some(value.to_string()),
            GridCell::Any(value) => value.clone(),
            GridCell::String(value) => value.clone(),
            GridCell::Bool(value) => value.map(|v| v.to_string()),
            GridCell::Integer(value) => value.map(|v| v.to_string()),
            GridCell::Float(value) => value.map(|v| v.to_string()),
            GridCell::BigNumber(value) => value.clone(),
            GridCell::Bytes(bytes) => {
                let Some(bytes) = bytes else {
                    return None;
                };

                const MAX: usize = 64;
                let hex: String = bytes.iter().take(MAX).map(|b| format!("{b:02x}")).collect();

                if bytes.len() > MAX {
                    Some(format!("0x{}... ({} B)", hex, bytes.len()))
                } else {
                    Some(format!("0x{}", hex))
                }
            }
        }
    }

    pub fn as_null(&self) -> GridCell {
        match &self {
            GridCell::Error(_) => self.clone(),
            GridCell::Any(_) => GridCell::Any(None),
            GridCell::String(_) => GridCell::String(None),
            GridCell::Bool(_) => GridCell::Bool(None),
            GridCell::Integer(_) => GridCell::Integer(None),
            GridCell::Float(_) => GridCell::Float(None),
            GridCell::BigNumber(_) => GridCell::BigNumber(None),
            GridCell::Bytes(_) => GridCell::Bytes(None),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SchemaResult {
    pub rows: Vec<DatabaseSchemaRow>,
    pub primary_key: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct DatabaseSchemaRow {
    pub name: String,
    pub type_name: String,
    pub is_nullable: Option<bool>,
}

#[derive(Clone, Debug)]
pub enum DatabaseConnection {
    Sqlite(SqliteConnection),
}

impl DatabaseConnection {
    pub async fn connect(config: &BackendDetails) -> Result<Self, String> {
        match config {
            BackendDetails::Sqlite(c) => {
                let connection = SqliteConnection::connect(c.clone()).await?;

                Ok(DatabaseConnection::Sqlite(connection))
            }
            _ => todo!(),
        }
    }

    pub async fn query_raw(&self, query: &str) -> Result<QueryResult, String> {
        match self {
            DatabaseConnection::Sqlite(c) => c.query_raw(query).await,
        }
    }

    pub async fn query(
        &self,
        table_name: &str,
        options: &QueryOptions,
    ) -> Result<QueryResult, String> {
        match self {
            DatabaseConnection::Sqlite(c) => c.query(table_name, options).await,
        }
    }

    pub async fn update(&self, table_name: &str, changes: DataGridChanges) -> Result<(), String> {
        match self {
            DatabaseConnection::Sqlite(c) => c.update(table_name, changes).await,
        }
    }

    pub fn query_for_update(
        &self,
        table_name: &str,
        changes: DataGridChanges,
    ) -> Result<String, String> {
        match self {
            DatabaseConnection::Sqlite(c) => c.query_for_update(table_name, changes),
        }
    }

    pub async fn tables(&self) -> Result<Vec<String>, String> {
        match self {
            DatabaseConnection::Sqlite(c) => c.tables().await,
        }
    }

    pub async fn schema_for_table(&self, table_name: &str) -> Result<SchemaResult, String> {
        match self {
            DatabaseConnection::Sqlite(c) => c.schema_for_table(table_name).await,
        }
    }

    pub fn is_readonly(&self) -> bool {
        match self {
            DatabaseConnection::Sqlite(c) => c.is_readonly(),
        }
    }
}

pub trait Backend {
    async fn query_raw(&self, query: &str) -> Result<QueryResult, String>;

    async fn query(&self, table_name: &str, options: &QueryOptions) -> Result<QueryResult, String>;

    async fn tables(&self) -> Result<Vec<String>, String>;

    async fn update(&self, table_name: &str, changes: DataGridChanges) -> Result<(), String>;

    fn query_for_update(
        &self,
        table_name: &str,
        changes: DataGridChanges,
    ) -> Result<String, String>;

    async fn schema_for_table(&self, table_name: &str) -> Result<SchemaResult, String>;

    fn is_readonly(&self) -> bool;
}
