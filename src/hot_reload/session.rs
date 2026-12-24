//! One DPAPI-protected blob per VRCQ profile. No device codes or plaintext cookies.
use rusqlite::{Connection, OpenFlags, OptionalExtension, Result};
use std::{path::Path, time::Duration};

const FILE: &str = "cloud.sqlite3";

fn open(path: &Path, flags: OpenFlags) -> Result<Connection> {
    let db = Connection::open_with_flags(path, flags)?;
    // This runs only at sign-in, sign-out and startup, on the OSC worker.
    db.busy_timeout(Duration::ZERO)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA secure_delete=ON;")?;
    Ok(db)
}

fn existing(root: &Path, flags: OpenFlags) -> Result<Option<Connection>> {
    let path = root.join(FILE);
    if matches!(path.try_exists(), Ok(false)) {
        return Ok(None);
    }
    // An interrupted first transaction can leave an empty file behind.
    let db = open(&path, flags)?;
    Ok(db.table_exists(None, c"vrchat_session")?.then_some(db))
}

pub(super) fn read(root: &Path) -> Result<Option<Vec<u8>>> {
    let Some(db) = existing(root, OpenFlags::SQLITE_OPEN_READ_ONLY)? else {
        return Ok(None);
    };
    db.query_row(
        "SELECT CASE WHEN length(protected) BETWEEN 1 AND 8192 THEN protected END
         FROM vrchat_session WHERE id = 1",
        [],
        |row| row.get(0),
    )
    .optional()
}

pub(super) fn write(root: &Path, protected: &[u8]) -> Result<()> {
    let mut db = open(
        &root.join(FILE),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )?;
    let tx = db.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS vrchat_session (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            protected BLOB NOT NULL CHECK (length(protected) BETWEEN 1 AND 8192)
        ) STRICT;",
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO vrchat_session (id, protected) VALUES (1, ?1)",
        [protected],
    )?;
    tx.commit()
}

pub(super) fn clear(root: &Path) -> Result<()> {
    if let Some(db) = existing(root, OpenFlags::SQLITE_OPEN_READ_WRITE)? {
        db.execute("DELETE FROM vrchat_session WHERE id = 1", [])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn one_session_per_profile_and_no_empty_database_on_first_use() {
        let dir = std::env::temp_dir().join(format!("vrcq-db-{}", std::process::id()));
        let other = dir.join("別のユーザー");
        fs::create_dir_all(&other).unwrap();
        assert_eq!(read(&dir).unwrap(), None);
        clear(&dir).unwrap();
        assert!(!dir.join(FILE).exists());
        fs::write(dir.join(FILE), []).unwrap();
        assert_eq!(read(&dir).unwrap(), None);

        write(&dir, &[0, 1, 2, 0xff]).unwrap();
        write(&other, &[3]).unwrap();
        assert_eq!(read(&dir).unwrap().unwrap(), [0, 1, 2, 0xff]);
        assert!(write(&dir, &[]).is_err());
        assert!(write(&dir, &[0; 8193]).is_err());
        assert_eq!(read(&dir).unwrap().unwrap(), [0, 1, 2, 0xff]);
        write(&dir, &[4]).unwrap();
        assert_eq!(read(&dir).unwrap().unwrap(), [4]);
        clear(&dir).unwrap();
        clear(&dir).unwrap();
        assert_eq!(read(&dir).unwrap(), None);
        assert_eq!(read(&other).unwrap().unwrap(), [3]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn locked_database_keeps_previous_session_and_reports_failed_unlink() {
        let dir = std::env::temp_dir().join(format!("vrcq-locked-db-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        write(&dir, &[1]).unwrap();
        let db = Connection::open(dir.join(FILE)).unwrap();
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(write(&dir, &[2]).is_err());
        assert!(clear(&dir).is_err());
        drop(db);
        assert_eq!(read(&dir).unwrap().unwrap(), [1]);
        clear(&dir).unwrap();
        assert_eq!(read(&dir).unwrap(), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
