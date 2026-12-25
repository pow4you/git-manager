//! Tests of the databases themselves. Their tables are tested with the services that own them.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// An empty folder, removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "git-manager-store-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn add(tx: &Transaction, name: &str) -> Result<(), Problem> {
    tx.execute("INSERT INTO setting VALUES (?1, '1')", [name])?;
    Ok(())
}

fn names(db: &Db) -> Vec<String> {
    db.read(|c| {
        let mut q = c.prepare("SELECT name FROM setting ORDER BY name")?;
        let rows = q.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    })
    .unwrap()
}

#[test]
fn a_change_happens_whole_or_not_at_all() {
    let dir = Folder::new();
    let db = Db::app(&dir.0);
    db.change(|tx| add(tx, "a")).unwrap();
    let refused = db.change(|tx| {
        add(tx, "b")?;
        Err::<(), _>("no".into())
    });
    assert_eq!(refused, Err("no".into()));
    assert_eq!(names(&db), ["a"]);
    // And it is in the file: another process sees it.
    assert_eq!(names(&Db::app(&dir.0)), ["a"]);
}

#[test]
fn a_read_does_not_wait_for_a_change() {
    let dir = Folder::new();
    let db = Db::app(&dir.0);
    db.change(|tx| add(tx, "a")).unwrap();
    let other = Db::app(&dir.0);
    db.change(|tx| {
        add(tx, "b")?;
        // Neither another process nor this one.
        assert_eq!(names(&other), ["a"]);
        assert_eq!(names(&db), ["a"]);
        Ok(())
    })
    .unwrap();
    assert_eq!(names(&other), ["a", "b"]);
    assert_eq!(names(&db), ["a", "b"]);
}

#[test]
fn changes_of_several_processes_wait_for_each_other() {
    let dir = Folder::new();
    std::thread::scope(|s| {
        for _ in 0..8 {
            // A database each, as separate processes have. They also race to make the file.
            s.spawn(|| {
                let db = Db::app(&dir.0);
                for _ in 0..10 {
                    db.change(|tx| {
                        let n: i64 =
                            tx.query_row("SELECT count(*) FROM setting", [], |r| r.get(0))?;
                        add(tx, &format!("{n:03}"))
                    })
                    .unwrap();
                }
            });
        }
    });
    assert_eq!(names(&Db::app(&dir.0)).len(), 80);
}

#[test]
fn a_database_that_is_behind_gets_the_missing_tables() {
    let mut db = Connection::open_in_memory().unwrap();
    let first = "CREATE TABLE a (x); INSERT INTO a VALUES (1);";
    assert!(update_tables(&mut db, &[first]).is_ok());
    let both = [first, "ALTER TABLE a ADD COLUMN y DEFAULT 2;"];
    assert!(update_tables(&mut db, &both).is_ok());
    assert!(update_tables(&mut db, &both).is_ok(), "nothing left to do");
    let row: (i64, i64) = db
        .query_row("SELECT x, y FROM a", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!(row, (1, 2));
    // A version that fails leaves the database as it was.
    let broken = [both[0], both[1], "CREATE TABLE b (x); nonsense;"];
    assert!(update_tables(&mut db, &broken).is_err());
    assert!(update_tables(&mut db, &both).is_ok());
    // An older app does not touch what a newer one made.
    assert!(matches!(
        update_tables(&mut db, &[first]),
        Err(Opening::Failed(p)) if p.0.contains("newer version")
    ));
}

#[test]
fn a_damaged_cache_starts_empty_but_app_data_is_never_thrown_away() {
    let dir = Folder::new();
    for name in ["cache.db", "app.db"] {
        std::fs::write(dir.0.join(name), "not a database, ".repeat(100)).unwrap();
    }
    let count = |c: &Connection| Ok(c.query_row("SELECT count(*) FROM avatar", [], |r| r.get(0))?);
    assert_eq!(Db::cache(Some(&dir.0)).read(count), Ok(0));
    let refused = Db::app(&dir.0).change(|tx| add(tx, "a")).unwrap_err();
    assert!(refused.contains("damaged"), "{refused}");
    let kept = std::fs::read_to_string(dir.0.join("app.db")).unwrap();
    assert!(kept.starts_with("not a database"));
}

#[test]
fn a_json_file_is_read_once_and_kept() {
    let dir = Folder::new();
    let file = dir.0.join("list.json");
    let import = |db: &Db| {
        db.import("list.json", |tx, list: Vec<String>| {
            list.iter().try_for_each(|n| add(tx, n))
        })
    };
    // Not valid: said so, left alone, and tried again.
    std::fs::write(&file, "[\"a\"").unwrap();
    let db = Db::app(&dir.0);
    assert!(import(&db).unwrap_err().contains("is not valid"));
    assert!(file.exists());
    std::fs::write(&file, r#"["a", "b"]"#).unwrap();
    import(&db).unwrap();
    assert_eq!(names(&db), ["a", "b"]);
    assert!(!file.exists());
    let kept = std::fs::read_to_string(dir.0.join("list.json.imported")).unwrap();
    assert_eq!(kept, r#"["a", "b"]"#);
    // An older Git Manager wrote it again: what is in the database counts.
    std::fs::write(&file, r#"["c"]"#).unwrap();
    import(&db).unwrap();
    import(&Db::app(&dir.0)).unwrap();
    assert_eq!(names(&db), ["a", "b"]);
    assert!(file.exists());
}

#[test]
fn several_processes_read_a_json_file_once() {
    let dir = Folder::new();
    std::fs::write(dir.0.join("list.json"), r#"["a", "b"]"#).unwrap();
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                let db = Db::app(&dir.0);
                db.import("list.json", |tx, list: Vec<String>| {
                    list.iter().try_for_each(|n| add(tx, n))
                })
                .unwrap();
                assert_eq!(names(&db), ["a", "b"]);
            });
        }
    });
}

#[test]
fn repositories_have_one_name_however_the_path_is_written() {
    let key = repo_key(Path::new("C:/Work/card"));
    assert_eq!(repo_key(Path::new("C:/Work/card/")), key);
    // As Windows gives the real path of a folder.
    assert_eq!(repo_key(Path::new(r"\\?\C:\Work\card")), key);
    assert_eq!(repo_key(Path::new(r"\\?\UNC\server\share")), repo_key(Path::new("//server/share")));
    if cfg!(windows) {
        assert_eq!(repo_key(Path::new(r"c:\work\card")), key);
    }
}
