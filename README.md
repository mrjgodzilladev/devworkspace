# DevWorkspace

DevWorkspace é um aplicativo desktop local para acompanhar projetos de desenvolvimento. Reúne catálogo, leitura de Git, exploração de arquivos, toolchains e organização pessoal no mesmo lugar. Os dados ficam em um SQLite privado no Linux.

![Visão geral em 1440 × 900 com dados fictícios, capturada no Chromium](docs/screenshots/browser-1440x900.png)

## O que está disponível

- Cadastro e importação pelo seletor do sistema, com autorização individual, favoritos, etiquetas e busca.
- Inspeção de tecnologias, comandos declarativos e alterações Git em formatos locais suportados.
- Explorador somente leitura, com busca por nome, regras locais de ignore e prévia de texto.
- Detecção de ferramentas e ações explícitas para abrir o gerenciador de arquivos, o editor ou o terminal.
- Notas e tarefas privadas, exportação da seleção para a área de transferência e backup SQLite.
- Temas claro, escuro e do sistema, atalhos e busca global.

O build tem como alvo Linux x86_64. O Git Inspector lê objetos avulsos. Objetos em packfiles podem deixar o histórico e a comparação do staging parciais. A divergência upstream (ahead/behind) fica indisponível nesta versão. A documentação de segurança descreve os limites para worktrees e índices especiais.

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
- [Validação e desempenho](docs/validation.md)
- [Capturas](docs/screenshots/)
- [Licença MIT](LICENSE)
