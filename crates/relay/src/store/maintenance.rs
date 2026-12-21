use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use super::{Connection, claim_lease, companion_path, load_room, open, open_reader, restore};
use loro::LoroDoc;

const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];

/// Writes a standalone snapshot of a running or stopped relay to a new file.
pub fn backup(database: &Path, output: &Path) -> Result<(), String> {
    let (parent, output) = destination(output)?;
    require_absent(&output)?;
    let database = fs::canonicalize(database).map_err(|error| {
        format!(
            "Could not open relay database {}: {error}",
            database.display()
        )
    })?;
    for suffix in SIDECARS.into_iter().chain([".relay-lock"]) {
        if output == companion_path(&database, suffix) {
            return Err(format!(
                "Backup path is reserved by the relay: {}",
                output.display()
            ));
        }
    }
    stage_database(&database, &parent, &output, |path| {
        let conn = open_reader(path)?;
        check_integrity(&conn, "PRAGMA quick_check")
    })
}

/// Installs a backup into a fresh relay database after validating its rooms.
pub fn restore_backup(backup: &Path, database: &Path) -> Result<(), String> {
    let (parent, database) = destination(database)?;
    let _lease = claim_lease(&database)?;
    require_absent(&database)?;
    for suffix in SIDECARS {
        require_absent(&companion_path(&database, suffix))?;
    }
    stage_database(backup, &parent, &database, validate_restore)
}

fn destination(path: &Path) -> Result<(PathBuf, PathBuf), String> {
    let absolute = std::path::absolute(path).map_err(|error| error.to_string())?;
    let name = absolute
        .file_name()
        .ok_or("Expected a database file name")?;
    let parent = absolute.parent().ok_or("Expected a database directory")?;
    let parent = fs::canonicalize(parent).map_err(|error| {
        format!(
            "Could not open destination directory {}: {error}",
            parent.display()
        )
    })?;
    let path = parent.join(name);
    Ok((parent, path))
}

fn require_absent(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(format!("Destination already exists: {}", path.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Could not inspect {}: {error}", path.display())),
    }
}

fn stage_database(
    source: &Path,
    directory: &Path,
    output: &Path,
    validate: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let staging = tempfile::Builder::new()
        .prefix(".e6paint-relay-")
        .tempfile_in(directory)
        .map_err(|error| format!("Could not stage {}: {error}", output.display()))?;
    let staging_name = staging
        .path()
        .to_str()
        .ok_or("SQLite needs a UTF-8 staging path")?;
    {
        let conn = open_reader(source)?;
        conn.execute("VACUUM INTO ?1", [staging_name])
            .map_err(|error| {
                format!(
                    "Could not snapshot relay database {}: {error}",
                    source.display()
                )
            })?;
    }
    {
        // Check before migrations, which can create missing tables on startup.
        let conn = open_reader(staging.path())?;
        let tables: u32 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_schema
                 WHERE type = 'table' AND name IN ('rooms', 'room_updates')",
                [],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if tables != 2 {
            return Err(format!(
                "{} is missing the relay's room tables",
                source.display()
            ));
        }
        for query in [
            "SELECT id, token, snapshot, updated_at FROM rooms WHERE 0",
            "SELECT sequence, room_id, batch FROM room_updates WHERE 0",
        ] {
            conn.prepare(query).map_err(|error| {
                format!("{} has an invalid relay schema: {error}", source.display())
            })?;
        }
    }
    validate(staging.path())?;
    staging.as_file().sync_all().map_err(|error| {
        format!(
            "Could not flush staged database for {}: {error}",
            output.display()
        )
    })?;
    staging.persist_noclobber(output).map_err(|error| {
        format!(
            "Could not publish database {}: {}",
            output.display(),
            error.error
        )
    })?;
    #[cfg(unix)]
    fs::File::open(directory)
        .and_then(|dir| dir.sync_all())
        .map_err(|error| {
            format!(
                "Published {} but could not flush its directory: {error}",
                output.display()
            )
        })?;
    Ok(())
}

fn check_integrity(conn: &Connection, pragma: &str) -> Result<(), String> {
    let result: String = conn
        .query_row(pragma, [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if result != "ok" {
        return Err(format!("SQLite database check failed: {result}"));
    }
    Ok(())
}

fn validate_restore(path: &Path) -> Result<(), String> {
    let conn = open(path)?;
    check_integrity(&conn, "PRAGMA integrity_check")?;
    let foreign_key_violation: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
            [],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if foreign_key_violation {
        return Err("The backup contains a broken database reference".into());
    }
    let mut rooms = conn
        .prepare("SELECT id FROM rooms")
        .map_err(|error| error.to_string())?;
    let mut rows = rooms.query([]).map_err(|error| error.to_string())?;
    while let Some(row) = rows.next().map_err(|error| error.to_string())? {
        let id: String = row.get(0).map_err(|error| error.to_string())?;
        load_room(&conn, &id)?.ok_or_else(|| format!("Missing room {id}"))?;
        restore(&conn, &id).map_err(|error| format!("Could not replay room {id}: {error}"))?;
    }
    let mut boards = conn
        .prepare("SELECT snapshot FROM account_boards")
        .map_err(|error| error.to_string())?;
    let mut rows = boards.query([]).map_err(|error| error.to_string())?;
    while let Some(row) = rows.next().map_err(|error| error.to_string())? {
        let snapshot: Vec<u8> = row.get(0).map_err(|error| error.to_string())?;
        LoroDoc::new()
            .import(&snapshot)
            .map_err(|error| format!("Could not read an account board: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use loro::{ExportMode, LoroDoc};

    use super::*;
    use crate::store::{Database, append, checkpoint, create_managed_room, set_owner_name};

    #[test]
    fn live_backup_recovers_checkpoint_journal_and_grants() -> Result<(), Box<dyn std::error::Error>>
    {
        let directory = tempfile::tempdir()?;
        let live_path = directory.path().join("live.db");
        let backup_path = directory.path().join("backup.db");
        let recovery_path = directory.path().join("recovered.db");
        let live = Database::claim(&live_path)?;
        let mut writer = open(&live_path)?;
        let room = create_managed_room(&writer)?;
        set_owner_name(&writer, &room.id, "Board owner")?;
        let grants = load_room(&writer, &room.id)?;

        let board = LoroDoc::new();
        board.get_map("board").insert("checkpoint", 1)?;
        let prior = append(&writer, &room.id, &board.export(ExportMode::all_updates())?)?;
        assert!(checkpoint(
            &mut writer,
            &room.id,
            prior,
            &board.export(ExportMode::Snapshot)?
        )?);
        let version = board.oplog_vv();
        board.get_map("board").insert("committed", 2)?;
        let committed = append(
            &writer,
            &room.id,
            &board.export(ExportMode::updates(&version))?,
        )?;
        let expected = board.get_deep_value();

        let version = board.oplog_vv();
        board.get_map("board").insert("uncommitted", 3)?;
        let pending = writer.transaction()?;
        let next = append(
            &pending,
            &room.id,
            &board.export(ExportMode::updates(&version))?,
        )?;
        backup(&live_path, &backup_path)?;
        pending.commit()?;
        assert_eq!(live.restore_room(&room.id)?.1, Some(next));

        assert!(backup(&live_path, &backup_path).is_err());
        assert!(restore_backup(&backup_path, &live_path).is_err());
        assert_eq!(
            live.restore_room(&room.id)?.0.get_deep_value(),
            board.get_deep_value()
        );
        restore_backup(&backup_path, &recovery_path)?;
        let recovered = Database::claim(&recovery_path)?;
        let (doc, journal) = recovered.restore_room(&room.id)?;
        assert_eq!(doc.get_deep_value(), expected);
        assert_eq!(journal, Some(committed));
        assert_eq!(load_room(&open_reader(&recovery_path)?, &room.id)?, grants);
        assert!(!companion_path(&backup_path, "-wal").exists());
        Ok(())
    }

    #[test]
    fn restore_keeps_stale_sidecars_and_rejects_bad_history()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let source = directory.path().join("source.db");
        let target = directory.path().join("target.db");
        let sidecar = companion_path(&target, "-wal");
        fs::write(&sidecar, b"leftover WAL")?;
        let conn = open(&source)?;
        let room = create_managed_room(&conn)?;
        append(&conn, &room.id, b"damaged Loro history")?;
        drop(conn);

        let error = restore_backup(&source, &target)
            .err()
            .ok_or("Restore accepted stale WAL")?;
        assert!(error.contains("Destination already exists"));
        assert_eq!(fs::read(&sidecar)?, b"leftover WAL");
        fs::remove_file(sidecar)?;
        let error = restore_backup(&source, &target)
            .err()
            .ok_or("Restore accepted damaged history")?;
        assert!(error.contains("Could not replay room"));
        let unrelated = directory.path().join("unrelated.db");
        Connection::open(&unrelated)?.execute("CREATE TABLE unrelated (id INTEGER)", [])?;
        let error = restore_backup(&unrelated, &target)
            .err()
            .ok_or("Restore accepted unrelated database")?;
        assert!(error.contains("missing the relay's room tables"));
        assert!(!target.exists());
        assert_eq!(fs::read_dir(directory.path())?.count(), 3);
        Ok(())
    }

    #[test]
    fn restore_applies_legacy_migrations_to_the_copy() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let legacy = directory.path().join("legacy.db");
        let restored = directory.path().join("restored.db");
        let conn = Connection::open(&legacy)?;
        conn.execute_batch(
            "CREATE TABLE rooms (
                id TEXT PRIMARY KEY, token TEXT NOT NULL, snapshot BLOB,
                updated_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE room_updates (
                sequence INTEGER PRIMARY KEY, room_id TEXT NOT NULL REFERENCES rooms(id),
                batch BLOB NOT NULL
            );
            INSERT INTO rooms (id, token) VALUES ('old-room', 'editor');",
        )?;
        drop(conn);

        assert!(backup(&legacy, &companion_path(&legacy, "-wal")).is_err());
        restore_backup(&legacy, &restored)?;
        let restored = open_reader(&restored)?;
        let room = load_room(&restored, "old-room")?.ok_or("Missing restored room")?;
        assert_eq!(room.token, "editor");
        assert!(room.owner_token.is_none());
        assert!(load_room(&open_reader(&legacy)?, "old-room").is_err());
        Ok(())
    }
}
