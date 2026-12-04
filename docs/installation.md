# Instalação no CachyOS x86_64

Use Linux com suporte a `openat2` (kernel 5.6 ou posterior), procfs, GTK 3 e WebKitGTK 4.1. Rust 1.100 é a versão mínima declarada. O ambiente de referência usa Rust 1.100.1 e Node 26.13.1. Vite 7 requer Node compatível, como Node 24 LTS. Consulte os [pré-requisitos do Tauri](https://v2.tauri.app/start/prerequisites/).

Confira os pacotes existentes antes de instalar. Em CachyOS com KDE, os seguintes comandos instalam componentes faltantes dos repositórios do sistema.

```sh
sudo pacman -S --needed base-devel webkit2gtk-4.1 gtk3 openssl librsvg libayatana-appindicator patchelf xdotool nodejs npm git
rustc --version
cargo --version
pkg-config --modversion webkit2gtk-4.1 gtk+-3.0
```

Se Rust já existir, confira `command -v rustc cargo rustup` e `rustup toolchain list` para evitar sobreposição entre pacotes do sistema e o rustup. Em um ambiente com rustup, use `rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy` se essa toolchain estiver ausente. Para auditoria, use `cargo install cargo-audit --version 0.23.0 --locked`.

A partir da raiz do projeto:

```sh
npm ci
npm run tauri dev
npm run check
npm test
npm run build
npx playwright install chromium
npm run e2e
(cd src-tauri && cargo fmt --all -- --check && cargo test --locked && cargo clippy --locked --all-targets -- -D warnings && cargo audit)
npm run tauri build -- --no-bundle -- --locked
```

O executável de produção fica em `src-tauri/target/release/devworkspace`, salvo se `CARGO_TARGET_DIR` tiver sido configurado. Para instalar em sua conta, execute `install -Dm755 src-tauri/target/release/devworkspace ~/.local/bin/devworkspace`. Para desinstalar, remova esse executável. Se desejar apagar os registros locais e o backup, remova também o diretório de dados indicado abaixo, depois de guardar as informações que quiser preservar.

Para tentar empacotar, execute `npm run tauri build -- --bundles deb,appimage -- --locked`. O pacote .deb se destina a ambientes Debian compatíveis com as dependências do build. No CachyOS, priorize o binário compilado no próprio ambiente. O nome do pacote .deb é `dev-workspace`. Teste a AppImage nas distribuições de destino antes de compartilhar.

O diretório de dados é `${XDG_DATA_HOME:-$HOME/.local/share}/io.devworkspace.desktop`. O backup consistente é salvo como `backup.sqlite`. Para restaurar, feche o aplicativo, preserve a cópia atual e substitua `workspace.sqlite` por uma cópia do backup com modo 0600.

## Smoke desktop com WebKitWebDriver

Instale `tauri-driver` em uma área de ferramentas, mantenha `WebKitWebDriver` no PATH e use um display X11 isolado. O pacote `xorg-server-xvfb` fornece o servidor virtual no CachyOS.

```sh
cargo install tauri-driver --version 2.2.0 --locked
xvfb-run -a -s '-screen 0 2048x1280x24' dbus-run-session -- \
  python3 scripts/desktop_smoke.py src-tauri/target/release/devworkspace --screenshots docs/screenshots/v2
```

O script cria projetos, configurações GTK e dados XDG fictícios em um diretório temporário. Ele pressupõe que as portas locais 4444 e 4445 estejam livres.


Para reproduzir as verificações da V2 com ferramentas do sistema já disponíveis:

```sh
npm run check
npm test
npm run build
CHROMIUM_PATH=/usr/bin/chromium npm run e2e
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo audit --file src-tauri/Cargo.lock
npm audit --audit-level=high
npm run tauri build -- --no-bundle -- --locked
XDG_CACHE_HOME=/tmp/devworkspace-bundle-cache npm run tauri bundle -- --bundles deb
```

Consulte [validação da V2](validation-v2.md) para distinguir o ELF testado no CachyOS, a inspeção do pacote e os formatos pendentes.
