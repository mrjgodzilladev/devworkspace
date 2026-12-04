"""Smoke test through the real Tauri WebView. Run on an isolated X11 display."""
import argparse
import json
import os
import shutil
import statistics
import subprocess
import time
import urllib.error
import urllib.request
from pathlib import Path
from tempfile import TemporaryDirectory


def wire(method, route, payload=None):
    data = None if payload is None else json.dumps(payload).encode()
    request = urllib.request.Request(
        "http://127.0.0.1:4444" + route, data=data, method=method,
        headers={"Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)["value"]
    except urllib.error.HTTPError as error:
        raise RuntimeError(error.read().decode()) from error


def until(condition, seconds=12):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if value := condition():
            return value
        time.sleep(0.15)
    raise RuntimeError("Tempo limite aguardando o estado de teste")


def fixture(project):
    (project / "package.json").write_text('{"dependencies":{"svelte":"5"},"engines":{"node":"24.0.0"}}')
    (project / "README.md").write_text("# Observatório fictício\n")
    (project / ".env").write_text("PLACEHOLDER=true\n")
    git = project / ".git"
    git.mkdir()
    (git / "HEAD").write_text("ref: refs/heads/main\n")


class Session:
    def __init__(self, executable):
        capabilities = {"browserName": "wry", "tauri:options": {"application": str(executable)}}
        self.path = "/session/" + wire("POST", "/session", {
            "capabilities": {"alwaysMatch": capabilities}
        })["sessionId"]

    def script(self, source, *args, async_=False):
        endpoint = "/execute/async" if async_ else "/execute/sync"
        return wire("POST", self.path + endpoint, {"script": source, "args": args})

    def ipc(self, command, **args):
        response = self.script("""
            const [command, args, callback] = arguments
            window.__TAURI_INTERNALS__.invoke(command, args)
                .then(value => callback({value}), error => callback({error: String(error)}))
        """, command, args, async_=True)
        if "error" in response:
            raise RuntimeError(response["error"])
        return response.get("value")

    def close(self):
        wire("DELETE", self.path)

    def click(self, title):
        until(lambda: self.script("""
            return [...document.querySelectorAll('button')].some(
                button => button.textContent.trim() === arguments[0] && !button.disabled)
        """, title))
        self.script("""
            [...document.querySelectorAll('button')].find(
                button => button.textContent.trim() === arguments[0] && !button.disabled).click()
        """, title)


def choose_folder(bookmark):
    window = subprocess.check_output([
        "xdotool", "search", "--sync", "--onlyvisible", "--name", "^Selecionar pasta do projeto$"
    ], timeout=8, text=True).splitlines()[0]
    subprocess.run(["xdotool", "windowfocus", "--sync", window], timeout=5, check=True)
    time.sleep(0.4)
    subprocess.run(["xdotool", "key", "--clearmodifiers", f"alt+{bookmark}"], check=True)
    time.sleep(0.45)
    subprocess.run(["xdotool", "key", "--clearmodifiers", "alt+o"], check=True)
    time.sleep(0.35)
    if subprocess.run(["xdotool", "getwindowname", window], capture_output=True).returncode == 0:
        geometry = subprocess.check_output(["xdotool", "getwindowgeometry", "--shell", window], text=True)
        dimensions = dict(line.split("=",1) for line in geometry.splitlines() if "=" in line)
        subprocess.run(["xdotool", "mousemove", "--window", window,
                        str(int(dimensions["WIDTH"])-43), str(int(dimensions["HEIGHT"])-22),
                        "click", "1"], check=True)


def exercise(session, project, screenshots, started, executable):
    until(lambda: session.script("return document.querySelector('h1')?.textContent === 'Mission Control'"))
    until(lambda: session.script("return document.querySelector('main')?.getAttribute('aria-busy') === 'false'"))
    print(f"Janela real pronta em {time.monotonic()-started:.3f} s via WebDriver", flush=True)
    sample_processes(executable, "catálogo vazio")
    # Native folder dialogs live outside the WebView. xdotool drives only this fixture.
    session.click("Projeto")
    choose_folder(1)
    try:
        until(lambda: session.ipc("catalog")["projects"])
    except RuntimeError:
        print(session.script("return document.querySelector('[role=alert]')?.textContent"), flush=True)
        if os.environ.get("DEVWORKSPACE_SMOKE_DEBUG") and shutil.which("import"):
            subprocess.run(["import", "-window", "root", "/tmp/devworkspace-picker.png"], check=False)
        raise
    print("Seletor nativo e cadastro concluídos", flush=True)
    project_id = session.ipc("catalog")["projects"][0]["id"]
    assert ["Framework", "Svelte"] in session.ipc("stack", id=project_id)["technologies"]
    assert session.ipc("stack", id=project_id)["requirements"][0]["value"] == "24.0.0"
    sample_processes(executable, "um projeto")
    elapsed = []
    for _ in range(8):
        start = time.perf_counter()
        assert session.ipc("git", id=project_id)["branch"] == "main"
        elapsed.append((time.perf_counter()-start)*1000)
    print(f"Git via IPC, mediana de 8 consultas: {statistics.median(elapsed):.1f} ms", flush=True)
    observations = lambda: [row for row in session.ipc("catalog")["activity"] if row["kind"] == "observation"]
    count = len(observations())
    (project / "nova-alteracao.txt").write_text("alteracao ficticia")
    session.ipc("git", id=project_id)
    assert len(observations()) == count + 1
    session.ipc("git", id=project_id)
    assert len(observations()) == count + 1
    names = {e["name"] for e in session.ipc("entries", id=project_id, path=".")}
    assert "README.md" in names and ".env" not in names
    assert session.ipc("preview", id=project_id, path="README.md").startswith("# Observatório")
    try:
        session.ipc("preview", id=project_id, path="../outside.txt")
    except RuntimeError as error:
        assert "Caminho não permitido" in str(error), str(error)
    else:
        raise AssertionError("Leitura fora da raiz foi aceita")
    session.click("File Explorer")
    until(lambda: session.script("""
        const file = [...document.querySelectorAll('main button')].find(
            button => button.textContent.includes('README.md') && !button.disabled)
        if (!file) return false
        file.click()
        return true
    """))
    until(lambda: session.script("return document.querySelector('main pre')?.textContent.includes('Observatório fictício')"))
    session.click("Git Observatory")
    until(lambda: session.script("return [...document.querySelectorAll('main h2')].some(heading => heading.textContent === 'main')"))
    assert any(tool["name"] == "Git" and tool["path"] for tool in session.ipc("tools"))
    session.click("Development Planner")
    for button, title in [("Nova nota", "Nota fictícia"), ("Nova tarefa", "Tarefa fictícia")]:
        session.click(button)
        session.script("""
            const input = document.querySelector('dialog input[required]')
            input.value = arguments[0]
            input.dispatchEvent(new Event('input', {bubbles:true}))
        """, title)
        if button == "Nova tarefa":
            session.script("""
                [...document.querySelectorAll('dialog label')].find(
                    label => label.textContent.includes('Próximo passo deste projeto')
                ).querySelector('input').click()
            """)
        session.click("Salvar")
        until(lambda: session.script("return !document.querySelector('dialog').open"))
        assert session.script("return document.querySelector('main').textContent.includes(arguments[0])", title)
    until(lambda: session.script("return document.querySelector('main')?.getAttribute('aria-busy') === 'false'"))
    session.script("document.querySelector('.global-search').click()")
    assert session.script("return document.querySelector('dialog').open")
    session.script("document.querySelector('dialog input').value = 'observatorio'; document.querySelector('dialog input').dispatchEvent(new Event('input'))")
    assert session.script("return document.querySelector('dialog').textContent.includes('observatorio')")
    session.script("document.querySelector('dialog').close()")
    session.click("Preferências")
    session.click("Claro")
    until(lambda: session.script("return document.documentElement.dataset.theme === 'light'"))
    session.click("Escuro")
    until(lambda: session.script("return document.documentElement.dataset.theme === 'dark'"))
    session.click("Projetos")
    session.click("Importar pasta")
    start=time.perf_counter()
    choose_folder(2)
    until(lambda: session.script("return document.querySelector('dialog')?.open"))
    print(f"Prévia de descoberta com interação GTK: {(time.perf_counter()-start)*1000:.1f} ms", flush=True)
    assert session.script("return document.querySelectorAll('dialog input[type=checkbox]').length") == 4
    session.script("document.querySelectorAll('dialog input[type=checkbox]').forEach(input=>input.click())")
    session.click("Autorizar e importar")
    until(lambda: len(session.ipc("catalog")["projects"]) == 5)
    expected = {"atlas": "Python", "quartzo": "Rust", "mare": "Go", "farol": "HTML"}
    projects = session.ipc("catalog")["projects"]
    for item in projects:
        if item["name"] in expected:
            stack = session.ipc("stack", id=item["id"])
            assert any(technology == expected[item["name"]] for _, technology in stack["technologies"]), stack
    sample_processes(executable, "cinco projetos antes da série")
    stack_times = []
    for _ in range(12):
        for item in projects:
            started_scan = time.perf_counter()
            session.ipc("stack", id=item["id"])
            stack_times.append((time.perf_counter()-started_scan)*1000)
    print(f"Stack via IPC, mediana de 60 consultas: {statistics.median(stack_times):.1f} ms", flush=True)
    session.click("Toolchains")
    until(lambda: session.script("return document.querySelector('main')?.getAttribute('aria-busy') === 'false'"))
    session.click("Mission Control")
    until(lambda: session.script("return document.querySelector('main')?.getAttribute('aria-busy') === 'false'"))
    sample_processes(executable, "cinco projetos após 60 inspeções")
    if screenshots:
        import base64
        screenshots.mkdir(parents=True, exist_ok=True)
        for width, height in [(1920,1080),(1440,900),(1280,720),(1024,768)]:
            wire("POST", session.path + "/window/rect", {"width": width, "height": height})
            value = wire("GET", session.path + "/screenshot")
            (screenshots / f"tauri-{width}x{height}.png").write_bytes(base64.b64decode(value))
    print("Inspeções, registro de notas e temas concluídos", flush=True)


def process_totals(executable):
    records = {}
    for entry in Path("/proc").iterdir():
        if not entry.name.isdecimal():
            continue
        try:
            stat = (entry / "stat").read_text().rsplit(")", 1)[1].split()
            records[int(entry.name)] = (entry, int(stat[1]), int(stat[11]) + int(stat[12]))
        except (OSError, ValueError, IndexError):
            continue
    rust = set()
    for pid, (entry, _, _) in records.items():
        try:
            if (entry / "exe").readlink() == executable:
                rust.add(pid)
        except OSError:
            continue
    descendants = set(rust)
    while True:
        more = {pid for pid, row in records.items() if row[1] in descendants} - descendants
        if not more:
            break
        descendants.update(more)
    details = []
    for pid in sorted(descendants):
        entry, _, ticks = records[pid]
        try:
            name = (entry / "comm").read_text().strip()
            if pid not in rust and not name.startswith("WebKit"):
                continue
            status = (entry / "status").read_text().splitlines()
            rss = next(int(line.split()[1]) for line in status if line.startswith("VmRSS:"))
            rollup = (entry / "smaps_rollup").read_text().splitlines()
            pss = next(int(line.split()[1]) for line in rollup if line.startswith("Pss:"))
            details.append((pid, name, ticks, rss, pss))
        except (OSError, StopIteration):
            continue
    return details


def sample_processes(executable, label):
    before = process_totals(executable)
    started = time.monotonic()
    time.sleep(2)
    after = process_totals(executable)
    elapsed = time.monotonic() - started
    initial = {pid:ticks for pid, _, ticks, _, _ in before}
    print(f"Processos em repouso, {label} (RSS/PSS KiB, CPU % de um núcleo):", flush=True)
    for pid, name, ticks, rss, pss in after:
        cpu = 100 * (ticks - initial.get(pid,ticks)) / os.sysconf("SC_CLK_TCK") / elapsed
        print(f"  {name}: {rss}/{pss} KiB; {cpu:.2f}%", flush=True)
    if after:
        print(f"  Soma: {sum(row[3] for row in after)}/{sum(row[4] for row in after)} KiB", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--driver", default="tauri-driver")
    parser.add_argument("--screenshots", type=Path)
    options = parser.parse_args()
    if not os.environ.get("DISPLAY") or not shutil.which("xdotool"):
        raise SystemExit("O smoke requer DISPLAY X11 e xdotool")
    with TemporaryDirectory(prefix="devworkspace-smoke-", ignore_cleanup_errors=True) as temporary:
        base = Path(temporary)
        project = base / "observatorio"
        project.mkdir()
        fixture(project)
        (base / "outside.txt").write_text("fixture externa")
        config = base / "config"
        gtk = config / "gtk-3.0"
        gtk.mkdir(parents=True)
        imports = base / "candidatos"
        for name, marker, body in [
            ("atlas", "pyproject.toml", "[project]\nrequires-python = '>=3.12'"),
            ("quartzo", "Cargo.toml", "[package]\nrust-version = '1.85'"),
            ("mare", "go.mod", "module example.invalid/mare\ngo 1.24"),
            ("farol", "index.html", "<title>Farol</title>"),
        ]:
            candidate = imports / name
            candidate.mkdir(parents=True)
            (candidate / marker).write_text(body)
        (gtk / "bookmarks").write_text(project.as_uri()+" Fixture DevWorkspace\n" +
                                       imports.as_uri()+" Candidatos DevWorkspace\n")
        env = os.environ | {"XDG_CONFIG_HOME": str(config), "XDG_DATA_HOME": str(base / "data"),
                            "XDG_CACHE_HOME": str(base / "cache"),
                            "GDK_BACKEND": "x11", "GTK_USE_PORTAL": "0", "LANG": "C.UTF-8"}
        with subprocess.Popen([options.driver], env=env) as driver:
            try:
                def ready():
                    try:
                        return wire("GET", "/status")
                    except OSError:
                        return None
                until(ready)
                executable = options.executable.resolve()
                started = time.monotonic()
                session = Session(executable)
                try:
                    exercise(session, project, options.screenshots, started, executable)
                finally:
                    session.close()
                session = Session(options.executable.resolve())
                try:
                    catalog = session.ipc("catalog")
                    assert catalog["theme"] == "dark"
                    assert {item["title"] for item in catalog["items"]} == {"Nota fictícia", "Tarefa fictícia"}
                    assert any(project["name"] == "observatorio" for project in catalog["projects"])
                    assert len(catalog["projects"]) == 5
                    task = next(item for item in catalog["items"] if item["task"])
                    assert task["planner"]["next"]
                    project_id = task["project"]
                    for command in ("open_external",):
                        try:
                            session.ipc(command, id=project_id, action="files")
                        except RuntimeError as error:
                            assert any(word in str(error).lower() for word in ("not found", "not allowed")), str(error)
                        else:
                            raise AssertionError("Comando de abertura externa disponível")
                    session.ipc("revoke", id=project_id)
                    assert not next(p for p in session.ipc("catalog")["projects"] if p["id"] == project_id)["authorized"]
                    try:
                        session.ipc("preview", id=project_id, path="README.md")
                    except RuntimeError as error:
                        assert "sem autorização" in str(error), str(error)
                    else:
                        raise AssertionError("Prévia disponível após revogação")
                finally:
                    session.close()
                print("Persistência verificada em uma segunda sessão.")
            finally:
                driver.terminate()


if __name__ == "__main__":
    main()
