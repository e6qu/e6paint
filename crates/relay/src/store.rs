//! SQLite persistence for room access, checkpoints, and committed update batches.

use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::Arc,
};

use loro::{EncodedBlobMode, LoroDoc};
use rusqlite::OpenFlags;
use tokio::sync::Mutex;

use crate::access::Role;

mod maintenance;

pub use maintenance::{backup, restore_backup};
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
            admin_token TEXT,
            owner_token TEXT,
            owner_name TEXT,
            snapshot BLOB,
            checkpoint_sequence INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS room_updates (
            sequence INTEGER PRIMARY KEY,
            room_id TEXT NOT NULL REFERENCES rooms(id),
            batch BLOB NOT NULL
        );
        CREATE INDEX IF NOT EXISTS room_updates_by_room ON room_updates(room_id, sequence);
        CREATE TABLE IF NOT EXISTS account_activity (
            subject TEXT PRIMARY KEY NOT NULL,
            username TEXT,
            seen INTEGER NOT NULL,
            board_seen INTEGER
        );
        CREATE TABLE IF NOT EXISTS account_boards (
            subject TEXT PRIMARY KEY NOT NULL,
            snapshot BLOB NOT NULL,
            revision INTEGER NOT NULL CHECK (revision > 0)
        );",
    )
    .map_err(|err| err.to_string())?;
    for (column, migration) in [
        ("read_token", "ALTER TABLE rooms ADD COLUMN read_token TEXT"),
        (
            "admin_token",
            "ALTER TABLE rooms ADD COLUMN admin_token TEXT",
        ),
        (
            "owner_token",
            "ALTER TABLE rooms ADD COLUMN owner_token TEXT",
        ),
        ("owner_name", "ALTER TABLE rooms ADD COLUMN owner_name TEXT"),
        (
            "checkpoint_sequence",
            "ALTER TABLE rooms ADD COLUMN checkpoint_sequence INTEGER NOT NULL DEFAULT 0",
        ),
    ] {
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('rooms') WHERE name = ?1)",
                [column],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if !exists {
            conn.execute_batch(migration)
                .map_err(|error| format!("Could not add rooms.{column}: {error}"))?;
        }
    }
    conn.execute(
        "CREATE INDEX IF NOT EXISTS rooms_by_checkpoint ON rooms(checkpoint_sequence)",
        [],
    )
    .map_err(|error| error.to_string())?;
    Ok(conn)
}

/// A stored room identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomRow {
    pub id: String,
    pub token: String,
    pub read_token: Option<String>,
    pub admin_token: Option<String>,
    pub owner_token: Option<String>,
    pub owner_name: Option<String>,
}

impl RoomRow {
    pub(crate) fn role(&self, token: &str) -> Option<Role> {
        if self.owner_token.as_deref() == Some(token) {
            Some(Role::Owner)
        } else if self.admin_token.as_deref() == Some(token) {
            Some(Role::Admin)
        } else if self.token == token {
            Some(Role::Editor)
        } else if self.read_token.as_deref() == Some(token) {
            Some(Role::Viewer)
        } else {
            None
        }
    }
}

pub(crate) fn create_managed_room(conn: &Connection) -> Result<RoomRow, String> {
    let mint = || uuid::Uuid::new_v4().to_string();
    let room = RoomRow {
        id: mint(),
        token: mint(),
        read_token: Some(mint()),
        admin_token: Some(mint()),
        owner_token: Some(mint()),
        owner_name: None,
    };
    conn.execute(
        "INSERT INTO rooms (id, token, read_token, admin_token, owner_token, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, unixepoch())",
        rusqlite::params![
            room.id,
            room.token,
            room.read_token,
            room.admin_token,
            room.owner_token
        ],
    )
    .map_err(|error| error.to_string())?;
    Ok(room)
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
        .prepare("SELECT id, token, read_token, admin_token, owner_token, owner_name FROM rooms WHERE id = ?1")
        .map_err(|err| err.to_string())?;
    let mut rows = statement.query([id]).map_err(|err| err.to_string())?;
    match rows.next().map_err(|err| err.to_string())? {
        Some(row) => Ok(Some(RoomRow {
            id: row.get(0).map_err(|err| err.to_string())?,
            token: row.get(1).map_err(|err| err.to_string())?,
            read_token: row.get(2).map_err(|err| err.to_string())?,
            admin_token: row.get(3).map_err(|err| err.to_string())?,
            owner_token: row.get(4).map_err(|err| err.to_string())?,
            owner_name: row.get(5).map_err(|err| err.to_string())?,
        })),
        None => Ok(None),
    }
}

pub(crate) fn set_owner_name(conn: &Connection, room: &str, name: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE rooms SET owner_name = ?2 WHERE id = ?1 AND owner_name IS NOT ?2",
        rusqlite::params![room, name],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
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
        let lease = claim_lease(&canonical)?;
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
        self.read(move |conn| load_room(conn, &room)).await
    }

    pub(crate) async fn read<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        self.with_connection(&self.0.access, operation).await
    }

    /// The caller runs recovery on a blocking worker, with its own WAL read view.
    pub(crate) fn restore_room(&self, room: &str) -> Result<(LoroDoc, Option<Sequence>), String> {
        restore(&open_reader(&self.0.path)?, room)
    }

    pub(crate) fn checkpoint_source(
        &self,
        room: &str,
        through: Sequence,
    ) -> Result<Option<LoroDoc>, String> {
        Ok(read_view(&open_reader(&self.0.path)?, room, Some(through))?.map(|(doc, _)| doc))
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

fn companion_path(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    name.into()
}

fn claim_lease(path: &Path) -> Result<File, String> {
    let lease = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(companion_path(path, ".relay-lock"))
        .map_err(|error| format!("Could not open room database lease: {error}"))?;
    lease
        .try_lock()
        .map_err(|error| format!("Could not exclusively claim room database: {error}"))?;
    Ok(lease)
}

fn open_reader(path: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| format!("Could not open a room database reader: {error}"))
}

pub(crate) type Sequence = i64;

pub(crate) fn append(conn: &Connection, room: &str, batch: &[u8]) -> Result<Sequence, String> {
    // Deleting the largest row ID lets SQLite reuse it. The checkpoint watermark
    // keeps later appends above the sequence of every retained or compacted batch.
    let changed = conn
        .execute(
            "INSERT INTO room_updates (sequence, room_id, batch)
         VALUES (
            MAX(
                COALESCE((SELECT MAX(sequence) FROM room_updates), 0),
                COALESCE((SELECT MAX(checkpoint_sequence) FROM rooms), 0)
            ) + 1,
            ?1, ?2
         )",
            rusqlite::params![room, batch],
        )
        .map_err(|error| error.to_string())?;
    if changed != 1 {
        return Err("The room update was not inserted".into());
    }
    // execute has completed the statement and its autocommit before we use the row ID.
    Ok(conn.last_insert_rowid())
}

pub(crate) fn checkpoint(
    conn: &mut Connection,
    room: &str,
    through: Sequence,
    snapshot: &[u8],
) -> Result<bool, String> {
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    let prior: Sequence = transaction
        .query_row(
            "SELECT checkpoint_sequence FROM rooms WHERE id = ?1",
            [room],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if prior >= through {
        transaction.commit().map_err(|error| error.to_string())?;
        return Ok(false);
    }
    let changed = transaction
        .execute(
            "UPDATE rooms SET snapshot = ?1, checkpoint_sequence = ?2, updated_at = unixepoch()
             WHERE id = ?3 AND EXISTS(
                 SELECT 1 FROM room_updates WHERE room_id = ?3 AND sequence = ?2
             )",
            rusqlite::params![snapshot, through, room],
        )
        .map_err(|error| error.to_string())?;
    if changed != 1 {
        return Err(format!(
            "Missing journal entry {through} at room checkpoint boundary"
        ));
    }
    transaction
        .execute(
            "DELETE FROM room_updates WHERE room_id = ?1 AND sequence <= ?2",
            rusqlite::params![room, through],
        )
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(true)
}

#[cfg(test)]
pub(crate) fn seed_snapshot(conn: &Connection, room: &str, snapshot: &[u8]) -> Result<(), String> {
    conn.execute(
        "UPDATE rooms SET snapshot = ?1 WHERE id = ?2",
        rusqlite::params![snapshot, room],
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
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

pub(crate) fn restore(
    conn: &Connection,
    room: &str,
) -> Result<(LoroDoc, Option<Sequence>), String> {
    read_view(conn, room, None)?.ok_or_else(|| "Room recovery did not produce a document".into())
}

fn read_view(
    conn: &Connection,
    room: &str,
    through: Option<Sequence>,
) -> Result<Option<(LoroDoc, Option<Sequence>)>, String> {
    let read = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let recovered = replay(&read, room, through)?;
    read.commit().map_err(|error| error.to_string())?;
    Ok(recovered)
}

fn replay(
    read: &Connection,
    room: &str,
    through: Option<Sequence>,
) -> Result<Option<(LoroDoc, Option<Sequence>)>, String> {
    let (snapshot, checkpoint): (Option<Vec<u8>>, Sequence) = read
        .query_row(
            "SELECT snapshot, checkpoint_sequence FROM rooms WHERE id = ?1",
            [room],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|error| error.to_string())?;
    if checkpoint < 0 || (checkpoint > 0 && snapshot.is_none()) {
        return Err("Invalid stored room checkpoint boundary".into());
    }
    if through.is_some_and(|target| target <= checkpoint) {
        return Ok(None);
    }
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
        .prepare(
            "SELECT sequence, batch FROM room_updates
                  WHERE room_id = ?1 AND sequence <= ?2 ORDER BY sequence",
        )
        .map_err(|error| error.to_string())?;
    let mut rows = statement
        .query(rusqlite::params![room, through.unwrap_or(Sequence::MAX)])
        .map_err(|error| error.to_string())?;
    let mut last = None;
    while let Some(row) = rows.next().map_err(|error| error.to_string())? {
        let sequence: Sequence = row.get(0).map_err(|error| error.to_string())?;
        if sequence <= last.unwrap_or(checkpoint) {
            return Err("Stored room journal does not follow its checkpoint".into());
        }
        let batch: Vec<u8> = row.get(1).map_err(|error| error.to_string())?;
        import_complete(&doc, &batch)?;
        last = Some(sequence);
    }
    if let Some(target) = through
        && last != Some(target)
    {
        return Err(format!(
            "Missing journal entry {target} while preparing room checkpoint"
        ));
    }
    Ok(Some((doc, last)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wal_recovery_keeps_its_view_while_rooms_write() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("e6relay-wal-{}.db", uuid::Uuid::new_v4()));
        let legacy = Connection::open(&path)?;
        legacy.execute_batch(
            "CREATE TABLE rooms (
                id TEXT PRIMARY KEY, token TEXT NOT NULL, read_token TEXT,
                snapshot BLOB, updated_at INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE room_updates (
                sequence INTEGER PRIMARY KEY,
                room_id TEXT NOT NULL REFERENCES rooms(id), batch BLOB NOT NULL
             );",
        )?;
        insert_room(&legacy, "recovering", "write", "view")?;
        insert_room(&legacy, "other", "other-write", "other-view")?;

        let author = LoroDoc::new();
        author.get_map("board").insert("before", 1)?;
        let initial = author.export(loro::ExportMode::Snapshot)?;
        seed_snapshot(&legacy, "recovering", &initial)?;
        let checkpoint_version = author.oplog_vv();
        author.get_map("board").insert("journaled", 2)?;
        let through = 7;
        legacy.execute(
            "INSERT INTO room_updates (sequence, room_id, batch) VALUES (?1, 'recovering', ?2)",
            rusqlite::params![
                through,
                author.export(loro::ExportMode::updates(&checkpoint_version))?
            ],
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
            through,
            &author.export(loro::ExportMode::Snapshot)?,
        )?;
        let end = author.oplog_vv();
        author.get_map("board").insert("later", 3)?;
        let later = append(
            &writer,
            "recovering",
            &author.export(loro::ExportMode::updates(&end))?,
        )?;
        assert!(later > through);
        let other = LoroDoc::new();
        other.get_map("board").insert("independent", true)?;
        append(
            &writer,
            "other",
            &other.export(loro::ExportMode::all_updates())?,
        )?;

        let (pinned, journal) = replay(&view, "recovering", None)?.ok_or("Missing pinned view")?;
        assert_eq!(journal, Some(through));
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
    fn checkpoint_prunes_only_its_prefix_and_sequences_are_never_reused()
    -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("e6relay-prefix-{}.db", uuid::Uuid::new_v4()));
        let relay = Database::claim(&path)?;
        let mut writer = Connection::open(&path)?;
        insert_room(&writer, "room", "write", "view")?;
        let source = LoroDoc::new();

        source.get_map("board").insert("first", 1)?;
        let first = append(
            &writer,
            "room",
            &source.export(loro::ExportMode::all_updates())?,
        )?;
        let after_first = source.oplog_vv();
        source.get_map("board").insert("later", 2)?;
        let later = append(
            &writer,
            "room",
            &source.export(loro::ExportMode::updates(&after_first))?,
        )?;
        let prefix = relay
            .checkpoint_source("room", first)?
            .ok_or("Missing first prefix")?;
        assert!(prefix.get_map("board").get("later").is_none());
        let earlier_frame = prefix.export(loro::ExportMode::Snapshot)?;
        assert!(checkpoint(&mut writer, "room", first, &earlier_frame)?);
        let (recovered, tail) = relay.restore_room("room")?;
        assert_eq!(tail, Some(later));
        assert_eq!(recovered.get_deep_value(), source.get_deep_value());
        assert!(relay.checkpoint_source("room", first)?.is_none());

        assert!(checkpoint(
            &mut writer,
            "room",
            later,
            &source.export(loro::ExportMode::Snapshot)?,
        )?);
        assert!(relay.restore_room("room")?.1.is_none());
        let after_later = source.oplog_vv();
        source.get_map("board").insert("after-prune", 3)?;
        let next = append(
            &writer,
            "room",
            &source.export(loro::ExportMode::updates(&after_later))?,
        )?;
        assert!(next > later);
        assert!(!checkpoint(&mut writer, "room", first, &earlier_frame)?);
        let (reopened, tail) = relay.restore_room("room")?;
        assert_eq!(tail, Some(next));
        assert_eq!(reopened.get_deep_value(), source.get_deep_value());

        // The cutoff must name a real commit from this room.
        insert_room(&writer, "other", "other-write", "other-view")?;
        let other = append(
            &writer,
            "other",
            &source.export(loro::ExportMode::all_updates())?,
        )?;
        assert!(relay.checkpoint_source("room", other).is_err());
        assert!(checkpoint(&mut writer, "room", other, &earlier_frame).is_err());
        assert_eq!(relay.restore_room("room")?.1, Some(next));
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
        assert!(restore(&conn, "room-1")?.1.is_none());
        assert!(load_room(&conn, "missing")?.is_none());

        let doc = LoroDoc::new();
        doc.get_map("board").insert("caption", "checkpointed")?;
        let batch = doc.export(loro::ExportMode::all_updates())?;
        let through = append(&conn, "room-1", &batch)?;
        let (recovered, journal) = restore(&conn, "room-1")?;
        assert_eq!(journal, Some(through));
        assert_eq!(doc.get_deep_value(), recovered.get_deep_value());
        let mut conn = conn;
        conn.execute_batch(
            "CREATE TRIGGER reject_prune BEFORE DELETE ON room_updates
            BEGIN SELECT RAISE(ABORT, 'injected checkpoint failure'); END;",
        )?;
        let snapshot = doc.export(loro::ExportMode::Snapshot)?;
        assert!(checkpoint(&mut conn, "room-1", through, &snapshot).is_err());
        let (old_snapshot, watermark): (Option<Vec<u8>>, Sequence) = conn.query_row(
            "SELECT snapshot, checkpoint_sequence FROM rooms WHERE id = 'room-1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        assert!(old_snapshot.is_none());
        assert_eq!(watermark, 0);
        let (recovered, journal) = restore(&conn, "room-1")?;
        assert_eq!(journal, Some(through));
        assert_eq!(doc.get_deep_value(), recovered.get_deep_value());
        conn.execute_batch("DROP TRIGGER reject_prune;")?;
        checkpoint(
            &mut conn,
            "room-1",
            through,
            &doc.export(loro::ExportMode::Snapshot)?,
        )?;
        let (recovered, journal) = restore(&conn, "room-1")?;
        assert!(journal.is_none());
        assert_eq!(doc.get_deep_value(), recovered.get_deep_value());
        drop(conn);
        std::fs::remove_file(&path)?;
        Ok(())
    }
}
