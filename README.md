# DevWorkspace 2 — Developer Operations Studio

DevWorkspace é um aplicativo desktop local para acompanhar projetos de desenvolvimento. Reúne catálogo, leitura de Git, exploração de arquivos, toolchains e organização pessoal no mesmo lugar. Os dados ficam em um SQLite privado no Linux.

![Mission Control em 1440 × 900 na janela Tauri, com projetos fictícios](docs/screenshots/v2/tauri-1440x900.png)

## O que está disponível

- Cadastro e importação pelo seletor do sistema, com autorização individual, favoritos, etiquetas e busca.
- Mission Control com continuidade do trabalho, diagnósticos explicáveis e observações locais.
- Evidências de stack, requisitos declarados e alterações Git nos formatos suportados.
- Explorador somente leitura, com busca por nome, regras locais de ignore e prévia de texto.
- Inventário local de ferramentas, cópia manual de caminhos, autorizações e revogação por projeto.
- Development Planner com tarefas, notas, checklist, objetivos de versão e exportação Markdown.
- Activity Timeline com eventos de autorização e observações Git deduplicadas, retenção limitada e limpeza local.
- Temas claro, escuro e do sistema, atalhos e busca global.

O build tem como alvo Linux x86_64. O Git Observatory lê objetos avulsos. Objetos em packfiles podem deixar o histórico e a comparação do staging parciais. A divergência upstream (ahead/behind) fica indisponível nesta versão. A documentação de segurança descreve os limites para worktrees e índices especiais.

## Começar no CachyOS

Com GTK 3, WebKitGTK 4.1, Rust 1.100 ou mais recente e Node compatível instalados:

```sh
npm ci
npm run tauri dev
```

A demonstração no Chromium, com fixtures isoladas em memória, abre em `http://127.0.0.1:1420` após `npm run dev`. Ela permite navegar pelas telas e testar temas e registros fictícios.

- [Instalação, testes e build](docs/installation.md)
- [Uso e atalhos](docs/usage.md)
- [Arquitetura, sinais de stack e limites](docs/architecture.md)
- [Política de acesso, processos e inventário IPC](docs/security.md)
- [Validação da V2 e comparação V1/V2](docs/validation-v2.md)
- [Benchmarks DW-02](docs/benchmarks-v2.md)
- [Checkpoint](docs/IMPLEMENTATION-STATUS.md)
- [Backlog da V3](docs/backlog-v3.md)
- [Capturas](docs/screenshots/)
- [Licença MIT](LICENSE)
