//! SQLite persistence for room access, checkpoints, and committed update batches.

use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::Arc,
};

use loro::{EncodedBlobMode, LoroDoc};
use rusqlite::OpenFlags;
use tokio::sync::Mutex;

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
    path: PathBuf,
    writer: Arc<Mutex<Connection>>,
    access: Arc<Mutex<Connection>>,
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
        let writer = open(&canonical)?;
        let mode: String = writer
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .map_err(|error| format!("Could not enable room database WAL: {error}"))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(format!(
                "Room database requires WAL mode, SQLite selected {mode}"
            ));
        }
        writer
            .pragma_update(None, "synchronous", "FULL")
            .map_err(|error| error.to_string())?;
        let access = open_reader(&canonical)?;
        Ok(Self(Arc::new(DatabaseFile {
            path: canonical,
            writer: Arc::new(Mutex::new(writer)),
            access: Arc::new(Mutex::new(access)),
            _lease: lease,
        })))
    }

    pub(crate) async fn run<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        self.with_connection(&self.0.writer, operation).await
    }

    pub(crate) async fn access(&self, room: String) -> Result<Option<RoomRow>, String> {
        self.with_connection(&self.0.access, move |conn| load_room(conn, &room))
            .await
    }

    /// The caller runs recovery on a blocking worker, with its own WAL read view.
    pub(crate) fn restore_room(&self, room: &str) -> Result<(LoroDoc, bool), String> {
        restore(&open_reader(&self.0.path)?, room)
    }

    async fn with_connection<T: Send + 'static>(
        &self,
        connection: &Arc<Mutex<Connection>>,
        operation: impl FnOnce(&mut Connection) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        // Waiting for SQLite should not consume a blocking worker. The lease
        // stays with the running operation even if its async caller leaves.
        let connection = connection.clone().lock_owned().await;
        let file = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let _lease = file;
            let mut connection = connection;
            operation(&mut connection)
        })
        .await
        .map_err(|error| error.to_string())?
    }
}

fn open_reader(path: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| format!("Could not open a room database reader: {error}"))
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
    let recovered = replay(&read, room)?;
    read.commit().map_err(|error| error.to_string())?;
    Ok(recovered)
}

fn replay(read: &Connection, room: &str) -> Result<(LoroDoc, bool), String> {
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
    Ok((doc, journal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wal_recovery_keeps_its_view_while_rooms_write() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("e6relay-wal-{}.db", uuid::Uuid::new_v4()));
        let mut legacy = open(&path)?;
        insert_room(&legacy, "recovering", "write", "view")?;
        insert_room(&legacy, "other", "other-write", "other-view")?;

        let author = LoroDoc::new();
        author.get_map("board").insert("before", 1)?;
        let initial = author.export(loro::ExportMode::Snapshot)?;
        checkpoint(&mut legacy, "recovering", &initial)?;
        let checkpoint_version = author.oplog_vv();
        author.get_map("board").insert("journaled", 2)?;
        append(
            &legacy,
            "recovering",
            &author.export(loro::ExportMode::updates(&checkpoint_version))?,
        )?;

        drop(legacy);
        let relay = Database::claim(&path)?;
        let mut writer = Connection::open(&path)?;
        writer.busy_timeout(std::time::Duration::ZERO)?;
        let journal_mode: String = writer.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
        assert_eq!(journal_mode, "wal");

        let reader = open_reader(&path)?;
        let view = reader.unchecked_transaction()?;
        let captured: Vec<u8> = view.query_row(
            "SELECT snapshot FROM rooms WHERE id = 'recovering'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(captured, initial);

        // A later checkpoint prunes the rows this reader still needs, while another
        // room writes and a new edit arrives in the room being replayed.
        checkpoint(
            &mut writer,
            "recovering",
            &author.export(loro::ExportMode::Snapshot)?,
        )?;
        let end = author.oplog_vv();
        author.get_map("board").insert("later", 3)?;
        append(
            &writer,
            "recovering",
            &author.export(loro::ExportMode::updates(&end))?,
        )?;
        let other = LoroDoc::new();
        other.get_map("board").insert("independent", true)?;
        append(
            &writer,
            "other",
            &other.export(loro::ExportMode::all_updates())?,
        )?;

        let (pinned, journal) = replay(&view, "recovering")?;
        assert!(journal);
        assert!(pinned.get_map("board").get("before").is_some());
        assert!(pinned.get_map("board").get("journaled").is_some());
        assert!(pinned.get_map("board").get("later").is_none());
        view.commit()?;
        let (latest, _) = relay.restore_room("recovering")?;
        assert_eq!(latest.get_deep_value(), author.get_deep_value());
        let (other_room, _) = relay.restore_room("other")?;
        assert_eq!(other_room.get_deep_value(), other.get_deep_value());

        {
            let relay_writer = relay.0.writer.try_lock()?;
            let sync: i64 = relay_writer.query_row("PRAGMA synchronous", [], |row| row.get(0))?;
            assert_eq!(sync, 2, "relay commits use synchronous FULL");
        }
        drop(reader);
        drop(writer);
        drop(relay);
        fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn credential_reads_run_even_while_a_write_waits_for_sqlite()
    -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("e6relay-access-{}.db", uuid::Uuid::new_v4()));
        let relay = Database::claim(&path)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .max_blocking_threads(1)
            .build()?;
        runtime.block_on(async {
            let writer = relay.0.writer.lock().await;
            insert_room(&writer, "active", "write", "view")?;
            let waiting = relay.run(|conn| insert_room(conn, "waiting", "write-two", "view-two"));
            tokio::pin!(waiting);
            assert!(futures_util::poll!(&mut waiting).is_pending());

            let access = tokio::time::timeout(
                std::time::Duration::from_secs(2),
                relay.access("active".into()),
            )
            .await;
            drop(writer);
            assert_eq!(access??.ok_or("Missing room")?.token, "write");
            waiting.await?;
            Ok::<(), Box<dyn std::error::Error>>(())
        })?;
        drop(relay);
        fs::remove_file(path)?;
        Ok(())
    }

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
