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
        ALTER TABLE projects DROP COLUMN git_changed; PRAGMA user_version=1;",
        )
        .unwrap();
    drop(database);

    let store = Store::open(&directory).unwrap();
    assert_eq!(store.catalog().unwrap().projects[0].id, id);
    assert!(store.catalog().unwrap().projects[0].git_checked.is_none());
    drop(store);

    let corrupted = b"not a database";
    fs::write(&path, corrupted).unwrap();
    assert!(Store::open(&directory).is_err());
    assert_eq!(fs::read(&path).unwrap(), corrupted);
}
