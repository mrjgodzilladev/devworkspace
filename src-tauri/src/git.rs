use crate::{Result, filesystem::Root};
use rustix::fs::{Mode, OFlags, ResolveFlags, openat2};
use serde::Serialize;
use std::{fs::File, io::Read, os::unix::fs::MetadataExt};

const LIMIT: usize = 256 * 1024;
type References = std::collections::BTreeMap<String, String>;

#[derive(Serialize)]
pub struct Commit {
    pub oid: String,
    pub author: String,
    pub time: Option<i64>,
    pub subject: String,
}

#[derive(Serialize)]
pub struct GitRefs {
    pub branch: Option<String>,
    pub detached: bool,
    pub head: Option<String>,
    pub branches: Vec<String>,
    pub remote_refs: Vec<(String, String)>,
    pub refs_limited: bool,
    pub unborn: bool,
    pub commits: Vec<Commit>,
    pub history_limited: bool,
    pub status: crate::git_status::Status,
}

impl Root {
    pub(crate) fn git_open(&self, path: &str, flags: OFlags) -> Result<File> {
        Ok(openat2(
            &self.0,
            path,
            flags | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
        )?
        .into())
    }

    pub(crate) fn git_file(&self, path: &str, limit: usize) -> Result<File> {
        let file = self.git_open(path, OFlags::PATH)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.nlink() != 1 || meta.len() > limit as u64 {
            return Err("Metadado Git inválido".into());
        }
        use std::os::fd::AsRawFd;
        Ok(File::open(format!("/proc/self/fd/{}", file.as_raw_fd()))?)
    }

    fn git_text(&self, path: &str, limit: usize) -> Result<String> {
        let mut bytes = Vec::new();
        self.git_file(path, limit)?
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err("Metadado Git acima do limite".into());
        }
        Ok(String::from_utf8(bytes)?)
    }

    fn history(&self, mut next: Option<String>) -> (Vec<Commit>, bool) {
        let mut commits = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while let Some(oid) = next.take() {
            if commits.len() == 100
                || std::time::Instant::now() >= deadline
                || !seen.insert(oid.clone())
            {
                return (commits, true);
            }
            match self.loose_commit(&oid) {
                Ok((commit, parent)) => {
                    commits.push(commit);
                    next = parent;
                }
                Err(_) => return (commits, true),
            }
        }
        (commits, false)
    }

    pub(crate) fn loose_object(&self, oid: &str, kind: &str) -> Result<Vec<u8>> {
        if !object_id(oid) {
            return Err("Identificador Git inválido".into());
        }
        let limit = 512 * 1024;
        let file = self.git_file(&format!(".git/objects/{}/{}", &oid[..2], &oid[2..]), limit)?;
        let mut bytes = Vec::new();
        flate2::read::ZlibDecoder::new(file.take((limit + 1) as u64))
            .take((limit + 1) as u64)
            .read_to_end(&mut bytes)?;
        let separator = bytes
            .iter()
            .position(|byte| *byte == 0)
            .ok_or("Objeto inválido")?;
        let (actual, size) = std::str::from_utf8(&bytes[..separator])?
            .split_once(' ')
            .ok_or("Objeto inválido")?;
        if actual != kind
            || bytes.len() > limit
            || size.parse::<usize>()? != bytes.len() - separator - 1
        {
            return Err("Tipo ou tamanho de objeto Git inválido".into());
        }
        Ok(bytes.split_off(separator + 1))
    }

    fn loose_commit(&self, oid: &str) -> Result<(Commit, Option<String>)> {
        let bytes = self.loose_object(oid, "commit")?;
        let body = String::from_utf8_lossy(&bytes);
        let (headers, message) = body.split_once("\n\n").ok_or("Commit inválido")?;
        let parent = headers
            .lines()
            .find_map(|line| line.strip_prefix("parent "))
            .filter(|value| object_id(value))
            .map(str::to_owned);
        let author = headers
            .lines()
            .find_map(|line| line.strip_prefix("author "))
            .ok_or("Autor indisponível")?;
        let (name, date) = author.rsplit_once("> ").ok_or("Autor inválido")?;
        let name = name
            .split(" <")
            .next()
            .unwrap_or_default()
            .chars()
            .take(160)
            .collect();
        let time = date
            .split_whitespace()
            .next()
            .and_then(|value| value.parse::<i64>().ok())
            .filter(|time| (0..=253_402_300_799).contains(time));
        let subject = message
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .take(240)
            .collect();
        Ok((
            Commit {
                oid: oid.into(),
                author: name,
                time,
                subject,
            },
            parent,
        ))
    }

    fn references(&self, namespace: &str) -> Result<(References, bool)> {
        let mut refs = References::new();
        let mut limited = false;
        let packed = self.git_text(".git/packed-refs", LIMIT);
        if let Err(error) = &packed {
            limited = error.downcast_ref::<rustix::io::Errno>() != Some(&rustix::io::Errno::NOENT);
        }
        if let Ok(packed) = packed {
            for line in packed.lines() {
                if let Some((oid, name)) = line.split_once(' ')
                    && object_id(oid)
                    && let Some(branch) = name
                        .strip_prefix(namespace)
                        .and_then(|name| name.strip_prefix('/'))
                        .filter(|branch| branch_name(branch))
                {
                    refs.insert(branch.to_owned(), oid.to_owned());
                }
                if refs.len() >= 500 {
                    limited = true;
                    break;
                }
            }
        }
        let mut pending = vec![String::new()];
        let mut visited = 0;
        while let Some(prefix) = pending.pop() {
            if visited >= 1000 {
                limited = true;
                break;
            }
            let path = format!(".git/{namespace}/{prefix}");
            let dir = match self.git_open(&path, OFlags::RDONLY | OFlags::DIRECTORY) {
                Ok(dir) => dir,
                Err(error) => {
                    limited |= error.downcast_ref::<rustix::io::Errno>()
                        != Some(&rustix::io::Errno::NOENT);
                    continue;
                }
            };
            for entry in rustix::fs::Dir::read_from(&dir)? {
                visited += 1;
                if visited > 1000 {
                    limited = true;
                    break;
                }
                let entry = entry?;
                let Ok(name) = entry.file_name().to_str() else {
                    continue;
                };
                if !branch_name(name) {
                    continue;
                }
                let full = format!("{prefix}{name}");
                let metadata = rustix::fs::statat(
                    &dir,
                    entry.file_name(),
                    rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
                )?;
                match rustix::fs::FileType::from_raw_mode(metadata.st_mode) {
                    rustix::fs::FileType::Directory if full.matches('/').count() < 12 => {
                        pending.push(format!("{full}/"))
                    }
                    rustix::fs::FileType::RegularFile => {
                        match self.git_text(&format!(".git/{namespace}/{full}"), 128) {
                            Ok(content) if object_id(content.trim_end()) => {
                                if refs.len() < 500 || refs.contains_key(&full) {
                                    refs.insert(full, content.trim_end().into());
                                } else {
                                    limited = true;
                                }
                            }
                            // A loose ref takes precedence even when this reader cannot resolve it.
                            _ => {
                                refs.remove(&full);
                                limited = true;
                            }
                        }
                    }
                    rustix::fs::FileType::Directory | rustix::fs::FileType::Symlink => {
                        limited = true
                    }
                    _ => {}
                }
            }
            if visited > 1000 {
                break;
            }
        }
        Ok((refs, limited))
    }

    pub fn git(&self) -> Result<Option<GitRefs>> {
        let dotgit = match self.git_open(".git", OFlags::PATH) {
            Ok(fd) => fd,
            Err(e) if e.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT) => {
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        if !dotgit.metadata()?.is_dir() {
            return Err("Metadados Git externos ou formato Git indisponível".into());
        }
        let head = self.git_text(".git/HEAD", 1024)?;
        let head = head.trim_end();
        let (refs, local_limited) = self.references("refs/heads")?;
        let (remote_refs, remote_limited) = self.references("refs/remotes")?;
        let remote_refs = remote_refs.into_iter().collect();
        let refs_limited = local_limited || remote_limited;
        if let Some(branch) = head
            .strip_prefix("ref: refs/heads/")
            .filter(|s| branch_name(s))
        {
            let head = match self.git_text(&format!(".git/refs/heads/{branch}"), 128) {
                Ok(value) if object_id(value.trim_end()) => Some(value.trim_end().to_owned()),
                Err(error)
                    if error.downcast_ref::<rustix::io::Errno>()
                        == Some(&rustix::io::Errno::NOENT) =>
                {
                    refs.get(branch).cloned()
                }
                _ => return Err("A referência local de HEAD não pôde ser resolvida".into()),
            };
            if head.is_none() && local_limited {
                return Err("A inspeção parcial não permite resolver HEAD".into());
            }
            let status = crate::git_status::inspect(self, head.as_deref());
            let (commits, history_limited) = self.history(head.clone());
            return Ok(Some(GitRefs {
                branch: Some(branch.into()),
                detached: false,
                unborn: head.is_none(),
                head,
                commits,
                history_limited,
                status,
                branches: refs.into_keys().collect(),
                remote_refs,
                refs_limited,
            }));
        }
        if !object_id(head) {
            return Err("HEAD inválido ou formato de referência não suportado".into());
        }
        let (commits, history_limited) = self.history(Some(head.into()));
        Ok(Some(GitRefs {
            branch: None,
            status: crate::git_status::inspect(self, Some(head)),
            commits,
            history_limited,
            detached: true,
            head: Some(head.into()),
            branches: refs.into_keys().collect(),
            remote_refs,
            refs_limited,
            unborn: false,
        }))
    }
}

fn object_id(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn branch_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 240
        && !s.contains("..")
        && s.split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
}
