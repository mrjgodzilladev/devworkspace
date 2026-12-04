# DevWorkspace 2 — Checkpoint de implementação

## Onda 1 — Baseline e DW-01

- Raiz Git e caminho canônico coincidem em `/home/mrjgodzilla/Documentos/Github/devworkspace`. Branch `feature/devworkspace-v2` em `98d465755dab0fb418f8df6c70fd79c2f8d19fad`, com árvore inicialmente limpa. O remoto local aponta para o repositório solicitado. As instruções AGENTS.md foram fornecidas na sessão.
- Arquitetura de partida: Svelte 5 e TypeScript no Vite, Tauri 2 como ponte IPC, Rust 1.100.1, SQLite privado via rusqlite e inspeção Linux ancorada em descritores. Camadas existentes em `filesystem.rs`, `inspection.rs`, `git*.rs`, `storage.rs` e `main.rs`. Node v26.13.1 no ambiente de trabalho.
- Scripts npm: `dev`, `build`, `check`, `test`, `e2e` e `tauri`. A CI Linux também executa Rustfmt, Clippy, testes Cargo, auditoria RustSec e build Tauri. As Actions checkout e setup-node partem de tags v4 e precisam de referência SHA na etapa de distribuição. O smoke nativo existente está em `scripts/desktop_smoke.py`.
- Antes da alteração: Rustfmt passou, Svelte Check encontrou zero alertas e erros, Vitest passou 4 testes. Cerca de 300 MiB de PSS agregado sob Xvfb é uma referência histórica fornecida na solicitação. A reprodução e comparação de desempenho pertencem à Onda 5.
- DW-01: perda do vínculo de identidade confirmada por rastreamento estático. Abertura externa retirada do IPC. Cópia manual preservada. Consulte [DW-01](dw-01.md) e [segurança](security.md).
- Após a alteração: Rustfmt, Clippy com `-D warnings`, Cargo test (9 testes), Svelte Check (zero erros e avisos), Vitest (4), build Vite e Playwright no Chromium (5) passaram. Playwright exigiu permissão para iniciar o servidor local na porta 1420. O Cargo test compilou o alvo desktop. O smoke do aplicativo nativo continua pendente.
- Arquivos de código alterados: `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, `src-tauri/src/main.rs`, `src-tauri/src/storage.rs`, `src-tauri/tests/core.rs`, `src/App.svelte` e `src/demo.ts`. Documentação: este checkpoint, `docs/dw-01.md`, `docs/security.md` e `docs/usage.md`.

## Decisões de produto

- Iniciante, full-stack e product designer: organizar o acesso ao projeto e ao próximo passo em torno das tarefas reais. Sênior, Git e DevOps: distinguir estado observado, referência local e informação que exige consulta externa.
- Rust, Linux e cibersegurança: preservar a identidade por descritor. A conveniência de abrir um IDE diretamente cedeu à necessidade de uma fronteira de autorização verificável.
- Engenharia de software e manutenção open-source: evoluir módulos e migrações existentes. Web design e performance: reservar movimento para transições úteis e medir o custo do WebKitGTK separadamente.

## Continuidade

Próximo passo da Onda 2: mapear `Stack`, `GitRefs` e `Tool` existentes para os novos contratos, começando por evidências de manifests e requisitos de runtime sob os limites de `Root`. Os novos módulos, cenário de cinco projetos, benchmarks, screenshots V2, ZIP e distribuição seguem pendentes.

## Onda 2 — Inteligência de projetos, Git e ferramentas

- Project Intelligence apresenta evidências de manifests, lockfiles ou somas, documentação, licença, configuração de build, diretórios de teste, Docker, entrada HTML e workflows. A inspeção enumera a raiz e `.github/workflows` com os limites e exclusões existentes. Frameworks trazem a evidência de dependência declarada separada dos sinais de linguagem. As fixtures cobrem Node.js, Python, Rust, Go e HTML.
- Requisitos: `package.json` (engines.node e engines.npm), `pyproject.toml` (project.requires-python), `Cargo.toml` (package.rust-version) e `go.mod` (diretiva go). TOML usa a mesma versão já presente no lockfile como dependência transitiva. Faixas e toolchains de Python, Go e Rust são exibidas com compatibilidade inconclusiva. A comparação automática cobre versões exatas estáveis de Node.js e npm.
- Git Observatory mostra referências avulsas e compactadas de `refs/remotes`, com precedência das avulsas e marcação de listagem parcial. Compara os identificadores com HEAD. Histórico em packfiles, referências simbólicas remotas, worktrees, submódulos e contagem ahead/behind seguem fora do suporte desta onda. A interface informa que os dados são locais.
- As consultas continuam ancoradas em descritores. A leitura de `go.mod` passou a usar a prévia delimitada existente. Os requisitos são lidos como dados e a consulta de ferramenta continua explícita com executáveis predefinidos em `/usr/bin`. A ausência nesse diretório não determina o estado de instalações em outros locais.
- Arquivos da onda: `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/src/filesystem.rs`, `src-tauri/src/git.rs`, `src-tauri/src/inspection.rs`, `src-tauri/tests/core.rs`, `src/model.ts`, `src/demo.ts`, `src/App.svelte`, `tests/demo.spec.ts`, `README.md` e `docs/usage.md`.
- Verificações aprovadas: Rustfmt, Clippy, 11 testes Rust, Svelte Check, 4 testes Vitest, build Vite e 5 testes Playwright. As cinco stacks foram testadas em fixtures Rust. A comparação de Node.js e a exibição de referências remotas foram verificadas na demonstração em Chromium. Smoke nativo ainda pendente.
- Próximo passo da Onda 3: derivar diagnósticos com identificador e evidência a partir do relatório de projeto e do estado Git observado. Integrar navegação ao projeto pelo Mission Control e evoluir as tarefas existentes para próximo passo, checklist e exportação Markdown.

## Onda 3 — Mission Control, Project Health e Development Planner

- Mission Control reúne projetos ativos e arquivados, contagem com base na última observação Git conclusiva, tarefas pendentes, continuidade e diagnósticos com navegação ao projeto. A lista de tecnologias reflete inspeções explícitas da sessão. A demo fixa tem 4 projetos ativos, 0 arquivados, 1 com alterações observadas e 2 tarefas pendentes.
- Project Health expõe identificador, categoria, estado, evidência, explicação, recomendação e limites para autorização revogada, inspeção Git parcial, alterações Git, manifests, documentação e requisitos de ferramenta. Presença de arquivo e status manual têm semânticas próprias. Diagnósticos de lockfile ausente e de release ainda não foram adicionados.
- Development Planner mantém notas e tarefas legadas. Acrescenta categorias pesquisáveis, objetivo de versão, estado em andamento, próximo passo exclusivo por projeto e cinco modelos de checklist. Exportação Markdown pela área de transferência preserva o filtro em uso. SQLite migra transacionalmente para o esquema 3 e valida campos e limites. Um salvamento inválido preserva o próximo passo anterior.
- Verificações: Rustfmt, Clippy, 12 testes Rust, Svelte Check, 5 Vitest, build frontend e 5 Playwright aprovados. As capturas Chromium com fixtures estão em `docs/screenshots/v2`. Smoke nativo pendente.
- Arquivos: `src-tauri/src/storage.rs`, `src-tauri/tests/core.rs`, `src/App.svelte`, `src/model.ts`, `src/health.ts`, `src/planner.ts`, `src/demo.ts`, `src/model.test.ts`, `tests/demo.spec.ts`, guia de uso e capturas.
- Próximo passo da Onda 4: separar ações manuais de observações na Activity Timeline, deduplicar inspeções idênticas e criar a visão Workspace Security com revogação orientada pelo catálogo.

## Onda 4 — Activity Timeline, segurança e persistência

- Nova timeline com filtros de ação e observação, e horário de descoberta explícito. A DW-03 foi tratada no SQLite com impressão digital da observação Git. Registros genéricos de inspeção legados são removidos pela migração. A retenção é de 300 eventos.
- Workspace Security lista raízes, integra revogação e autoriza novamente pelo seletor. Limpeza transacional apaga histórico e estados de inspeção. A revisão da concessão impede a gravação tardia de resultados Git após revogação, renovação ou limpeza. O lançamento externo retirado na Onda 1 permanece indisponível.
- Esquema 4 preserva os dados anteriores e mira alterações apenas nas tabelas de projetos e atividades. Testes verificam deduplicação, retenção, remoção, rejeição de revisão antiga e limpeza.
- Arquivos principais: `src-tauri/src/storage.rs`, `src-tauri/src/main.rs`, `src-tauri/src/git_status.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, `src-tauri/tests/core.rs`, `src/App.svelte`, modelos de interface e testes. Continuidade da onda: validação visual e medição da Onda 5.

## Onda 5 — Identidade e DW-02

- Identidade Midnight, Mineral Sage e Solar Gold consolidada com navegação desktop, foco visível, atalho de teclado para conteúdo e movimento reduzido. Capturas verificadas em Chromium e na WebView real.
- PSS direto mediano de 360,3 MiB na V2 e 351,6 MiB na referência V1 reproduzida. O processo de conteúdo WebKit corresponde a cerca de dois terços do PSS V2. A meta experimental de 200 MiB ficou pendente. O diagnóstico mantém backend Rust e WebView inalterados em arquitetura.
- Arquivos principais: `src/style.css`, `src/App.svelte`, `scripts/desktop_benchmark.py`, `scripts/desktop_smoke.py`, capturas e [benchmarks DW-02](benchmarks-v2.md). Continuidade da onda: smoke, auditoria e pacote local da Onda 6.

## Onda 6 — Encerramento V2

- Rustfmt, Clippy, 13 testes Rust, Svelte Check, 5 testes Vitest, build frontend e 6 Playwright aprovados. Smoke de produção Tauri aprovado com cinco projetos e reinicialização, registro de uma alteração deduplicada no histórico, revogação e novas leituras negadas.
- npm audit reportou 0 vulnerabilidades. Cargo Audit reportou chrono sem manutenção no lockfile, fora da árvore de dependências ativa no desktop Linux. Actions fixadas por SHA, com acesso somente de leitura.
- Binário Linux x86_64 e DEB locais, capturas nativas e do navegador, benchmarks, documentação e ZIP de fontes. O DEB foi inspecionado e seu ELF extraído chegou à janela. Instalação em Debian/Ubuntu, AppImage e benchmark KDE/Wayland seguem ao backlog.
- Arquivos principais: `.github/workflows/ci.yml`, `scripts/desktop_smoke.py`, `tests/demo.spec.ts`, `docs/validation-v2.md`, `docs/backlog-v3.md`, `README.md` e guia de instalação. Registro completo em [validação da V2](validation-v2.md). Melhorias remanescentes no [backlog da V3](backlog-v3.md).

## DW-04 e versão 0.2.0

- DW-04: a evidência da V1 localiza o acesso à propriedade `standard::size` no GTK 3 pelo seletor nativo usado por Tauri/RFD. O aplicativo não cria `GFileInfo`. Não foi obtido backtrace nesta sessão: `ptrace` foi negado e o Xvfb falhou por conflito de namespace/socket no `/tmp/.X11-unix`. Não há impacto funcional ou de integridade demonstrado. Nenhuma mensagem ou verificação foi ocultada. Encaminhado à V3 em [DW-04](dw-04.md).
- Manifestos npm, Cargo e Tauri, e lockfiles npm e Cargo, atualizados para 0.2.0. Referências V1 a 0.1.0 mantidas como históricas.
- chrono 0.4.45 consta no lockfile por dependência opcional de serde_with. A árvore Linux desktop não o inclui entre dependências compiladas.
