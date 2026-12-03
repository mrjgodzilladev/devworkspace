# Modelo de ameaças e permissões

Um diretório de projeto pode conter arquivos malformados, symlinks, configurações inesperadas, arquivos especiais ou conteúdo alterado durante uma inspeção. A aplicação trata nomes e conteúdos como dados. A interface renderiza prévias como texto e restringe navegação da WebView à origem empacotada ou ao servidor local de desenvolvimento.

## Diretórios e prévias

Cada cadastro exige um seletor nativo ou confirmação de candidatos encontrados em uma pasta selecionada. O backend armazena o caminho absoluto e a identidade de dispositivo e inode. Ao abrir o projeto, compara a identidade com a concessão registrada. A resolução de caminhos relativos usa `openat2` com `BENEATH`, `NO_SYMLINKS` e `NO_XDEV`. Uma prévia prende o inode antes de verificar tipo, número de links e tamanho. A leitura reabre esse descritor por procfs e aplica um segundo limite durante o consumo. A abertura inicial da raiz também rejeita symlinks.

A política exclui nomes sensíveis comuns, como .env, .ssh, .git, .aws, .codex, .npmrc e famílias de credenciais, bancos e chaves. A lista é heurística. Segredos armazenados em arquivos aparentemente comuns continuam possíveis. Revogar acesso impede novas operações. Uma inspeção já iniciada pode continuar no descritor que havia aberto.

## Git

A inspeção usa um leitor delimitado para HEAD, referências locais e commits em objetos avulsos. git2 oferece APIs compactas sobre libgit2 e carrega uma dependência nativa adicional. gix oferece um modelo de confiança e componentes em Rust, com configuração própria para permissões, mas sua API de repositório exigiria verificar cuidadosamente acesso a worktrees, alternates e resolução de objetos. As operações atuais usam descritores da raiz e evitam caminhos derivados de configuração. A biblioteca flate2 decodifica objetos avulsos com limites de entrada e saída. Worktrees e submódulos com ponteiros .git são recusados. Histórico compactado pode aparecer parcial. O status compara índices SHA-1 v2/v3, árvores avulsas e bytes de arquivos elegíveis. Índices compactados especiais, filtros, atributos, configurações globais, divergência upstream, reftable e validação criptográfica do conteúdo de objetos ficam fora da leitura. A enumeração de não rastreados usa regras locais de .gitignore e info/exclude com limites.

## Processos

O backend usa programas predefinidos em `/usr/bin`. A detecção de versões limpa o ambiente, usa diretório neutro, encerra processos auxiliares pelo prazo e não consulta configurações de shell. Ações de interface são encaminhadas separadamente ao Dolphin, VSCode e Konsole após validar o projeto. A configuração padrão do editor é preservada. Abrir um caminho delega ao aplicativo externo a resolução do nome e suas próprias políticas, inclusive Workspace Trust. O comando Codex é oferecido para cópia.

## Inventário IPC

A capability `main` enumera as permissões de cada comando personalizado. O plugin de diálogo é chamado pelo Rust e a interface não recebe permissões do plugin, acesso genérico a arquivos, shell ou SQL. Não há origens remotas autorizadas.

| Comandos | Escopo |
| --- | --- |
| `catalog`, `theme`, `backup` | Dados privados do aplicativo e temas enumerados |
| `register`, `discover`, `import` | Seletor nativo, candidatos temporários e limites de importação |
| `edit`, `revoke`, `remove`, `save_item` | Registros identificados com validação e consultas parametrizadas |
| `availability`, `stack`, `git`, `entries`, `search_files`, `preview` | Diretórios individualmente autorizados e operações restritas |
| `cancel` | Cancelamento cooperativo de busca, descoberta e disponibilidade |
| `tools`, `open_external` | Verificações e ações com executáveis e argumentos predefinidos |

## Dados privados

SQLite usa diretório 0700, arquivo 0600, migração transacional, foreign keys e secure delete. O backup é criado em arquivo privado temporário e renomeado após sincronização. A remoção de projetos elimina seus registros e notas associadas do banco ativo. Backups existentes preservam o estado que tinham ao ser criados. Secure delete do SQLite não equivale a apagar dados de snapshots, backups ou mídias que mantenham cópias anteriores.
