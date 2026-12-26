pub struct ConnectionEntry {
    pub name: String,
    pub details: ConnectionDetails,
}

pub enum ConnectionDetails {
    Sqlite(SqliteConnectionDetails),
    Postgres(GenericSqlConnectionDetails),
    SqlServer(GenericSqlConnectionDetails),
}

pub struct SqliteConnectionDetails {
    pub url: String,
}

pub struct GenericSqlConnectionDetails {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
}

impl ConnectionEntry {
    pub fn new(name: String, details: ConnectionDetails) -> Self {
        Self { name, details }
    }
}
