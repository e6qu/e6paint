//! SQLite persistence for room access, checkpoints, and committed update batches.

use std::{
    fs::{self, File, OpenOptions},
    path::Path,
    sync::{Arc, Mutex},
};

use loro::{EncodedBlobMode, LoroDoc};

pub use rusqlite::Connection;

/// Opens (creating) the relay database and ensures the schema.
pub fn open(path: &Path) -> Result<Connection, String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let conn = Connection::open(path).map_err(|err| err.to_string())?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
        PRAGMA synchronous = FULL;
        CREATE TABLE IF NOT EXISTS rooms (
            id       TEXT PRIMARY KEY,
            token    TEXT NOT NULL,
            read_token TEXT,
            snapshot BLOB,
            updated_at INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS room_updates (
            sequence INTEGER PRIMARY KEY,
            room_id TEXT NOT NULL REFERENCES rooms(id),
            batch BLOB NOT NULL
        );
        CREATE INDEX IF NOT EXISTS room_updates_by_room ON room_updates(room_id, sequence);",
    )
    .map_err(|err| err.to_string())?;
    let has_view_token: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('rooms') WHERE name = 'read_token')",
            [],
            |row| row.get(0),
        )
        .map_err(|err| err.to_string())?;
    if !has_view_token {
        conn.execute_batch("ALTER TABLE rooms ADD COLUMN read_token TEXT;")
            .map_err(|err| format!("adding room view tokens failed: {err}"))?;
    }
    Ok(conn)
}

/// A stored room identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomRow {
    pub id: String,
    pub token: String,
    pub read_token: Option<String>,
}

pub fn insert_room(
    conn: &Connection,
    id: &str,
    token: &str,
    read_token: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO rooms (id, token, read_token, updated_at) VALUES (?1, ?2, ?3, unixepoch())",
        rusqlite::params![id, token, read_token],
    )
    .map_err(|err| err.to_string())?;
    Ok(())
}

pub fn load_room(conn: &Connection, id: &str) -> Result<Option<RoomRow>, String> {
    let mut statement = conn
        .prepare("SELECT id, token, read_token FROM rooms WHERE id = ?1")
        .map_err(|err| err.to_string())?;
    let mut rows = statement.query([id]).map_err(|err| err.to_string())?;
    match rows.next().map_err(|err| err.to_string())? {
        Some(row) => Ok(Some(RoomRow {
            id: row.get(0).map_err(|err| err.to_string())?,
            token: row.get(1).map_err(|err| err.to_string())?,
            read_token: row.get(2).map_err(|err| err.to_string())?,
        })),
        None => Ok(None),
    }
}

#[derive(Clone)]
pub(crate) struct Database(Arc<DatabaseFile>);

struct DatabaseFile {
    connection: Mutex<Connection>,
    _lease: File,
}

impl Database {
    pub(crate) fn claim(path: &Path) -> Result<Self, String> {
        let path = std::path::absolute(path).map_err(|error| error.to_string())?;
        let parent = path
            .parent()
            .ok_or("Room database needs a parent directory")?;
        let name = path.file_name().ok_or("Room database needs a file name")?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let canonical = match fs::canonicalize(&path) {
            Ok(canonical) => canonical,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => fs::canonicalize(parent)
                .map_err(|error| error.to_string())?
                .join(name),
            Err(error) => return Err(error.to_string()),
        };
        let mut lease_path = canonical.as_os_str().to_os_string();
        lease_path.push(".relay-lock");
        let lease = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lease_path)
            .map_err(|error| format!("Could not open room database lease: {error}"))?;
        lease
            .try_lock()
            .map_err(|error| format!("Could not exclusively claim room database: {error}"))?;
        Ok(Self(Arc::new(DatabaseFile {
            connection: Mutex::new(open(&canonical)?),
            _lease: lease,
        })))
    }

    pub(crate) async fn run<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let connection = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let mut connection = connection
                .connection
                .lock()
                .map_err(|_| "Room database mutex poisoned")?;
            operation(&mut connection)
        })
        .await
        .map_err(|error| error.to_string())?
    }
}

pub(crate) fn append(conn: &Connection, room: &str, batch: &[u8]) -> Result<(), String> {
    conn.execute(
        "INSERT INTO room_updates (room_id, batch) VALUES (?1, ?2)",
        rusqlite::params![room, batch],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub(crate) fn checkpoint(conn: &mut Connection, room: &str, snapshot: &[u8]) -> Result<(), String> {
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    let changed = transaction
        .execute(
            "UPDATE rooms SET snapshot = ?1, updated_at = unixepoch() WHERE id = ?2",
            rusqlite::params![snapshot, room],
        )
        .map_err(|error| error.to_string())?;
    if changed != 1 {
        return Err("Cannot checkpoint a missing room".into());
    }
    transaction
        .execute("DELETE FROM room_updates WHERE room_id = ?1", [room])
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

pub(crate) fn import_complete(doc: &LoroDoc, bytes: &[u8]) -> Result<bool, String> {
    let result = doc.import(bytes).map_err(|error| error.to_string())?;
    if result
        .pending
        .is_some_and(|ranges| ranges.iter().next().is_some())
    {
        return Err("Board update is missing causal dependencies".into());
    }
    Ok(result.success.iter().next().is_some())
}

pub(crate) fn restore(conn: &Connection, room: &str) -> Result<(LoroDoc, bool), String> {
    let read = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let snapshot: Option<Vec<u8>> = read
        .query_row("SELECT snapshot FROM rooms WHERE id = ?1", [room], |row| {
            row.get(0)
        })
        .map_err(|error| error.to_string())?;
    let doc = LoroDoc::new();
    if let Some(snapshot) = snapshot {
        let metadata = LoroDoc::decode_import_blob_meta(&snapshot, true)
            .map_err(|error| format!("Invalid room checkpoint: {error}"))?;
        if !matches!(
            metadata.mode,
            EncodedBlobMode::Snapshot | EncodedBlobMode::OutdatedSnapshot
        ) {
            return Err("Stored room checkpoint is not a full snapshot".into());
        }
        import_complete(&doc, &snapshot)?;
    }
    let mut statement = read
        .prepare("SELECT batch FROM room_updates WHERE room_id = ?1 ORDER BY sequence")
        .map_err(|error| error.to_string())?;
    let mut rows = statement.query([room]).map_err(|error| error.to_string())?;
    let mut journal = false;
    while let Some(row) = rows.next().map_err(|error| error.to_string())? {
        let batch: Vec<u8> = row.get(0).map_err(|error| error.to_string())?;
        import_complete(&doc, &batch)?;
        journal = true;
    }
    drop(rows);
    drop(statement);
    read.commit().map_err(|error| error.to_string())?;
    Ok((doc, journal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_requires_the_update_dependencies() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("e6relay-{}.db", uuid::Uuid::new_v4()));
        let conn = open(&path)?;
        insert_room(&conn, "room", "write", "view")?;
        let source = LoroDoc::new();
        source.get_map("board").insert("earlier", 1)?;
        source.commit();
        let base = source.oplog_vv();
        source.get_map("board").insert("later", 2)?;
        let delta = source.export(loro::ExportMode::updates(&base))?;
        append(&conn, "room", &delta)?;
        match restore(&conn, "room") {
            Err(error) => assert!(error.contains("missing causal dependencies"), "{error}"),
            Ok(_) => return Err("Missing history was accepted during room replay".into()),
        }
        drop(conn);
        fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn room_lifecycle_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "e6relay-test-{}-{}.db",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let legacy = Connection::open(&path)?;
        legacy.execute_batch(
            "CREATE TABLE rooms (id TEXT PRIMARY KEY, token TEXT NOT NULL, snapshot BLOB, updated_at INTEGER NOT NULL DEFAULT 0);
            INSERT INTO rooms (id, token) VALUES ('old', 'legacy');"
        )?;
        drop(legacy);
        let conn = open(&path)?;
        assert_eq!(
            load_room(&conn, "old")?
                .ok_or("lost legacy room")?
                .read_token,
            None
        );
        drop(conn);
        let conn = open(&path)?;
        insert_room(&conn, "room-1", "tok-1", "ro-tok-1")?;

        let row = load_room(&conn, "room-1")?.ok_or("room must exist")?;
        assert_eq!(row.token, "tok-1");
        assert_eq!(row.read_token.as_deref(), Some("ro-tok-1"));
        assert!(!restore(&conn, "room-1")?.1);
        assert!(load_room(&conn, "missing")?.is_none());

        let doc = LoroDoc::new();
        doc.get_map("board").insert("caption", "checkpointed")?;
        let batch = doc.export(loro::ExportMode::all_updates())?;
        append(&conn, "room-1", &batch)?;
        let (recovered, journal) = restore(&conn, "room-1")?;
        assert!(journal);
        assert_eq!(doc.get_deep_value(), recovered.get_deep_value());
        let mut conn = conn;
        conn.execute_batch(
            "CREATE TRIGGER reject_prune BEFORE DELETE ON room_updates
            BEGIN SELECT RAISE(ABORT, 'injected checkpoint failure'); END;",
        )?;
        let snapshot = doc.export(loro::ExportMode::Snapshot)?;
        assert!(checkpoint(&mut conn, "room-1", &snapshot).is_err());
        let old_snapshot: Option<Vec<u8>> = conn.query_row(
            "SELECT snapshot FROM rooms WHERE id = 'room-1'",
            [],
            |row| row.get(0),
        )?;
        assert!(old_snapshot.is_none());
        let (recovered, journal) = restore(&conn, "room-1")?;
        assert!(journal);
        assert_eq!(doc.get_deep_value(), recovered.get_deep_value());
        conn.execute_batch("DROP TRIGGER reject_prune;")?;
        checkpoint(
            &mut conn,
            "room-1",
            &doc.export(loro::ExportMode::Snapshot)?,
        )?;
        let (recovered, journal) = restore(&conn, "room-1")?;
        assert!(!journal);
        assert_eq!(doc.get_deep_value(), recovered.get_deep_value());
        drop(conn);
        std::fs::remove_file(&path)?;
        Ok(())
    }
}
