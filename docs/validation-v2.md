# Validação da V2

Baseline Git `98d465755dab0fb418f8df6c70fd79c2f8d19fad`, branch `feature/devworkspace-v2`. Validação em CachyOS x86_64, Linux 7.3.7-2-cachyos, Rust/Cargo 1.100.1, Node 26.13.1, npm 12.2.3 e WebKitGTK 2.54.4. O display do teste nativo foi X11 isolado em Xvfb.

| Área | V1 | V2 |
| --- | --- | --- |
| Visão geral | Catálogo, favoritos e informações recentes | Mission Control com continuidade e acesso contextual ao diagnóstico |
| Inspeção | Tecnologias e comandos declarados | Evidências de cinco ecossistemas, requisitos de runtime e Project Health |
| Git | HEAD, branches, objetos avulsos e status limitado | Referências remotas armazenadas no disco, comparação dos identificadores com HEAD e leitura parcial explícita |
| Planejamento | Notas, tarefas e exportação JSON | Categoria, estado, objetivo de versão, próximo passo, checklists e Markdown |
| Atividades | Eventos genéricos inclusive em consultas repetidas | Histórico com ações e observações, deduplicação, limite de 300 e opção de limpeza |
| Acesso | Raízes autorizadas, revogação e abertura externa por caminho | Workspace Security, revogação com revisão de concessão e abertura manual via cópia de caminho |

## DW-04

As mensagens GLib/GIO apontam acesso GTK a `GFileInfo.standard::size` pelo caminho do seletor. A origem candidata está documentada, mas a pilha do evento original não foi capturada. GDB não pôde usar ptrace e Xvfb falhou neste contexto. Não houve mudança de dependências ou supressão dos avisos. Consulte [DW-04](dw-04.md).

## Evidências e verificações

- Rustfmt e Clippy aprovados. Cargo Test aprovou 13 testes. Entre eles estão migração de registros V1, corrupção do banco, rollback do próximo passo, retenção e deduplicação, revisão da concessão, limites de leitura, symlinks, Git local e cinco stacks.
- Svelte Check sem erros ou alertas, 5 testes Vitest, build Vite e 6 testes Playwright aprovados. As capturas `browser-*` são demonstrações Chromium em quatro tamanhos. As capturas `tauri-*` são da janela WebKitGTK nativa nos mesmos tamanhos. Ambas as séries usam fixtures.
- O smoke com tauri-driver 2.2.0 cadastrou uma raiz pela seleção GTK e importou mais quatro raízes mediante confirmação. As fixtures representam Node/Svelte, Python, Rust, Go e HTML. O smoke verificou requisitos, inventário local, leitura Git, mudança de estado observada uma vez, prévia delimitada e travessia recusada, criação de notas e próximo passo, persistência após reinicialização, comando externo indisponível e leitura negada após revogação. A validação de revogação usa IPC real.
- A auditoria npm retornou 0 vulnerabilidades para 136 entradas no lockfile. Os marcadores de script de instalação aparecem em esbuild 0.28.2 e no opcional fsevents 2.3.3. A coleta não mediu a concentração de mantenedores nem verificou propriedade das contas de publicadores.
- Cargo Audit 0.23.0 consultou o snapshot RustSec `7a3b44c68` de 3 de dezembro de 2026, com 1.597 avisos na base e 429 dependências do lockfile analisadas. Não retornou avisos de vulnerabilidades e reportou um aviso de manutenção de chrono 0.4.45. A execução usou `--no-fetch --no-yanked`. O lockfile inclui chrono por serde_with, mas a feature correspondente não aparece na árvore ativa do desktop Linux. [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)
- checkout e setup-node estão fixadas nos SHAs oficiais das tags v4.4.0, consultadas diretamente no remoto das Actions. A CI tem permissão `contents: read` e o checkout usa `persist-credentials: false`. A configuração foi revisada localmente. [checkout v4.4.0](https://github.com/actions/checkout/releases/tag/v4.4.0) · [setup-node v4.4.0](https://github.com/actions/setup-node/releases/tag/v4.4.0)
- DW-01: a abertura externa foi retirada do IPC. DW-03: apenas transições do estado Git observável e ações de autorização geram registros neste escopo. DW-02: o PSS mediano V2 foi 360,3 MiB em Xvfb, acima da meta experimental de 200 MiB. [DW-01](dw-01.md) · [Segurança](security.md) · [Benchmarks](benchmarks-v2.md)

## Distribuição

O build de produção Linux x86_64 passou pelo smoke nativo no CachyOS. O empacotador criou o DEB amd64 de 5,51 MiB com o plugin oficial GStreamer e validação de hash no download. O DEB foi inspecionado e o ELF extraído abriu uma janela em Xvfb. Seu SHA-256 coincide com o do binário submetido ao smoke. A instalação do DEB em Debian ou Ubuntu e a AppImage ficam pendentes. O empacotador emitiu um aviso ao tentar adicionar o marcador de tipo de bundle ao ELF. O DEB contém dependências declaradas para GTK 3 e WebKitGTK 4.1.

Os artefatos locais ficam em `artifacts/v2`. O ZIP contém fontes, lockfiles, workflow, documentação e capturas. Os manifests, lockfiles e configuração Tauri agora identificam a geração como **0.2.0**. A distribuição continua local e sem publicação.

- Repositório sugerido: **devworkspace**.
- Descrição: **Central local-first para administrar, inspecionar e planejar projetos de desenvolvimento no Linux.**
- Commit sugerido: `feat: evolve DevWorkspace into a local developer operations studio`.

Consulte [comandos para CachyOS](installation.md) e [backlog da V3](backlog-v3.md).
