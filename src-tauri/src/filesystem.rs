use crate::Result;
use rustix::fs::{Mode, OFlags, ResolveFlags, open, openat2};
use serde::Serialize;
use std::{
    fs::File,
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Component, Path},
};

const LIMIT: usize = 256 * 1024;

pub struct Root(pub(crate) File);

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub directory: bool,
    pub hidden: bool,
    pub ignored: Option<bool>,
    pub size: u64,
}

pub fn allowed(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !name.starts_with(".env")
        && !name.starts_with("id_")
        && ![
            ".git",
            ".ssh",
            ".aws",
            ".codex",
            ".config",
            ".gnupg",
            ".npmrc",
            ".netrc",
            ".git-credentials",
            "node_modules",
            "target",
            ".kube",
            ".docker",
        ]
        .contains(&name.as_str())
        && !["credential", "secret", "cookie", "token", "private"]
            .iter()
            .any(|part| name.contains(part))
        && ![
            ".pem", ".key", ".p12", ".db", ".sqlite", ".sqlite3", ".kdbx",
        ]
        .iter()
        .any(|ext| name.ends_with(ext))
}

#[derive(Serialize)]
pub struct SearchHit {
    pub path: String,
    pub entry: Entry,
}

impl Root {
    pub fn open(path: &Path) -> Result<Self> {
        let relative = path.strip_prefix("/")?;
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(v) if v.to_str().is_some_and(allowed)))
        {
            return Err("Diretório não permitido".into());
        }
        let anchor = open(
            "/",
            OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
        let fd = openat2(
            anchor,
            relative,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
        )?;
        Ok(Self(fd.into()))
    }

    pub fn identity(&self) -> Result<String> {
        let metadata = self.0.metadata()?;
        Ok(format!("{}:{}", metadata.dev(), metadata.ino()))
    }

    pub(crate) fn resolve(&self, path: &str, flags: OFlags) -> Result<File> {
        let relative = Path::new(path);
        if path.len() > 4096
            || relative.components().count() > 24
            || (path != "."
                && (path.is_empty()
                    || relative.components().any(
                        |c| !matches!(c, Component::Normal(v) if v.to_str().is_some_and(allowed)),
                    )))
        {
            return Err("Caminho não permitido".into());
        }
        Ok(openat2(
            &self.0,
            relative,
            flags | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
        )?
        .into())
    }

    pub fn child(&self, path: &str) -> Result<Self> {
        Ok(Self(
            self.resolve(path, OFlags::DIRECTORY | OFlags::RDONLY)?,
        ))
    }

    pub fn search(&self, query: &str, cancelled: impl Fn() -> bool) -> Result<Vec<SearchHit>> {
        if query.trim().is_empty() || query.len() > 120 {
            return Err("Use um termo de pesquisa de até 120 bytes".into());
        }
        let query = query.trim().to_lowercase();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let mut pending = std::collections::VecDeque::from([(String::from("."), 0)]);
        let mut matches = Vec::new();
        let mut scanned = 0;
        while let Some((current, depth)) = pending.pop_front() {
            if cancelled() {
                return Err("Pesquisa cancelada".into());
            }
            if scanned >= 150 || matches.len() >= 250 || std::time::Instant::now() >= deadline {
                break;
            }
            scanned += 1;
            for entry in self.list(&current)? {
                let path = if current == "." {
                    entry.name.clone()
                } else {
                    format!("{current}/{}", entry.name)
                };
                if entry.directory && depth < 5 && pending.len() < 150 {
                    pending.push_back((path.clone(), depth + 1));
                }
                if entry.name.to_lowercase().contains(&query) && matches.len() < 250 {
                    matches.push(SearchHit { path, entry });
                }
            }
        }
        Ok(matches)
    }

    pub fn list(&self, path: &str) -> Result<Vec<Entry>> {
        self.list_entries(path, 500)
    }

    fn list_entries(&self, path: &str, accepted: usize) -> Result<Vec<Entry>> {
        let dir = self.resolve(path, OFlags::DIRECTORY | OFlags::RDONLY)?;
        let mut walker = rustix::fs::Dir::read_from(&dir)?;
        let mut results = Vec::new();
        for item in (&mut walker).take(5000) {
            let item = item?;
            let Ok(name) = item.file_name().to_str() else {
                continue;
            };
            if matches!(name, "." | "..") || !allowed(name) {
                continue;
            }
            let Ok(meta) = rustix::fs::statat(
                &dir,
                item.file_name(),
                rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
            ) else {
                continue;
            };
            let kind = rustix::fs::FileType::from_raw_mode(meta.st_mode);
            if !matches!(
                kind,
                rustix::fs::FileType::Directory | rustix::fs::FileType::RegularFile
            ) {
                continue;
            }
            results.push(Entry {
                name: name.into(),
                directory: kind == rustix::fs::FileType::Directory,
                hidden: name.starts_with('.'),
                ignored: None,
                size: meta.st_size as u64,
            });
            if results.len() == accepted {
                break;
            }
        }
        results.sort_by(|a, b| b.directory.cmp(&a.directory).then(a.name.cmp(&b.name)));
        Ok(results)
    }

    pub fn has_git_directory(&self) -> bool {
        self.git_open(".git", OFlags::PATH | OFlags::DIRECTORY)
            .is_ok()
    }

    pub fn browse(&self, path: &str, offset: usize) -> Result<Vec<Entry>> {
        use crate::git_ignore::{dir_rules, info_rules, is_ignored, join};
        if offset >= 5000 || !offset.is_multiple_of(500) {
            return Err("Página inválida".into());
        }
        let mut entries: Vec<_> = self
            .list_entries(path, 5000)?
            .into_iter()
            .skip(offset)
            .take(500)
            .collect();
        if !self.has_git_directory() {
            return Ok(entries);
        }
        let Ok(mut rules) = info_rules(self) else {
            return Ok(entries);
        };
        let mut current = String::from(".");
        let mut excluded = false;
        let mut components = Path::new(path).components().peekable();
        loop {
            match dir_rules(self, &current) {
                Ok(Some(rule)) => rules.push(rule),
                Ok(None) => {}
                Err(_) => return Ok(entries),
            }
            let Some(Component::Normal(component)) = components.next() else {
                break;
            };
            current = join(&current, &component.to_string_lossy());
            excluded |= is_ignored(&rules, &current, true);
            if excluded {
                break;
            }
        }
        for entry in &mut entries {
            entry.ignored =
                Some(excluded || is_ignored(&rules, &join(path, &entry.name), entry.directory));
        }
        Ok(entries)
    }

    pub fn preview(&self, path: &str) -> Result<String> {
        let (file, _) = self.text_file(path, LIMIT as u64)?;
        let mut bytes = Vec::new();
        file.take((LIMIT + 1) as u64).read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT || bytes.contains(&0) {
            return Err("Prévia textual indisponível".into());
        }
        Ok(String::from_utf8(bytes)?)
    }

    pub(crate) fn text_file(&self, path: &str, limit: u64) -> Result<(File, std::fs::Metadata)> {
        if !textual(path) {
            return Err("Formato sem prévia".into());
        }
        let handle = self.resolve(path, OFlags::PATH)?;
        let metadata = handle.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 || metadata.len() > limit {
            return Err("Arquivo especial, compartilhado ou acima de 256 KiB".into());
        }
        use std::os::fd::AsRawFd;
        // Reopen the pinned regular inode, never the original project pathname.
        let file = File::open(format!("/proc/self/fd/{}", handle.as_raw_fd()))?;
        Ok((file, metadata))
    }
}
pub(crate) fn textual(path: &str) -> bool {
    let p = Path::new(path);
    let name = p.file_name().and_then(|v| v.to_str()).unwrap_or_default();
    let ext = p
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(
        name,
        "README" | "LICENSE" | "Makefile" | "Dockerfile" | ".gitignore" | "go.mod"
    ) || [
        "md", "txt", "rs", "ts", "js", "tsx", "jsx", "svelte", "vue", "css", "html", "toml",
        "json", "yaml", "yml", "py", "go", "java", "c", "h", "cpp", "php", "rb", "xml",
    ]
    .contains(&ext.as_str())
}
