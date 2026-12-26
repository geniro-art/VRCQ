//! One DPAPI-protected blob per VRChat launch profile. No device codes or plaintext cookies.
use rusqlite::{Connection, OpenFlags, OptionalExtension, Result, params};
use std::{path::Path, time::Duration};

const FILE: &str = "cloud.sqlite3";
const TABLE: &std::ffi::CStr = c"vrchat_sessions";
const CREATE: &str = "CREATE TABLE IF NOT EXISTS vrchat_sessions (
    profile INTEGER PRIMARY KEY,
    protected BLOB NOT NULL CHECK (length(protected) BETWEEN 1 AND 8192)
) STRICT;";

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
    Ok(db.table_exists(None, TABLE)?.then_some(db))
}

/// Before profiles had their own sessions, the file held a single one. It goes
/// to the profile in use, and the old table is removed with it.
pub(super) fn adopt(root: &Path, profile: u16) -> Result<()> {
    let path = root.join(FILE);
    if matches!(path.try_exists(), Ok(false)) {
        return Ok(());
    }
    let mut db = open(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    if !db.table_exists(None, c"vrchat_session")? {
        return Ok(());
    }
    let tx = db.transaction()?;
    tx.execute_batch(CREATE)?;
    tx.execute(
        "INSERT OR IGNORE INTO vrchat_sessions (profile, protected)
         SELECT ?1, protected FROM vrchat_session WHERE id = 1",
        [profile],
    )?;
    tx.execute_batch("DROP TABLE vrchat_session;")?;
    tx.commit()
}

/// Whether any session was ever stored here.
#[cfg(windows)]
pub(super) fn used(root: &Path) -> bool {
    !matches!(existing(root, OpenFlags::SQLITE_OPEN_READ_ONLY), Ok(None))
}

pub(super) fn profiles(root: &Path) -> Result<Vec<u16>> {
    let Some(db) = existing(root, OpenFlags::SQLITE_OPEN_READ_ONLY)? else {
        return Ok(Vec::new());
    };
    let mut rows = db.prepare("SELECT profile FROM vrchat_sessions ORDER BY profile")?;
    rows.query_map([], |row| row.get(0))?.collect()
}

pub(super) fn read(root: &Path, profile: u16) -> Result<Option<Vec<u8>>> {
    let Some(db) = existing(root, OpenFlags::SQLITE_OPEN_READ_ONLY)? else {
        return Ok(None);
    };
    db.query_row(
        "SELECT CASE WHEN length(protected) BETWEEN 1 AND 8192 THEN protected END
         FROM vrchat_sessions WHERE profile = ?1",
        [profile],
        |row| row.get(0),
    )
    .optional()
}

pub(super) fn write(root: &Path, profile: u16, protected: &[u8]) -> Result<()> {
    let mut db = open(
        &root.join(FILE),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )?;
    let tx = db.transaction()?;
    tx.execute_batch(CREATE)?;
    tx.execute(
        "INSERT OR REPLACE INTO vrchat_sessions (profile, protected) VALUES (?1, ?2)",
        params![profile, protected],
    )?;
    tx.commit()
}

pub(super) fn clear(root: &Path, profile: u16) -> Result<()> {
    if let Some(db) = existing(root, OpenFlags::SQLITE_OPEN_READ_WRITE)? {
        db.execute("DELETE FROM vrchat_sessions WHERE profile = ?1", [profile])?;
    }
    Ok(())
}

pub(super) fn renumber(root: &Path, old: u16, new: u16) -> Result<()> {
    if let Some(db) = existing(root, OpenFlags::SQLITE_OPEN_READ_WRITE)? {
        db.execute(
            "UPDATE OR REPLACE vrchat_sessions SET profile = ?2 WHERE profile = ?1",
            [old, new],
        )?;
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
        assert_eq!(read(&dir, 0).unwrap(), None);
        clear(&dir, 0).unwrap();
        assert!(!dir.join(FILE).exists());
        fs::write(dir.join(FILE), []).unwrap();
        assert_eq!(read(&dir, 0).unwrap(), None);

        write(&dir, 0, &[0, 1, 2, 0xff]).unwrap();
        write(&other, 0, &[3]).unwrap();
        assert_eq!(read(&dir, 0).unwrap().unwrap(), [0, 1, 2, 0xff]);
        assert!(write(&dir, 0, &[]).is_err());
        assert!(write(&dir, 0, &[0; 8193]).is_err());
        assert_eq!(read(&dir, 0).unwrap().unwrap(), [0, 1, 2, 0xff]);
        write(&dir, 0, &[4]).unwrap();
        assert_eq!(read(&dir, 0).unwrap().unwrap(), [4]);
        clear(&dir, 0).unwrap();
        clear(&dir, 0).unwrap();
        assert_eq!(read(&dir, 0).unwrap(), None);
        assert_eq!(read(&other, 0).unwrap().unwrap(), [3]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn locked_database_keeps_previous_session_and_reports_failed_unlink() {
        let dir = std::env::temp_dir().join(format!("vrcq-locked-db-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        write(&dir, 0, &[1]).unwrap();
        let db = Connection::open(dir.join(FILE)).unwrap();
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(write(&dir, 0, &[2]).is_err());
        assert!(clear(&dir, 0).is_err());
        drop(db);
        assert_eq!(read(&dir, 0).unwrap().unwrap(), [1]);
        clear(&dir, 0).unwrap();
        assert_eq!(read(&dir, 0).unwrap(), None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn profiles_keep_their_own_session_and_the_old_one_is_adopted_once() {
        let dir = std::env::temp_dir().join(format!("vrcq-db-ids-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let db = Connection::open(dir.join(FILE)).unwrap();
        db.execute_batch(
            "CREATE TABLE vrchat_session (id INTEGER PRIMARY KEY, protected BLOB NOT NULL);
             INSERT INTO vrchat_session VALUES (1, x'07');",
        )
        .unwrap();
        drop(db);
        adopt(&dir, 2).unwrap();
        adopt(&dir, 0).unwrap();
        assert_eq!(read(&dir, 2).unwrap().unwrap(), [7]);
        assert_eq!(read(&dir, 0).unwrap(), None);
        write(&dir, 0, &[1]).unwrap();
        assert_eq!(profiles(&dir).unwrap(), [0, 2]);
        renumber(&dir, 2, 5).unwrap();
        assert_eq!(read(&dir, 5).unwrap().unwrap(), [7]);
        clear(&dir, 5).unwrap();
        assert_eq!(profiles(&dir).unwrap(), [0]);
        assert_eq!(read(&dir, 0).unwrap().unwrap(), [1]);
        fs::remove_dir_all(dir).unwrap();
    }
}
