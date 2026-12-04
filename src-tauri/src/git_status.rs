use crate::{
    Result,
    filesystem::{Root, allowed},
};
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    os::unix::fs::MetadataExt,
    time::{Duration, Instant},
};

const INDEX_LIMIT: usize = 4 * 1024 * 1024;
const FILE_LIMIT: u64 = 512 * 1024;
const HASH_BUDGET: u64 = 16 * 1024 * 1024;
const PATH_LIMIT: usize = 6_000;

#[derive(Serialize)]
pub struct Change {
    path: String,
    staged: Option<&'static str>,
    working: Option<&'static str>,
}

#[derive(Default, Serialize)]
pub struct Status {
    changes: Vec<Change>,
    limits: Vec<&'static str>,
}

impl Status {
    pub fn summary(&self) -> Option<bool> {
        if !self.changes.is_empty() {
            Some(true)
        } else if self.limits.len() == 1 {
            Some(false)
        } else {
            None
        }
    }
}

#[derive(Clone, Eq, PartialEq)]
struct Version {
    oid: [u8; 20],
    mode: u32,
}

struct Tracked {
    version: Version,
    conflict: bool,
    skip_working: bool,
}

pub(crate) fn inspect(root: &Root, head: Option<&str>) -> Status {
    let mut status = Status {
        changes: Vec::new(),
        limits: vec!["A comparação usa bytes locais e regras de exclusão do aplicativo."],
    };
    if head.is_some_and(|value| value.len() != 40) {
        status
            .limits
            .push("Status de repositórios SHA-256 indisponível.");
        return status;
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    let index = match read_index(root) {
        Ok(index) => index,
        Err(_) => {
            status
                .limits
                .push("Índice incompatível, corrompido ou acima do limite.");
            return status;
        }
    };
    let baseline = match head.map(|oid| read_tree(root, oid, deadline)).transpose() {
        Ok(value) => value.or_else(|| Some(BTreeMap::new())),
        Err(_) => {
            status
                .limits
                .push("Staging parcial. A árvore de HEAD está indisponível para leitura.");
            None
        }
    };
    let mut paths: BTreeSet<_> = index.keys().collect();
    if let Some(base) = &baseline {
        paths.extend(base.keys());
    }
    let mut budget = HASH_BUDGET;
    let mut incomplete = false;
    for path in paths {
        if Instant::now() >= deadline || status.changes.len() >= 500 {
            incomplete = true;
            break;
        }
        let tracked = index.get(path);
        let staged = if tracked.is_some_and(|value| value.conflict) {
            Some("Conflito")
        } else {
            baseline
                .as_ref()
                .and_then(|base| match (base.get(path), tracked) {
                    (None, Some(_)) => Some("Adicionado"),
                    (Some(_), None) => Some("Removido"),
                    (Some(prior), Some(next)) if prior != &next.version => Some("Modificado"),
                    _ => None,
                })
        };
        let working = tracked.and_then(|entry| {
            if entry.conflict
                || entry.skip_working
                || !matches!(entry.version.mode, 0o100644 | 0o100755)
            {
                incomplete = true;
                return None;
            }
            match compare(root, path, &entry.version, &mut budget) {
                Ok(change) => change,
                Err(_) => {
                    incomplete = true;
                    None
                }
            }
        });
        if staged.is_some() || working.is_some() {
            status.changes.push(Change {
                path: path.clone(),
                staged,
                working,
            });
        }
    }
    if incomplete {
        status
            .limits
            .push("Parte dos arquivos excede os limites ou não é elegível para comparação.");
    }
    let mut scan = Untracked {
        root,
        index: &index,
        deadline,
        visited: 0,
        changes: &mut status.changes,
    };
    if untracked(&mut scan).is_err() {
        status
            .limits
            .push("Enumeração de arquivos não rastreados parcial ou indisponível.");
    }
    status.changes.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    status
}

struct Untracked<'a> {
    root: &'a Root,
    index: &'a BTreeMap<String, Tracked>,
    deadline: Instant,
    visited: usize,
    changes: &'a mut Vec<Change>,
}

fn untracked(scan: &mut Untracked<'_>) -> Result<()> {
    let mut rules = crate::git_ignore::info_rules(scan.root)?;
    scan.walk(".", &mut rules, 0)
}

impl Untracked<'_> {
    fn walk(
        &mut self,
        directory: &str,
        rules: &mut Vec<ignore::gitignore::Gitignore>,
        depth: usize,
    ) -> Result<()> {
        use crate::git_ignore::{dir_rules, is_ignored, join};
        if self.visited >= 150
            || depth > 12
            || self.changes.len() >= 500
            || Instant::now() >= self.deadline
        {
            return Err("Limite da inspeção atingido".into());
        }
        self.visited += 1;
        let local = dir_rules(self.root, directory)?;
        let has_local = local.is_some();
        if let Some(rule) = local {
            rules.push(rule);
        }
        let entries = self.root.list(directory)?;
        let bounded = entries.len() >= 500;
        for entry in entries {
            if self.changes.len() >= 500 || Instant::now() >= self.deadline {
                return Err("Limite da inspeção atingido".into());
            }
            let path = join(directory, &entry.name);
            if is_ignored(rules, &path, entry.directory) {
                continue;
            }
            if entry.directory && self.index.contains_key(&path) {
                continue;
            }
            if entry.directory {
                self.walk(&path, rules, depth + 1)?;
            } else if !self.index.contains_key(&path) {
                self.changes.push(Change {
                    path,
                    staged: None,
                    working: Some("Não rastreado"),
                });
            }
        }
        if has_local {
            rules.pop();
        }
        if bounded {
            return Err("Limite de entradas atingido".into());
        }
        Ok(())
    }
}

fn word(data: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_be_bytes(
        data.get(at..at + 4)
            .ok_or("Campo Git truncado")?
            .try_into()?,
    ))
}

fn approved(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 4096
        && path.split('/').all(|part| {
            !matches!(part, "" | "." | "..") && allowed(part) && !part.chars().any(char::is_control)
        })
}

fn read_index(root: &Root) -> Result<BTreeMap<String, Tracked>> {
    let mut index = BTreeMap::new();
    let file = match root.git_file(".git/index", INDEX_LIMIT) {
        Ok(file) => file,
        Err(error)
            if error.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT) =>
        {
            return Ok(index);
        }
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take((INDEX_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() < 32 || bytes.len() > INDEX_LIMIT || bytes.get(..4) != Some(b"DIRC") {
        return Err("Cabeçalho de índice inválido".into());
    }
    let version = word(&bytes, 4)?;
    let count = word(&bytes, 8)? as usize;
    if !matches!(version, 2 | 3) || count > PATH_LIMIT {
        return Err("Versão ou tamanho do índice não suportado".into());
    }
    let payload = bytes.len() - 20;
    if Sha1::digest(&bytes[..payload]).as_slice() != &bytes[payload..] {
        return Err("Checksum de índice inválido".into());
    }
    let bytes = &bytes[..payload];
    let mut at = 12;
    for _ in 0..count {
        let entry = bytes.get(at..).ok_or("Entrada de índice truncada")?;
        let flags = u16::from_be_bytes(
            entry
                .get(60..62)
                .ok_or("Entrada de índice truncada")?
                .try_into()?,
        );
        let extended = flags & 0x4000 != 0;
        if extended && version == 2 {
            return Err("Flags não suportadas".into());
        }
        let offset = if extended { 64 } else { 62 };
        let path = entry.get(offset..).ok_or("Caminho de índice truncado")?;
        let end = path
            .iter()
            .take(4097)
            .position(|byte| *byte == 0)
            .ok_or("Caminho de índice inválido")?;
        let size = (offset + end + 1).next_multiple_of(8);
        at += size;
        if at > bytes.len() {
            return Err("Entrada de índice truncada".into());
        }
        let Ok(path) = std::str::from_utf8(&path[..end]) else {
            continue;
        };
        if !approved(path) {
            continue;
        }
        let mode = word(entry, 24)?;
        if mode == 0o040000 {
            return Err("Índice sparse não suportado".into());
        }
        let conflict = flags & 0x3000 != 0;
        index.insert(
            path.into(),
            Tracked {
                version: Version {
                    oid: entry[40..60].try_into()?,
                    mode,
                },
                conflict,
                skip_working: extended && entry[62] & 0x60 != 0,
            },
        );
    }
    while at < bytes.len() {
        let signature = *bytes.get(at).ok_or("Extensão de índice inválida")?;
        if !signature.is_ascii_uppercase() {
            return Err("Extensão obrigatória de índice não suportada".into());
        }
        at += 8 + word(bytes, at + 4)? as usize;
        if at > bytes.len() {
            return Err("Extensão de índice truncada".into());
        }
    }
    Ok(index)
}

fn read_tree(root: &Root, head: &str, deadline: Instant) -> Result<BTreeMap<String, Version>> {
    let object = root.loose_object(head, "commit")?;
    let line = object
        .split(|byte| *byte == b'\n')
        .next()
        .ok_or("Commit inválido")?;
    let tree = std::str::from_utf8(line)?
        .strip_prefix("tree ")
        .ok_or("Árvore ausente")?;
    let mut queue = vec![(tree.to_owned(), String::new(), 0)];
    let mut files = BTreeMap::new();
    let mut visited = 0;
    while let Some((oid, prefix, depth)) = queue.pop() {
        if Instant::now() >= deadline {
            return Err("Prazo de leitura da árvore atingido".into());
        }
        let object = root.loose_object(&oid, "tree")?;
        let mut data = object.as_slice();
        while !data.is_empty() {
            visited += 1;
            if visited > PATH_LIMIT {
                return Err("Árvore acima do limite".into());
            }
            let space = data
                .iter()
                .take(8)
                .position(|b| *b == b' ')
                .ok_or("Modo inválido")?;
            let mode = u32::from_str_radix(std::str::from_utf8(&data[..space])?, 8)?;
            let rest = &data[space + 1..];
            let end = rest
                .iter()
                .take(256)
                .position(|b| *b == 0)
                .ok_or("Nome inválido")?;
            let oid: [u8; 20] = rest
                .get(end + 1..end + 21)
                .ok_or("Árvore truncada")?
                .try_into()?;
            data = &rest[end + 21..];
            let Ok(name) = std::str::from_utf8(&rest[..end]) else {
                continue;
            };
            if name.contains('/') || !approved(name) {
                continue;
            }
            let path = format!("{prefix}{name}");
            if mode == 0o040000 {
                if depth >= 20 {
                    return Err("Árvore excede a profundidade máxima".into());
                }
                let hex = oid
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>();
                queue.push((hex, format!("{path}/"), depth + 1));
            } else {
                files.insert(path, Version { oid, mode });
            }
        }
    }
    Ok(files)
}

fn compare(
    root: &Root,
    path: &str,
    version: &Version,
    budget: &mut u64,
) -> Result<Option<&'static str>> {
    let (file, metadata) = match root.text_file(path, FILE_LIMIT.min(*budget)) {
        Ok(opened) => opened,
        Err(error)
            if error.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT) =>
        {
            return Ok(Some("Removido"));
        }
        Err(error) => return Err(error),
    };
    let mut hash = Sha1::new();
    hash.update(format!("blob {}\0", metadata.len()).as_bytes());
    let mut content = Vec::new();
    file.take(metadata.len() + 1).read_to_end(&mut content)?;
    let read = content.len() as u64;
    hash.update(content);
    *budget = budget.saturating_sub(read);
    if read != metadata.len() {
        return Err("Arquivo alterado durante a leitura".into());
    }
    let executable = metadata.mode() & 0o100 != 0;
    Ok(
        (hash.finalize().as_slice() != version.oid || executable != (version.mode == 0o100755))
            .then_some("Modificado"),
    )
}
