use devworkspace::{
    filesystem::{Entry, Root, SearchHit},
    git::GitRefs,
    inspection::{self, Stack, Tool},
    storage::{Catalog, Item, ProjectEdit, Store},
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, TryLockError,
        atomic::{AtomicUsize, Ordering},
    },
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

struct App {
    store: Arc<Mutex<Store>>,
    jobs: Arc<AtomicUsize>,
    generation: Arc<AtomicUsize>,
    picker: Arc<AtomicUsize>,
    external: Arc<AtomicUsize>,
}

struct Slot(Arc<AtomicUsize>);
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}

type Response<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn job<T: Send + 'static>(
    state: &App,
    f: impl FnOnce(Arc<Mutex<Store>>) -> Response<T> + Send + 'static,
) -> Response<T> {
    state
        .jobs
        .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < 2).then_some(n + 1)
        })
        .map_err(|_| "Duas operações estão em andamento".to_owned())?;
    let slot = Slot(state.jobs.clone());
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _slot = slot;
        f(store)
    })
    .await
    .map_err(err)?
}

fn with_store<T>(
    store: &Mutex<Store>,
    f: impl FnOnce(&mut Store) -> devworkspace::Result<T>,
) -> Response<T> {
    let mut guard = match store.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::WouldBlock) => return Err("Banco ocupado. Tente novamente".into()),
        Err(TryLockError::Poisoned(_)) => return Err("Armazenamento indisponível".into()),
    };
    f(&mut guard).map_err(err)
}

#[tauri::command]
async fn catalog(state: State<'_, App>) -> Response<Catalog> {
    job(&state, |s| with_store(&s, |s| s.catalog())).await
}

async fn pick(app: &AppHandle, state: &App) -> Response<Option<PathBuf>> {
    state
        .picker
        .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| "Um seletor de pastas já está aberto".to_owned())?;
    let _guard = Slot(state.picker.clone());
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let main = app
        .get_webview_window("main")
        .ok_or("Janela indisponível")?;
    app.dialog()
        .file()
        .set_parent(&main)
        .set_title("Selecionar pasta do projeto")
        .pick_folder(move |selected| {
            let _ = tx.send(selected.map(|p| p.into_path()));
        });
    tauri::async_runtime::spawn_blocking(move || rx.recv().map_err(err)?.transpose().map_err(err))
        .await
        .map_err(err)?
}

#[tauri::command]
async fn register(app: AppHandle, state: State<'_, App>, id: Option<i64>) -> Response<Option<i64>> {
    let Some(path) = pick(&app, &state).await? else {
        return Ok(None);
    };
    job(&state, move |s| {
        with_store(&s, |s| s.register(&path, id)).map(Some)
    })
    .await
}

#[tauri::command]
async fn edit(state: State<'_, App>, id: i64, project: ProjectEdit) -> Response<()> {
    job(&state, move |s| with_store(&s, |s| s.edit(id, project))).await
}
#[tauri::command]
async fn revoke(state: State<'_, App>, id: i64) -> Response<()> {
    job(&state, move |s| with_store(&s, |s| s.revoke(id))).await
}
#[tauri::command]
async fn remove(state: State<'_, App>, id: i64) -> Response<()> {
    job(&state, move |s| with_store(&s, |s| s.remove(id))).await
}
#[tauri::command]
async fn theme(state: State<'_, App>, value: String) -> Response<()> {
    job(&state, move |s| with_store(&s, |s| s.theme(&value))).await
}
#[tauri::command]
async fn save_item(state: State<'_, App>, item: Item) -> Response<()> {
    job(&state, move |s| with_store(&s, |s| s.save(item))).await
}
#[tauri::command]
async fn backup(state: State<'_, App>) -> Response<()> {
    job(&state, move |s| with_store(&s, |s| s.backup())).await
}

#[tauri::command]
async fn stack(state: State<'_, App>, id: i64) -> Response<Stack> {
    job(&state, move |s| {
        let (root, _) = with_store(&s, |s| {
            let root = s.root(id)?;
            s.touch(id)?;
            Ok(root)
        })?;
        inspection::stack(&root).map_err(err)
    })
    .await
}
#[tauri::command]
async fn git(state: State<'_, App>, id: i64) -> Response<Option<GitRefs>> {
    job(&state, move |s| {
        let (root, _) = with_store(&s, |s| s.root(id))?;
        let identity = root.identity().map_err(err)?;
        let report = root.git().map_err(err)?;
        let changed = report
            .as_ref()
            .map_or(Some(false), |report| report.status.summary());
        with_store(&s, |s| s.record_git(id, &identity, changed))?;
        Ok(report)
    })
    .await
}
#[tauri::command]
async fn entries(
    state: State<'_, App>,
    id: i64,
    path: String,
    offset: Option<usize>,
) -> Response<Vec<Entry>> {
    job(&state, move |s| {
        let (root, _) = with_store(&s, |s| s.root(id))?;
        root.browse(&path, offset.unwrap_or(0)).map_err(err)
    })
    .await
}
#[tauri::command]
async fn preview(state: State<'_, App>, id: i64, path: String) -> Response<String> {
    job(&state, move |s| {
        let (root, _) = with_store(&s, |s| s.root(id))?;
        root.preview(&path).map_err(err)
    })
    .await
}
#[tauri::command]
async fn tools(state: State<'_, App>) -> Response<Vec<Tool>> {
    job(&state, |_| Ok(inspection::tools())).await
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Files,
    Editor,
    Terminal,
}

#[tauri::command]
async fn open_external(state: State<'_, App>, id: i64, action: Action) -> Response<()> {
    state
        .external
        .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < 12).then_some(n + 1)
        })
        .map_err(|_| "Limite de programas externos em andamento".to_owned())?;
    let slot = Slot(state.external.clone());
    job(&state, move |s| {
        let (_root, path) = with_store(&s, |s| s.root(id))?;
        let mut command = match action {
            Action::Files => {
                let mut c = std::process::Command::new("/usr/bin/dolphin");
                c.arg(&path);
                c
            }
            Action::Editor => {
                let mut c = std::process::Command::new("/usr/bin/code");
                c.args(["--new-window", &path]);
                c
            }
            Action::Terminal => {
                let mut c = std::process::Command::new("/usr/bin/konsole");
                c.args(["--workdir", &path]);
                c
            }
        };
        let mut child = command
            .current_dir("/")
            .env("PATH", "/usr/bin")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(err)?;
        std::thread::spawn(move || {
            let _slot = slot;
            let _ = child.wait();
        });
        Ok(())
    })
    .await
}

#[derive(serde::Serialize)]
struct Candidate {
    key: usize,
    path: String,
}

struct Discovery(Mutex<Vec<(PathBuf, String)>>);

#[tauri::command]
async fn discover(app: AppHandle, state: State<'_, App>) -> Response<Vec<Candidate>> {
    let Some(base) = pick(&app, &state).await? else {
        return Ok(Vec::new());
    };
    let generation = state.generation.clone();
    let requested = generation.load(Ordering::Acquire);
    job(&state, move |_| {
        if std::env::var_os("HOME").is_some_and(|home| base == Path::new(&home))
            || base.components().count() < 3
        {
            return Err("Selecione uma pasta específica para a descoberta".into());
        }
        let root = Root::open(&base).map_err(err)?;
        let mut queue = std::collections::VecDeque::from([(base.clone(), 0)]);
        let mut found = Vec::new();
        let mut scanned = 0;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while let Some((path, depth)) = queue.pop_front() {
            if scanned >= 500 || found.len() >= 100 || std::time::Instant::now() > deadline {
                break;
            }
            scanned += 1;
            if generation.load(Ordering::Acquire) != requested {
                return Err("Descoberta cancelada".into());
            }
            let relative = path.strip_prefix(&base).map_err(err)?;
            let relative = if relative.as_os_str().is_empty() {
                "."
            } else {
                relative.to_str().ok_or("Caminho inválido")?
            };
            let Ok(root) = root.child(relative) else {
                continue;
            };
            let Ok(children) = root.list(".") else {
                continue;
            };
            if root.has_git_directory()
                || children.iter().any(|e| {
                    !e.directory
                        && matches!(
                            e.name.as_str(),
                            "package.json"
                                | "Cargo.toml"
                                | "go.mod"
                                | "pyproject.toml"
                                | "pom.xml"
                                | "composer.json"
                                | "Gemfile"
                                | "CMakeLists.txt"
                        )
                })
            {
                found.push((path.clone(), root.identity().map_err(err)?));
                continue;
            }
            if depth < 3 {
                queue.extend(
                    children
                        .into_iter()
                        .filter(|e| e.directory && !e.hidden)
                        .take(500usize.saturating_sub(queue.len()))
                        .map(|e| (path.join(e.name), depth + 1)),
                );
            }
        }
        let answer = found
            .iter()
            .enumerate()
            .map(|(key, (path, _))| Candidate {
                key,
                path: path.to_string_lossy().into(),
            })
            .collect();
        *app.state::<Discovery>().0.lock().map_err(err)? = found;
        Ok(answer)
    })
    .await
}

#[tauri::command]
async fn import(app: AppHandle, state: State<'_, App>, keys: Vec<usize>) -> Response<Vec<String>> {
    if keys.len() > 100 {
        return Err("Limite de 100 projetos".into());
    }
    job(&state, move |s| {
        let paths = std::mem::take(&mut *app.state::<Discovery>().0.lock().map_err(err)?);
        if keys.iter().any(|i| *i >= paths.len()) {
            return Err("Seleção expirada".into());
        }
        with_store(&s, |s| {
            let mut failures = Vec::new();
            for i in keys {
                let (path, id) = &paths[i];
                if s.register_checked(path, None, Some(id)).is_err() {
                    failures.push(path.to_string_lossy().into());
                }
            }
            Ok(failures)
        })
    })
    .await
}

#[tauri::command]
fn cancel(state: State<'_, App>) {
    state.generation.fetch_add(1, Ordering::AcqRel);
}

#[tauri::command]
async fn search_files(state: State<'_, App>, id: i64, query: String) -> Response<Vec<SearchHit>> {
    let generation = state.generation.clone();
    let requested = generation.load(Ordering::Acquire);
    job(&state, move |s| {
        let (root, _) = with_store(&s, |s| s.root(id))?;
        let results = root
            .search(&query, || generation.load(Ordering::Acquire) != requested)
            .map_err(err)?;
        with_store(&s, |s| s.root(id))?;
        Ok(results)
    })
    .await
}

#[tauri::command]
async fn availability(state: State<'_, App>) -> Response<Vec<i64>> {
    let generation = state.generation.clone();
    let requested = generation.load(Ordering::Acquire);
    job(&state, move |s| {
        let catalog = with_store(&s, |s| s.catalog())?;
        let mut missing = Vec::new();
        for project in catalog
            .projects
            .into_iter()
            .filter(|p| p.authorized && !p.archived)
        {
            if generation.load(Ordering::Acquire) != requested {
                return Err("Verificação cancelada".into());
            }
            let guard = s.try_lock().map_err(|_| "Banco ocupado")?;
            if guard.root(project.id).is_err() {
                missing.push(project.id);
            }
        }
        Ok(missing)
    })
    .await
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Discovery(Mutex::new(Vec::new())))
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let store = Store::open(&dir).map_err(|e| std::io::Error::other(e.to_string()))?;
            app.manage(App {
                store: Arc::new(Mutex::new(store)),
                jobs: Arc::new(AtomicUsize::new(0)),
                generation: Arc::new(AtomicUsize::new(0)),
                picker: Arc::new(AtomicUsize::new(0)),
                external: Arc::new(AtomicUsize::new(0)),
            });
            let window = &app.config().app.windows[0];
            tauri::WebviewWindowBuilder::from_config(app, window)?
                .on_navigation(|url| {
                    let app_url = url.scheme() == "tauri" && url.host_str() == Some("localhost");
                    let local_dev = cfg!(debug_assertions)
                        && !cfg!(feature = "custom-protocol")
                        && url.scheme() == "http"
                        && url.host_str() == Some("127.0.0.1")
                        && url.port() == Some(1420);
                    app_url || local_dev
                })
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            catalog,
            register,
            edit,
            revoke,
            remove,
            theme,
            save_item,
            backup,
            stack,
            git,
            entries,
            preview,
            tools,
            open_external,
            discover,
            import,
            search_files,
            availability,
            cancel
        ]);
    if let Err(e) = app.run(tauri::generate_context!()) {
        eprintln!("DevWorkspace: {e}");
        std::process::exit(1);
    }
}
