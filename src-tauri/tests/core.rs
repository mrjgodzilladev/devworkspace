use devworkspace::{
    filesystem::Root,
    inspection,
    storage::{Item, ProjectEdit, Store},
};
use std::{fs, io::Write, os::unix::fs::symlink};
use tempfile::tempdir;

#[test]
fn catalog_identity_authorization_and_persistence() {
    let temp = tempdir().unwrap();
    let data = temp.path().join("data");
    let project = temp.path().join("project");
    fs::create_dir(&project).unwrap();
    let mut store = Store::open(&data).unwrap();
    let id = store.register(&project, None).unwrap();
    assert!(store.register(&project, None).is_err());
    store
        .edit(
            id,
            ProjectEdit {
                name: "Observatório".into(),
                description: "Fixture".into(),
                tags: "rust".into(),
                favorite: true,
                archived: false,
            },
        )
        .unwrap();
    store
        .save(Item {
            id: None,
            project: id,
            task: true,
            title: "Testar".into(),
            body: "Texto".into(),
            priority: 2,
            done: false,
            planner: Default::default(),
            due: "2026-12-03".into(),
            tags: "mvp".into(),
            archived: false,
        })
        .unwrap();
    assert!(store.root(id).is_ok());
    store.theme("light").unwrap();
    store.backup().unwrap();
    assert!(data.join("backup.sqlite").is_file());
    drop(store);
    let mut store = Store::open(&data).unwrap();
    let catalog = store.catalog().unwrap();
    assert_eq!(catalog.theme, "light");
    assert_eq!(catalog.items[0].title, "Testar");
    assert!(catalog.projects[0].favorite);
    store.revoke(id).unwrap();
    assert!(store.root(id).is_err());
    assert_eq!(store.register(&project, Some(id)).unwrap(), id);
    fs::rename(&project, temp.path().join("moved")).unwrap();
    fs::create_dir(&project).unwrap();
    assert!(store.root(id).is_err());
    store.remove(id).unwrap();
    assert!(project.is_dir());
    assert!(store.catalog().unwrap().items.is_empty());
}

#[test]
fn explorer_rejects_unapproved_paths_and_file_types() {
    let temp = tempdir().unwrap();
    let project = temp.path().join("project");
    fs::create_dir(&project).unwrap();
    fs::write(temp.path().join("outside.txt"), "outside").unwrap();
    fs::write(project.join("readme.md"), "hello").unwrap();
    fs::write(project.join(".env.local"), "placeholder").unwrap();
    fs::write(project.join("huge.txt"), vec![b'x'; 256 * 1024 + 1]).unwrap();
    fs::write(project.join("image.png"), [0, 1, 2]).unwrap();
    fs::write(project.join("embedded.txt"), [0, 1, 2]).unwrap();
    symlink("../outside.txt", project.join("link.txt")).unwrap();
    symlink(temp.path(), project.join("outside")).unwrap();
    fs::hard_link(temp.path().join("outside.txt"), project.join("hard.txt")).unwrap();
    let dir = rustix::fs::open(
        &project,
        rustix::fs::OFlags::DIRECTORY,
        rustix::fs::Mode::empty(),
    )
    .unwrap();
    rustix::fs::mknodat(
        &dir,
        "fifo.txt",
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::RUSR,
        0,
    )
    .unwrap();
    let root = Root::open(&project).unwrap();
    assert_eq!(root.preview("readme.md").unwrap(), "hello");
    for path in [
        "../outside.txt",
        "/etc/passwd",
        ".env.local",
        "huge.txt",
        "image.png",
        "embedded.txt",
        "link.txt",
        "outside/outside.txt",
        "hard.txt",
        "fifo.txt",
        ".git/config",
    ] {
        assert!(root.preview(path).is_err(), "{path}");
    }
    assert!(root.list("outside").is_err());
    let entries = root.list(".").unwrap();
    assert!(
        !entries
            .iter()
            .any(|e| matches!(e.name.as_str(), ".env.local" | "link.txt" | "fifo.txt"))
    );
}

#[test]
fn manifests_are_declarative_and_malformed_json_reports_warning() {
    let temp = tempdir().unwrap();
    let package = temp.path().join("package.json");
    fs::write(&package,r#"{"dependencies":{"svelte":"5"},"scripts":{"check":"svelte-check","--option":"echo invalid","x;bad":"echo invalid"}}"#).unwrap();
    fs::write(temp.path().join("Cargo.toml"), "[package]").unwrap();
    let root = Root::open(temp.path()).unwrap();
    let report = inspection::stack(&root).unwrap();
    assert!(report.technologies.contains(&["Framework", "Svelte"]));
    assert!(report.technologies.contains(&["Linguagem", "Rust"]));
    assert_eq!(report.scripts, ["npm run check", "cargo build"]);
    fs::write(package, "{ malformed").unwrap();
    assert_eq!(inspection::stack(&root).unwrap().warnings.len(), 1);
}

#[test]
fn git_reads_only_bounded_local_metadata() {
    let temp = tempdir().unwrap();
    let git = temp.path().join(".git");
    let root = Root::open(temp.path()).unwrap();
    assert!(root.git().unwrap().is_none());
    fs::write(&git, "gitdir: /outside/repository").unwrap();
    assert!(root.git().is_err());
    fs::remove_file(&git).unwrap();
    fs::create_dir_all(git.join("refs/heads")).unwrap();
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(git.join("config"), "[include]\npath = /outside/config\n").unwrap();
    assert!(root.git().unwrap().unwrap().unborn);
    let oid = "fedcba9876543210fedcba9876543210fedcba98";
    fs::write(git.join("refs/heads/main"), oid).unwrap();
    let commit = "tree 0000000000000000000000000000000000000000\nauthor Fixture <fixture@example.invalid> 42 +0000\ncommitter Fixture <fixture@example.invalid> 42 +0000\n\nPrimeiro commit\n";
    let mut object = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    write!(&mut object, "commit {}\0{}", commit.len(), commit).unwrap();
    fs::create_dir_all(git.join("objects/fe")).unwrap();
    fs::write(
        git.join(format!("objects/fe/{}", &oid[2..])),
        object.finish().unwrap(),
    )
    .unwrap();
    let report = root.git().unwrap().unwrap();
    assert_eq!(report.branch.as_deref(), Some("main"));
    assert_eq!(report.commits[0].subject, "Primeiro commit");
    assert_eq!(report.commits[0].author, "Fixture");
    assert_eq!(report.commits[0].time, Some(42));
    fs::write(git.join("HEAD"), oid).unwrap();
    assert!(root.git().unwrap().unwrap().detached);
    fs::write(git.join("HEAD"), "ref: refs/heads/../../outside").unwrap();
    assert!(root.git().is_err());
}

#[test]
fn git_classifies_staging_working_tree_and_ignored_entries() {
    use sha1::{Digest, Sha1};
    let temp = tempdir().unwrap();
    let project = temp.path();
    let git = project.join(".git");
    fs::create_dir_all(git.join("refs/heads")).unwrap();
    let raw_file = b"unchanged in HEAD\n";
    let mut blob_header = Vec::from(format!("blob {}\0", raw_file.len()).as_bytes());
    blob_header.extend(raw_file);
    let blob: [u8; 20] = Sha1::digest(blob_header).into();
    let mut raw_tree = Vec::from(b"100644 removed.txt\0".as_slice());
    raw_tree.extend(blob);
    let write_object = |kind: &str, data: &[u8]| {
        let mut raw = Vec::from(format!("{kind} {}\0", data.len()).as_bytes());
        raw.extend_from_slice(data);
        let oid = Sha1::digest(&raw)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let objects = git.join("objects").join(&oid[..2]);
        fs::create_dir_all(&objects).unwrap();
        let mut compressed =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        compressed.write_all(&raw).unwrap();
        fs::write(objects.join(&oid[2..]), compressed.finish().unwrap()).unwrap();
        oid
    };
    let tree = write_object("tree", &raw_tree);
    let commit = write_object(
        "commit",
        format!("tree {tree}\nauthor Fixture <fixture@example.invalid> 42 +0000\n\nFixture\n")
            .as_bytes(),
    );
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(git.join("refs/heads/main"), &commit).unwrap();
    let mut index = Vec::from(b"DIRC\0\0\0\x02\0\0\0\x01".as_slice());
    let mut entry = vec![0u8; 62];
    entry[24..28].copy_from_slice(&0o100644u32.to_be_bytes());
    entry[40..60].copy_from_slice(&blob);
    entry[61] = 9;
    entry.extend_from_slice(b"added.txt\0");
    entry.resize(entry.len().next_multiple_of(8), 0);
    index.extend(entry);
    let checksum = Sha1::digest(&index);
    index.extend(checksum);
    fs::write(git.join("index"), index).unwrap();
    fs::write(project.join("added.txt"), "working contents").unwrap();
    fs::write(project.join("scratch.txt"), "new").unwrap();
    fs::write(project.join(".gitignore"), "/ignored.txt\n").unwrap();
    fs::write(project.join("ignored.txt"), "ignored").unwrap();
    fs::write(project.join(".env"), "placeholder").unwrap();
    let root = Root::open(project).unwrap();
    let report = serde_json::to_value(root.git().unwrap().unwrap()).unwrap();
    let changes = report["status"]["changes"].as_array().unwrap();
    assert!(changes.iter().any(|c| c["path"] == "added.txt"
        && c["staged"] == "Adicionado"
        && c["working"] == "Modificado"));
    assert!(
        changes
            .iter()
            .any(|c| c["path"] == "removed.txt" && c["staged"] == "Removido")
    );
    assert!(
        changes
            .iter()
            .any(|c| c["path"] == "scratch.txt" && c["working"] == "Não rastreado")
    );
    assert!(
        !changes
            .iter()
            .any(|c| c["path"] == "ignored.txt" || c["path"] == ".env")
    );
    assert!(
        root.browse(".", 0)
            .unwrap()
            .iter()
            .any(|e| e.name == "ignored.txt" && e.ignored == Some(true))
    );
    assert!(
        root.search("scratch", || false)
            .unwrap()
            .iter()
            .any(|e| e.path == "scratch.txt")
    );
    assert!(root.search("scratch", || true).is_err());
}

#[test]
fn migrates_catalog_version_one_and_preserves_corrupt_bytes() {
    let temp = tempdir().unwrap();
    let directory = temp.path().join("data");
    let project = temp.path().join("project");
    fs::create_dir(&project).unwrap();
    let mut store = Store::open(&directory).unwrap();
    let id = store.register(&project, None).unwrap();
    drop(store);

    let path = directory.join("workspace.sqlite");
    let database = rusqlite::Connection::open(&path).unwrap();
    database
        .execute_batch(
            "ALTER TABLE projects DROP COLUMN git_checked;
        ALTER TABLE projects DROP COLUMN git_changed;
        ALTER TABLE items DROP COLUMN planner;
        ALTER TABLE projects DROP COLUMN grant_revision;
        ALTER TABLE projects DROP COLUMN git_fingerprint;
        ALTER TABLE activity DROP COLUMN kind;
        ALTER TABLE activity DROP COLUMN project;
        PRAGMA user_version=1;",
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO items(project,task,title,body,priority,done,due,tags,archived)
         VALUES (?1,1,'Tarefa antiga','Preservar',1,0,'','legado',0)",
            [id],
        )
        .unwrap();
    drop(database);

    let store = Store::open(&directory).unwrap();
    assert_eq!(store.catalog().unwrap().projects[0].id, id);
    assert!(store.catalog().unwrap().projects[0].git_checked.is_none());
    let catalog = store.catalog().unwrap();
    assert_eq!(catalog.items[0].title, "Tarefa antiga");
    assert!(catalog.items[0].planner.checklist.is_empty());
    drop(store);

    let corrupted = b"not a database";
    fs::write(&path, corrupted).unwrap();
    assert!(Store::open(&directory).is_err());
    assert_eq!(fs::read(&path).unwrap(), corrupted);
}

#[test]
fn authorization_returns_a_directory_handle_and_revocation_blocks_new_reads() {
    let temp = tempdir().unwrap();
    let project = temp.path().join("fixture");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("README.md"), "Authorized fixture").unwrap();
    let mut store = Store::open(&temp.path().join("data")).unwrap();
    let id = store.register(&project, None).unwrap();

    let root: Root = store.root(id).unwrap();
    let original_identity = root.identity().unwrap();
    fs::rename(&project, temp.path().join("renamed")).unwrap();
    assert_eq!(root.identity().unwrap(), original_identity);
    assert_eq!(root.preview("README.md").unwrap(), "Authorized fixture");
    assert!(store.root(id).is_err());

    fs::rename(temp.path().join("renamed"), &project).unwrap();
    assert!(store.root(id).is_ok());
    store.revoke(id).unwrap();
    assert!(store.root(id).is_err());
}

#[test]
fn desktop_does_not_expose_external_project_launch() {
    let capability: serde_json::Value =
        serde_json::from_str(include_str!("../capabilities/main.json")).unwrap();
    assert!(
        !capability["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|permission| permission == "allow-open-external")
    );
    assert!(!include_str!("../build.rs").contains("\"open_external\""));
    assert!(!include_str!("../src/main.rs").contains("open_external"));
}

#[test]
fn project_intelligence_reports_fixture_evidence_and_declared_requirements() {
    let temp = tempdir().unwrap();
    for (project, manifest, body, tool, version) in [
        (
            "atlas",
            "package.json",
            r#"{"engines":{"node":"24.0.0"}}"#,
            "Node.js",
            "24.0.0",
        ),
        (
            "caderno",
            "pyproject.toml",
            "[project]\nrequires-python = '>=3.12'",
            "Python",
            ">=3.12",
        ),
        (
            "quartzo",
            "Cargo.toml",
            "[package]\nrust-version = '1.85'",
            "Rust",
            "1.85",
        ),
        (
            "mare",
            "go.mod",
            "module example.invalid/mare\ngo 1.24",
            "Go",
            "1.24",
        ),
        ("farol", "index.html", "<title>Farol</title>", "", ""),
    ] {
        let project = temp.path().join(project);
        fs::create_dir_all(project.join(".github/workflows")).unwrap();
        fs::write(project.join(manifest), body).unwrap();
        fs::write(project.join(".github/workflows/ci.yml"), "name: fixture").unwrap();
        symlink(project.join(manifest), project.join("README.md")).unwrap();
        let report = inspection::stack(&Root::open(&project).unwrap()).unwrap();
        assert!(report.evidence.iter().any(|item| item.source == manifest));
        assert!(
            report
                .evidence
                .iter()
                .any(|item| item.source == ".github/workflows/ci.yml")
        );
        assert!(
            !report
                .evidence
                .iter()
                .any(|item| item.source == "README.md")
        );
        if tool.is_empty() {
            assert!(report.requirements.is_empty());
        } else {
            assert_eq!(report.requirements.len(), 1);
            assert_eq!(report.requirements[0].tool, tool);
            assert_eq!(report.requirements[0].value, version);
        }
    }
}

#[test]
fn git_reads_remote_refs_locally_with_loose_refs_taking_precedence() {
    let temp = tempdir().unwrap();
    let git = temp.path().join(".git");
    fs::create_dir_all(git.join("refs/remotes/origin")).unwrap();
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let old = "0".repeat(40);
    let new = "1".repeat(40);
    fs::write(
        git.join("packed-refs"),
        format!("{old} refs/heads/main\n{old} refs/remotes/origin/main\n{old} refs/remotes/origin/docs\n"),
    ).unwrap();
    fs::write(git.join("refs/remotes/origin/main"), &new).unwrap();
    let root = Root::open(temp.path()).unwrap();
    let report = root.git().unwrap().unwrap();
    assert_eq!(report.head.as_deref(), Some(old.as_str()));
    assert_eq!(
        report.remote_refs,
        [("origin/docs".into(), old), ("origin/main".into(), new)]
    );
    fs::write(git.join("HEAD"), "ref: refs/heads/unresolved\n").unwrap();
    fs::write(git.join("packed-refs"), vec![b'x'; 257 * 1024]).unwrap();
    assert!(root.git().is_err());
}

#[test]
fn planner_next_step_and_failed_update_are_transactional() {
    let temp = tempdir().unwrap();
    let project = temp.path().join("fixture");
    let data = temp.path().join("data");
    fs::create_dir(&project).unwrap();
    let mut store = Store::open(&data).unwrap();
    let project = store.register(&project, None).unwrap();
    let task = |title: &str, id| Item {
        id,
        project,
        task: true,
        title: title.into(),
        body: String::new(),
        priority: 2,
        done: false,
        due: String::new(),
        tags: String::new(),
        archived: false,
        planner: devworkspace::storage::Plan {
            category: "Release".into(),
            milestone: "2.0".into(),
            next: true,
            checklist: vec![devworkspace::storage::ChecklistEntry {
                label: "Revisar documentação".into(),
                done: true,
            }],
            ..Default::default()
        },
    };
    store.save(task("Primeiro", None)).unwrap();
    assert!(store.save(task("Não existe", Some(-1))).is_err());
    assert!(store.catalog().unwrap().items[0].planner.next);
    store.save(task("Segundo", None)).unwrap();
    drop(store);

    let mut store = Store::open(&data).unwrap();
    let items = store.catalog().unwrap().items;
    assert!(items[0].planner.next);
    assert!(!items[1].planner.next);
    assert!(items[0].planner.checklist[0].done);
    let mut archived = task("Segundo", items[0].id);
    archived.archived = true;
    store.save(archived).unwrap();
    assert!(!store.catalog().unwrap().items[0].planner.next);
}

#[test]
fn timeline_deduplicates_observations_bounds_retention_and_invalidates_old_grants() {
    let temp = tempdir().unwrap();
    let project = temp.path().join("fixture");
    let git = project.join(".git");
    fs::create_dir_all(&git).unwrap();
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let mut store = Store::open(&temp.path().join("data")).unwrap();
    let id = store.register(&project, None).unwrap();
    let (root, revision) = store.granted_root(id).unwrap();
    let clean = root.git().unwrap().unwrap();
    store.record_git(id, revision, Some(&clean)).unwrap();
    assert_eq!(store.catalog().unwrap().activity.len(), 1);
    fs::write(project.join("one.txt"), "fixture").unwrap();
    let dirty = root.git().unwrap().unwrap();
    for _ in 0..6 {
        store.record_git(id, revision, Some(&dirty)).unwrap();
    }
    let activity = store.catalog().unwrap().activity;
    assert_eq!(activity.len(), 2);
    assert_eq!(activity[0].kind, "observation");
    assert_eq!(activity[0].project, Some(id));

    store.revoke(id).unwrap();
    store.revoke(id).unwrap();
    assert_eq!(store.catalog().unwrap().activity.len(), 3);
    store.register(&project, Some(id)).unwrap();
    assert!(store.record_git(id, revision, Some(&dirty)).is_err());
    let (_, renewed) = store.granted_root(id).unwrap();
    for _ in 0..301 {
        store.register(&project, Some(id)).unwrap();
    }
    assert_eq!(store.catalog().unwrap().activity.len(), 300);
    assert!(store.record_git(id, renewed, Some(&dirty)).is_err());

    let (_, before_clear) = store.granted_root(id).unwrap();
    store.clear_history().unwrap();
    assert!(store.catalog().unwrap().activity.is_empty());
    assert!(store.record_git(id, before_clear, Some(&dirty)).is_err());
    assert!(store.root(id).is_ok());
    store.revoke(id).unwrap();
    store.remove(id).unwrap();
    assert!(store.catalog().unwrap().activity.is_empty());
}
