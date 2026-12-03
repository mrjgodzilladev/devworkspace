use crate::{Result, filesystem::Root};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, DirBuilder, OpenOptions},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

pub struct Store {
    db: Connection,
    home: PathBuf,
}

#[derive(Serialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub description: String,
    pub tags: String,
    pub favorite: bool,
    pub archived: bool,
    pub authorized: bool,
    pub accessed: Option<i64>,
    pub git_checked: Option<i64>,
    pub git_changed: Option<bool>,
}

#[derive(Deserialize)]
pub struct ProjectEdit {
    pub name: String,
    pub description: String,
    pub tags: String,
    pub favorite: bool,
    pub archived: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Item {
    pub id: Option<i64>,
    pub project: i64,
    pub task: bool,
    pub title: String,
    pub body: String,
    pub priority: u8,
    pub done: bool,
    pub due: String,
    pub tags: String,
    pub archived: bool,
}

#[derive(Serialize)]
pub struct Catalog {
    pub projects: Vec<Project>,
    pub items: Vec<Item>,
    pub theme: String,
    pub activity: Vec<(String, i64)>,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        if !dir.exists() {
            if let Some(parent) = dir.parent() {
                fs::create_dir_all(parent)?;
            }
            match DirBuilder::new().mode(0o700).create(dir) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        let meta = fs::symlink_metadata(dir)?;
        if !meta.is_dir() || meta.uid() != rustix_uid() || meta.permissions().mode() & 0o077 != 0 {
            return Err(
                "O diretório de dados precisa ser privado (0700) e pertencer ao usuário".into(),
            );
        }
        let path = dir.join("workspace.sqlite");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(&path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file()
            || metadata.nlink() != 1
            || metadata.permissions().mode() & 0o077 != 0
        {
            return Err("Arquivo de dados inválido ou sem permissões privadas".into());
        }
        let mut db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON; PRAGMA busy_timeout=2000;",
        )?;
        let version: u32 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version > 2 {
            return Err("Banco criado por uma versão mais recente".into());
        }
        if version == 0 {
            let tx = db.transaction()?;
            tx.execute_batch("
                CREATE TABLE projects(id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE,
                  identity TEXT UNIQUE, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '',
                  tags TEXT NOT NULL DEFAULT '', favorite INTEGER NOT NULL DEFAULT 0,
                  archived INTEGER NOT NULL DEFAULT 0, accessed INTEGER);
                CREATE TABLE items(id INTEGER PRIMARY KEY AUTOINCREMENT, project INTEGER NOT NULL REFERENCES projects ON DELETE CASCADE,
                  task INTEGER NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, priority INTEGER NOT NULL,
                  done INTEGER NOT NULL, due TEXT NOT NULL, tags TEXT NOT NULL, archived INTEGER NOT NULL);
                CREATE TABLE preferences(id INTEGER PRIMARY KEY CHECK(id=1), theme TEXT NOT NULL);
                INSERT INTO preferences VALUES(1,'auto');
                CREATE TABLE activity(id INTEGER PRIMARY KEY, event TEXT NOT NULL, time INTEGER NOT NULL DEFAULT (unixepoch()));
                PRAGMA user_version=1;
            ")?;
            tx.commit()?;
        }
        if version < 2 {
            let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let current: u32 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
            if current == 1 {
                tx.execute_batch(
                    "ALTER TABLE projects ADD COLUMN git_checked INTEGER;
                    ALTER TABLE projects ADD COLUMN git_changed INTEGER;
                    PRAGMA user_version=2;",
                )?;
            }
            tx.commit()?;
        }
        let check: String = db.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        if check != "ok" {
            return Err("Banco corrompido. Preserve o arquivo e restaure um backup".into());
        }
        Ok(Self {
            db,
            home: dir.into(),
        })
    }

    pub fn catalog(&self) -> Result<Catalog> {
        let mut query = self.db.prepare("SELECT id,name,path,description,tags,favorite,archived,identity IS NOT NULL,accessed,git_checked,git_changed FROM projects ORDER BY favorite DESC,name COLLATE NOCASE")?;
        let projects = query
            .query_map([], |r| {
                Ok(Project {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    path: r.get(2)?,
                    description: r.get(3)?,
                    tags: r.get(4)?,
                    favorite: r.get(5)?,
                    archived: r.get(6)?,
                    authorized: r.get(7)?,
                    accessed: r.get(8)?,
                    git_checked: r.get(9)?,
                    git_changed: r.get(10)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut query = self.db.prepare("SELECT id,project,task,title,body,priority,done,due,tags,archived FROM items ORDER BY id DESC")?;
        let items = query
            .query_map([], |r| {
                Ok(Item {
                    id: r.get(0)?,
                    project: r.get(1)?,
                    task: r.get(2)?,
                    title: r.get(3)?,
                    body: r.get(4)?,
                    priority: r.get(5)?,
                    done: r.get(6)?,
                    due: r.get(7)?,
                    tags: r.get(8)?,
                    archived: r.get(9)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let theme = self
            .db
            .query_row("SELECT theme FROM preferences WHERE id=1", [], |r| r.get(0))?;
        let mut query = self
            .db
            .prepare("SELECT event,time FROM activity ORDER BY id DESC LIMIT 30")?;
        let activity = query
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Catalog {
            projects,
            items,
            theme,
            activity,
        })
    }

    pub fn register(&mut self, path: &Path, id: Option<i64>) -> Result<i64> {
        self.register_checked(path, id, None)
    }

    pub fn register_checked(
        &mut self,
        path: &Path,
        id: Option<i64>,
        expected: Option<&str>,
    ) -> Result<i64> {
        let normalized = path.components().collect::<PathBuf>();
        let path = normalized.as_path();
        if path.components().count() < 3
            || std::env::var_os("HOME").is_some_and(|home| path == Path::new(&home))
            || path.starts_with("/proc")
            || path.starts_with("/sys")
            || path.starts_with("/dev")
        {
            return Err("Selecione a pasta específica do projeto".into());
        }
        let root = Root::open(path)?;
        let identity = root.identity()?;
        if expected.is_some_and(|expected| expected != identity) {
            return Err("Diretório substituído após a descoberta".into());
        }
        let name = path
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or("Nome inválido")?;
        let path = path.to_str().ok_or("Caminho inválido")?;
        if path.len() > 4096 || name.len() > 255 {
            return Err("Caminho acima do limite".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let id = if let Some(id) = id {
            if tx.execute(
                "UPDATE projects SET path=?1,identity=?2,git_checked=NULL,git_changed=NULL WHERE id=?3",
                params![path, identity, id],
            )? != 1
            {
                return Err("Projeto inexistente".into());
            }
            id
        } else {
            let count: u32 = tx.query_row("SELECT count(*) FROM projects", [], |r| r.get(0))?;
            if count >= 200 {
                return Err("Limite de 200 projetos atingido".into());
            }
            tx.execute(
                "INSERT INTO projects(path,identity,name) VALUES(?1,?2,?3)",
                params![path, identity, name],
            )?;
            tx.last_insert_rowid()
        };
        log(&tx, "Diretório autorizado")?;
        tx.commit()?;
        Ok(id)
    }

    pub fn root(&self, id: i64) -> Result<(Root, String)> {
        let (path, identity): (String, String) = self
            .db
            .query_row(
                "SELECT path,identity FROM projects WHERE id=?1 AND identity IS NOT NULL",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or("Projeto sem autorização")?;
        let root = Root::open(Path::new(&path))?;
        if root.identity()? != identity {
            return Err("Diretório substituído. Autorize novamente".into());
        }
        Ok((root, path))
    }

    pub fn record_git(&mut self, id: i64, identity: &str, changed: Option<bool>) -> Result<()> {
        let tx = self.db.transaction()?;
        let updated=tx.execute("UPDATE projects SET git_checked=unixepoch(),git_changed=?3 WHERE id=?1 AND identity=?2",
            params![id,identity,changed])?;
        if updated != 1 {
            return Err("Autorização alterada durante a inspeção".into());
        }
        log(&tx, "Git inspecionado")?;
        tx.commit()?;
        Ok(())
    }

    pub fn touch(&self, id: i64) -> Result<()> {
        self.db
            .execute("UPDATE projects SET accessed=unixepoch() WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn edit(&self, id: i64, edit: ProjectEdit) -> Result<()> {
        valid(&edit.name, 255, true)?;
        valid(&edit.description, 2048, false)?;
        valid(&edit.tags, 256, false)?;
        self.change("UPDATE projects SET name=?2,description=?3,tags=?4,favorite=?5,archived=?6 WHERE id=?1",
            params![id,edit.name.trim(),edit.description,edit.tags,edit.favorite,edit.archived])
    }

    fn change(&self, sql: &str, args: impl rusqlite::Params) -> Result<()> {
        if self.db.execute(sql, args)? != 1 {
            return Err("Registro inexistente".into());
        }
        Ok(())
    }

    pub fn revoke(&self, id: i64) -> Result<()> {
        self.change(
            "UPDATE projects SET identity=NULL,git_checked=NULL,git_changed=NULL WHERE id=?1",
            [id],
        )
    }

    pub fn remove(&self, id: i64) -> Result<()> {
        self.change("DELETE FROM projects WHERE id=?1", [id])
    }

    pub fn theme(&self, theme: &str) -> Result<()> {
        if !matches!(theme, "auto" | "light" | "dark") {
            return Err("Tema inválido".into());
        }
        self.change("UPDATE preferences SET theme=?1 WHERE id=1", [theme])
    }

    pub fn save(&self, item: Item) -> Result<()> {
        valid(&item.title, 255, true)?;
        valid(&item.body, 8192, false)?;
        valid(&item.tags, 256, false)?;
        valid(&item.due, 10, false)?;
        if item.priority > 2 || (!item.due.is_empty() && !valid_date(&item.due)) {
            return Err("Prioridade ou data inválida".into());
        }
        if let Some(id) = item.id {
            self.change("UPDATE items SET task=?2,title=?3,body=?4,priority=?5,done=?6,due=?7,tags=?8,archived=?9 WHERE project=?1 AND id=?10",
                params![item.project,item.task,item.title,item.body,item.priority,item.done,item.due,item.tags,item.archived,id])
        } else {
            self.change(
                "INSERT INTO items(project,task,title,body,priority,done,due,tags,archived)
                SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9 WHERE (SELECT count(*) FROM items)<1000",
                params![
                    item.project,
                    item.task,
                    item.title,
                    item.body,
                    item.priority,
                    item.done,
                    item.due,
                    item.tags,
                    item.archived
                ],
            )
        }
    }

    pub fn backup(&self) -> Result<()> {
        let temporary = self.home.join("backup.pending");
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        let result = (|| {
            self.db.backup(
                rusqlite::MAIN_DB,
                &temporary,
                None::<fn(rusqlite::backup::Progress)>,
            )?;
            file.sync_all()?;
            fs::rename(&temporary, self.home.join("backup.sqlite"))?;
            fs::File::open(&self.home)?.sync_all()?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

fn rustix_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn valid_date(text: &str) -> bool {
    let [year, month, day] = text.split('-').collect::<Vec<_>>()[..] else {
        return false;
    };
    if year.len() != 4
        || month.len() != 2
        || day.len() != 2
        || ![year, month, day]
            .iter()
            .all(|part| part.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<u32>(),
        month.parse::<u32>(),
        day.parse::<u32>(),
    ) else {
        return false;
    };
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    year > 0 && (1..=days).contains(&day)
}

fn valid(text: &str, max: usize, required: bool) -> Result<()> {
    if text.len() > max || text.contains('\0') || (required && text.trim().is_empty()) {
        return Err("Texto inválido ou acima do limite".into());
    }
    Ok(())
}

fn log(tx: &Connection, event: &str) -> Result<()> {
    tx.execute("INSERT INTO activity(event) VALUES(?1)", [event])?;
    tx.execute(
        "DELETE FROM activity WHERE id <= (SELECT max(id)-300 FROM activity)",
        [],
    )?;
    Ok(())
}
