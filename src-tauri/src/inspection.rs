use crate::filesystem::Root;
use serde::Serialize;
use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Serialize)]
pub struct Evidence {
    pub category: &'static str,
    pub source: String,
    pub detail: String,
}

#[derive(Serialize)]
pub struct Requirement {
    pub tool: &'static str,
    pub source: &'static str,
    pub value: String,
}

#[derive(Serialize)]
pub struct Stack {
    pub evidence: Vec<Evidence>,
    pub requirements: Vec<Requirement>,
    pub technologies: Vec<[&'static str; 2]>,
    pub scripts: Vec<String>,
    pub warnings: Vec<&'static str>,
}

pub fn stack(root: &Root) -> crate::Result<Stack> {
    let entries = root.list(".")?;
    let has = |name| entries.iter().any(|e| !e.directory && e.name == name);
    let mut evidence = Vec::new();
    let mut requirements = Vec::new();
    for entry in &entries {
        let category = match (entry.directory, entry.name.as_str()) {
            (true, "tests" | "test" | "__tests__") => "Estrutura de testes",
            (
                false,
                "package.json" | "Cargo.toml" | "go.mod" | "pyproject.toml" | "requirements.txt",
            ) => "Manifest",
            (
                false,
                "package-lock.json"
                | "npm-shrinkwrap.json"
                | "pnpm-lock.yaml"
                | "yarn.lock"
                | "bun.lock"
                | "bun.lockb"
                | "uv.lock"
                | "poetry.lock"
                | "Cargo.lock"
                | "go.sum",
            ) => "Lockfile ou somas",
            (false, "README" | "README.md" | "README.rst" | "README.txt") | (true, "docs") => {
                "Documentação"
            }
            (false, "LICENSE" | "LICENSE.md" | "LICENSE.txt" | "COPYING") => "Licença",
            (
                false,
                "tsconfig.json" | "Makefile" | "Taskfile.yml" | "vite.config.ts" | "vite.config.js"
                | "CMakeLists.txt",
            ) => "Configuração",
            (
                false,
                "Dockerfile"
                | "compose.yml"
                | "compose.yaml"
                | "docker-compose.yml"
                | "docker-compose.yaml",
            ) => "Docker",
            (false, "index.html") => "Entrada HTML",
            _ => continue,
        };
        evidence.push(Evidence {
            category,
            source: entry.name.clone(),
            detail: "Entrada observada".into(),
        });
    }
    if let Ok(workflows) = root.list(".github/workflows") {
        for entry in workflows
            .into_iter()
            .filter(|entry| {
                !entry.directory && (entry.name.ends_with(".yml") || entry.name.ends_with(".yaml"))
            })
            .take(40)
        {
            evidence.push(Evidence {
                category: "Workflow",
                source: format!(".github/workflows/{}", entry.name),
                detail: "Arquivo YAML observado".into(),
            });
        }
    }
    let mut technologies = Vec::new();
    for (manifest, category, name) in [
        ("package.json", "Runtime", "Node.js"),
        ("tsconfig.json", "Linguagem", "TypeScript"),
        ("pyproject.toml", "Linguagem", "Python"),
        ("requirements.txt", "Linguagem", "Python"),
        ("go.mod", "Linguagem", "Go"),
        ("Cargo.toml", "Linguagem", "Rust"),
        ("pom.xml", "Linguagem", "Java"),
        ("build.gradle", "Linguagem", "Java"),
        ("composer.json", "Linguagem", "PHP"),
        ("Gemfile", "Linguagem", "Ruby"),
        ("CMakeLists.txt", "Ferramenta", "CMake"),
        ("Dockerfile", "Infraestrutura", "Docker"),
        ("compose.yml", "Infraestrutura", "Docker Compose"),
        ("compose.yaml", "Infraestrutura", "Docker Compose"),
        ("docker-compose.yml", "Infraestrutura", "Docker Compose"),
        ("docker-compose.yaml", "Infraestrutura", "Docker Compose"),
        ("pnpm-lock.yaml", "Dependências", "pnpm"),
        ("yarn.lock", "Dependências", "Yarn"),
        ("package-lock.json", "Dependências", "npm"),
        ("uv.lock", "Dependências", "uv"),
    ] {
        if has(manifest) && !technologies.contains(&[category, name]) {
            technologies.push([category, name]);
        }
    }
    for (suffix, name) in [
        (".js", "JavaScript"),
        (".ts", "TypeScript"),
        (".c", "C"),
        (".cpp", "C++"),
        (".py", "Python"),
        (".rs", "Rust"),
        (".go", "Go"),
        (".html", "HTML"),
    ] {
        if entries
            .iter()
            .any(|e| !e.directory && e.name.ends_with(suffix))
            && !technologies.contains(&["Linguagem", name])
        {
            technologies.push(["Linguagem", name]);
        }
    }
    let mut scripts = Vec::new();
    let mut warnings = Vec::new();
    if has("package.json") {
        let package = root
            .preview("package.json")
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
        if let Some(package) = package.filter(|p| p.is_object()) {
            for (key, label) in [
                ("react", "React"),
                ("vue", "Vue"),
                ("svelte", "Svelte"),
                ("next", "Next.js"),
            ] {
                if ["dependencies", "devDependencies"]
                    .iter()
                    .any(|section| package[section].get(key).is_some())
                {
                    technologies.push(["Framework", label]);
                    evidence.push(Evidence {
                        category: "Dependência declarada",
                        source: "package.json".into(),
                        detail: label.into(),
                    });
                }
            }
            for (key, tool, source) in [
                ("node", "Node.js", "package.json · engines.node"),
                ("npm", "npm", "package.json · engines.npm"),
            ] {
                if let Some(value) = package["engines"][key].as_str().and_then(requirement_value) {
                    requirements.push(Requirement {
                        tool,
                        source,
                        value,
                    });
                }
            }
            if let Some(map) = package["scripts"].as_object() {
                scripts.extend(
                    map.iter()
                        .filter(|(key, value)| {
                            !key.is_empty()
                                && key.len() <= 80
                                && !key.starts_with('-')
                                && key
                                    .bytes()
                                    .all(|b| b.is_ascii_alphanumeric() || b"_:-".contains(&b))
                                && value.is_string()
                        })
                        .take(100)
                        .map(|(key, _)| format!("npm run {key}")),
                );
            }
        } else {
            warnings.push("package.json indisponível ou inválido");
        }
    }
    for (manifest, command) in [
        ("Makefile", "make"),
        ("Taskfile.yml", "task --list"),
        ("Cargo.toml", "cargo build"),
        ("go.mod", "go build ./..."),
    ] {
        if has(manifest) {
            scripts.push(command.into());
        }
    }
    for (file, tool, prefix) in [
        ("go.mod", "Go", "go "),
        ("Cargo.toml", "Rust", "rust-version"),
        ("pyproject.toml", "Python", "requires-python"),
    ] {
        if !has(file) {
            continue;
        }
        let Ok(text) = root.preview(file) else {
            continue;
        };
        let value = if file == "go.mod" {
            text.lines()
                .filter_map(|line| line.trim().strip_prefix(prefix))
                .find_map(|line| {
                    line.split_ascii_whitespace()
                        .next()
                        .and_then(requirement_value)
                })
        } else {
            let table = if file == "Cargo.toml" {
                "package"
            } else {
                "project"
            };
            text.parse::<toml::Table>().ok().and_then(|manifest| {
                manifest
                    .get(table)?
                    .get(prefix)?
                    .as_str()
                    .and_then(requirement_value)
            })
        };
        if let Some(value) = value {
            requirements.push(Requirement {
                tool,
                source: file,
                value,
            });
        }
    }
    Ok(Stack {
        evidence,
        requirements,
        technologies,
        scripts,
        warnings,
    })
}

fn requirement_value(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()
        && value.len() <= 96
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b" .<>=!~^,*|+-_".contains(&byte)))
    .then(|| value.to_owned())
}

#[derive(Serialize)]
pub struct Tool {
    pub name: &'static str,
    pub path: Option<String>,
    pub version: Option<String>,
    pub error: Option<&'static str>,
    pub checked: u64,
    pub installation: &'static str,
}

pub fn tools() -> Vec<Tool> {
    [
        ("Git", "git", &["--version"][..], "pacman -S git"),
        ("Node.js", "node", &["--version"], "pacman -S nodejs"),
        ("npm", "npm", &["--version"], "pacman -S npm"),
        ("pnpm", "pnpm", &["--version"], "pacman -S pnpm"),
        ("Yarn", "yarn", &["--version"], "pacman -S yarn"),
        ("Python", "python", &["--version"], "pacman -S python"),
        ("uv", "uv", &["--version"], "pacman -S uv"),
        ("Go", "go", &["version"], "pacman -S go"),
        ("Rust", "rustc", &["--version"], "https://rustup.rs"),
        ("Cargo", "cargo", &["--version"], "https://rustup.rs"),
        ("GCC", "gcc", &["--version"], "pacman -S gcc"),
        ("Docker", "docker", &["--version"], "pacman -S docker"),
        (
            "Docker Compose",
            "docker-compose",
            &["--version"],
            "pacman -S docker-compose",
        ),
        (
            "VSCode",
            "code",
            &["--version"],
            "https://code.visualstudio.com",
        ),
        (
            "Codex",
            "codex",
            &["--version"],
            "https://developers.openai.com/codex",
        ),
    ]
    .into_iter()
    .map(|(name, binary, args, installation)| {
        let path = format!("/usr/bin/{binary}");
        let present = Path::new(&path).is_file();
        let result = present.then(|| version(&path, args));
        Tool {
            name,
            path: present.then_some(path),
            version: result.as_ref().and_then(|r| r.as_ref().ok().cloned()),
            error: result.and_then(|r| r.err()),
            checked: now(),
            installation,
        }
    })
    .collect()
}

fn version(path: &str, args: &[&str]) -> std::result::Result<String, &'static str> {
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    use rustix::process::{Pid, Signal, kill_process_group};
    use std::{io::Read, os::unix::process::CommandExt};
    let mut child = Command::new(path)
        .args(args)
        .process_group(0)
        .env_clear()
        .env("PATH", "/usr/bin")
        .env("HOME", "/nonexistent")
        .env("LANG", "C")
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "Falha ao iniciar")?;
    let deadline = Instant::now() + Duration::from_millis(800);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let mut bytes = Vec::new();
                let stdout = child.stdout.take().ok_or("Saída indisponível")?;
                let flags = fcntl_getfl(&stdout).map_err(|_| "Falha na saída")?;
                fcntl_setfl(&stdout, flags | OFlags::NONBLOCK).map_err(|_| "Falha na saída")?;
                match stdout.take(512).read_to_end(&mut bytes) {
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => return Err("Falha na saída"),
                }
                return String::from_utf8_lossy(&bytes)
                    .lines()
                    .next()
                    .filter(|v| !v.trim().is_empty())
                    .map(str::to_owned)
                    .ok_or("Versão indisponível");
            }
            Ok(Some(_)) => return Err("Consulta falhou"),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                if let Some(pid) = Pid::from_raw(child.id() as i32) {
                    let _ = kill_process_group(pid, Signal::KILL);
                }
                let _ = child.kill();
                let _ = child.wait();
                return Err("Tempo limite atingido");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_probe_terminates_when_deadline_expires() {
        let started = Instant::now();
        let result = version("/usr/bin/sleep", &["10"]);
        assert_eq!(result, Err("Tempo limite atingido"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
