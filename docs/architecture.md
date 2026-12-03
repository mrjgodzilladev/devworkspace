# Arquitetura

A janela Tauri usa a aplicação Svelte compilada localmente. O frontend envia operações específicas ao backend e converte respostas em estados de interface. A demonstração roda no navegador com um catálogo fictício em memória.

`main.rs` hospeda a janela, as rotas IPC e os workers. `storage.rs` mantém o catálogo, autorizações e dados locais. `filesystem.rs` abre as raízes e resolve caminhos via descritores Linux. `inspection.rs` contém heurísticas de tecnologias e a lista de comandos fixos de versões. `git.rs` lê metadados Git com resolução restrita. `git_status.rs` compara objetos avulsos, índice e arquivos autorizados. `git_ignore.rs` interpreta regras locais com a biblioteca ignore. Os testes do núcleo rodam com `cargo test --no-default-features --locked`.

## Detecção declarativa

Os marcadores incluem manifestos Cargo, Go, Node, Python, Maven, Gradle, Composer e Ruby, além de CMake, Docker e Compose. Extensões de arquivos na raiz complementam a detecção de linguagens. Dependências React, Vue, Svelte e Next em `package.json` identificam frameworks. Lockfiles identificam gerenciadores. O resultado diferencia os tipos de sinal. Uma ausência de indicadores deixa a stack desconhecida.

Scripts npm aparecem pelo nome validado. Makefile, Taskfile, Cargo e Go oferecem comandos convencionais informativos. O projeto é responsável por qualquer efeito quando o usuário decidir executar um comando copiado.

## Limites

- Catálogo de 200 projetos e 1.000 notas ou tarefas. Histórico de até 300 atividades.
- Descoberta de até três níveis, 500 diretórios visitados, 100 candidatos e orçamento de três segundos entre operações.
- Explorador com 500 entradas por página e até 5.000 entradas examinadas por diretório. Busca por nome em até 150 diretórios, cinco níveis e 250 resultados.
- Prévia UTF-8 de até 256 KiB. Metadados Git com limites próprios e até 100 commits por consulta.
- Dois workers concorrentes. A busca e a descoberta aceitam cancelamento cooperativo. Operações de kernel em mounts indisponíveis podem ultrapassar o orçamento entre chamadas.
- Consultas de versão com 800 ms por ferramenta. O resultado é mantido na sessão da interface e pode ser atualizado manualmente.
