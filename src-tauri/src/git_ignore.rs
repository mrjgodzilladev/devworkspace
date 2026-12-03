use crate::{Result, filesystem::Root};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::{io::Read, path::Path};

const RULE_BYTES: usize = 64 * 1024;

pub(crate) fn info_rules(root: &Root) -> Result<Vec<Gitignore>> {
    let source = match root.git_file(".git/info/exclude", RULE_BYTES) {
        Ok(file) => {
            let mut source = String::new();
            file.take((RULE_BYTES + 1) as u64)
                .read_to_string(&mut source)?;
            if source.len() > RULE_BYTES {
                return Err("Git exclude acima do limite".into());
            }
            Some(source)
        }
        Err(error)
            if error.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT) =>
        {
            None
        }
        Err(error) => return Err(error),
    };
    Ok(source
        .map(|s| build(".", &s))
        .transpose()?
        .into_iter()
        .collect())
}

pub(crate) fn dir_rules(root: &Root, directory: &str) -> Result<Option<Gitignore>> {
    let name = join(directory, ".gitignore");
    let (file, _) = match root.text_file(&name, RULE_BYTES as u64) {
        Ok(value) => value,
        Err(error)
            if error.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    let mut source = String::new();
    file.take((RULE_BYTES + 1) as u64)
        .read_to_string(&mut source)?;
    if source.len() > RULE_BYTES {
        return Err("Gitignore acima do limite".into());
    }
    build(directory, &source).map(Some)
}

fn build(directory: &str, source: &str) -> Result<Gitignore> {
    let base = if directory == "." {
        Path::new("/").to_path_buf()
    } else {
        Path::new("/").join(directory)
    };
    let mut builder = GitignoreBuilder::new(base);
    for (index, line) in source.lines().enumerate() {
        if index >= 512 || line.len() > 1024 {
            return Err("Regras Git acima do limite".into());
        }
        builder.add_line(None, line)?;
    }
    Ok(builder.build()?)
}

pub(crate) fn is_ignored(rules: &[Gitignore], path: &str, directory: bool) -> bool {
    let candidate = Path::new("/").join(path);
    rules
        .iter()
        .rev()
        .map(|rules| rules.matched(&candidate, directory))
        .find(|result| !result.is_none())
        .is_some_and(|result| result.is_ignore())
}

pub(crate) fn join(directory: &str, name: &str) -> String {
    if directory == "." {
        name.into()
    } else {
        format!("{directory}/{name}")
    }
}
