//! SQLite behind a small, non-generic API. Every other crate goes through
//! this one, so in dynamic builds SQLite lives only in this library
//! (`splice_db.dll` / `libsplice_db.so`) and no SQLite symbol has to cross
//! a library boundary.

#[cfg(feature = "dynamic")]
use splice_deps as _;

use std::path::Path;
use std::time::Duration;

/// A column value (Splice stores integers and text only).
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Text(String),
}

impl Value {
    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }
}

impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Int(v)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Int(v as i64)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::Text(v.to_string())
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::Text(v)
    }
}

/// An SQLite error, as text.
#[derive(Debug, Clone)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}

fn err(e: rusqlite::Error) -> Error {
    Error(e.to_string())
}

impl rusqlite::ToSql for Value {
    fn to_sql(&self, a: rusqlite::types::Assign) -> rusqlite::Result<()> {
        use rusqlite::types::ValueRef;
        match self {
            Value::Null => ValueRef::Null.to_sql(a),
            Value::Int(i) => ValueRef::Integer(*i).to_sql(a),
            Value::Text(s) => ValueRef::Text(s.as_bytes()).to_sql(a),
        }
    }
}

fn from_ref(v: rusqlite::types::ValueRef<'_>) -> Value {
    use rusqlite::types::ValueRef;
    match v {
        ValueRef::Integer(i) => Value::Int(i),
        ValueRef::Text(t) => Value::Text(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Real(r) => Value::Int(r as i64),
        ValueRef::Null | ValueRef::Blob(_) => Value::Null,
    }
}

/// One open database file.
pub struct Db {
    conn: rusqlite::Connection,
}

impl Db {
    /// Opens (or creates) the database at `path`.
    pub fn open(path: &Path) -> Result<Self, Error> {
        rusqlite::Connection::open(path).map(|conn| Self { conn }).map_err(err)
    }

    /// Waits up to `t` for a lock held by another process.
    pub fn busy_timeout(&self, t: Duration) -> Result<(), Error> {
        self.conn.busy_timeout(t).map_err(err)
    }

    /// Runs one or more statements without parameters.
    pub fn batch(&self, sql: &str) -> Result<(), Error> {
        self.conn.execute_batch(sql).map_err(err)
    }

    /// Runs one statement; returns the number of changed rows.
    pub fn execute(&self, sql: &str, params: &[Value]) -> Result<usize, Error> {
        self.conn.execute(sql, rusqlite::params_from_iter(params.iter())).map_err(err)
    }

    /// Runs a query and returns all rows.
    pub fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>, Error> {
        let mut stmt = self.conn.prepare(sql).map_err(err)?;
        let n = stmt.column_count();
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params.iter()), |r| (0..n).map(|i| r.get_ref(i).map(from_ref)).collect())
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }

    /// The first row of a query, if any.
    pub fn query_row(&self, sql: &str, params: &[Value]) -> Result<Option<Vec<Value>>, Error> {
        Ok(self.query(sql, params)?.into_iter().next())
    }

    /// Runs `f` in a transaction: committed if it returns `Ok`, else rolled back.
    pub fn transaction<T>(&self, f: impl FnOnce(&Db) -> Result<T, Error>) -> Result<T, Error> {
        self.batch("BEGIN")?;
        match f(self) {
            Ok(v) => self.batch("COMMIT").map(|_| v),
            Err(e) => {
                let _ = self.batch("ROLLBACK");
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_rollback() {
        let p = std::env::temp_dir().join(format!("splice-db-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let db = Db::open(&p).unwrap();
        db.batch("CREATE TABLE t (a INTEGER, b TEXT)").unwrap();
        db.execute("INSERT INTO t VALUES (?1, ?2)", &[1.into(), "x".into()]).unwrap();
        let r = db.transaction(|d| {
            d.execute("INSERT INTO t VALUES (2, 'y')", &[])?;
            Err::<(), _>(Error("stop".into()))
        });
        assert!(r.is_err());
        let rows = db.query("SELECT a, b FROM t", &[]).unwrap();
        assert_eq!(rows, vec![vec![Value::Int(1), Value::Text("x".into())]]);
        assert_eq!(db.query_row("PRAGMA user_version", &[]).unwrap().unwrap()[0].int(), Some(0));
        drop(db);
        let _ = std::fs::remove_file(&p);
    }
}
