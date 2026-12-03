# Validação do DevWorkspace 0.1.0

Ambiente de referência em 3 de dezembro de 2026. CachyOS x86_64, Linux 7.3.7-2-cachyos, Ryzen 7 5700G, 16 CPUs lógicas e cerca de 31 GiB de memória. A sessão do host é Wayland. O smoke gráfico usou um display X11 isolado em Xvfb, com WebKitGTK 2.54.4, GTK 3.24.52 e tauri-driver 2.2.0.

| Ferramenta | Versão observada |
| --- | --- |
| Rust / Cargo | 1.100.1 / 1.100.1 |
| Rustup | 1.29.3 |
| Rustfmt / Clippy | 1.11.0-stable / 0.1.100 |
| Cargo Audit | 0.23.0 |
| GCC / Git | 16.2.1 / 2.56.1 |
| Node / npm | 26.13.1 / 12.2.3 |
| Chromium | 158.0.8127.107 |
| Python / Go / uv | 3.14.10 / 1.27.4 / 0.13.12 |

O comando `rustup --version` imprimiu a versão e encontrou `Operation not permitted (os error 1)` no caminho de verificação do subprocesso dentro do sandbox. Rust e Cargo responderam diretamente e compilaram o aplicativo.

## Evidências

| Camada | Resultado |
| --- | --- |
| Rust | Rustfmt, Cargo Test e Clippy foram executados. Sete testes passaram. Um cobre o timeout do subprocesso de detecção e seis cobrem persistência, migração, corrupção, autorização, revogação, caminhos, manifestos e inspeção Git. |
| Svelte e TypeScript | Zero erros ou avisos no svelte-check. Quatro testes Vitest passaram. Os dados do adaptador de demonstração são mocks identificados. |
| Chromium | Cinco testes Playwright passaram, incluindo o fluxo de demonstração e quatro tamanhos de janela. |
| Desktop | A janela Tauri real abriu em WebKitGTK. O smoke selecionou diretórios pelo diálogo GTK, cadastrou e importou projetos fictícios, consultou stack, Git e arquivos via IPC, rejeitou traversal, verificou ferramentas, criou dados privados, exercitou busca global e temas e conferiu os dados em uma segunda sessão. |
| Dependências | Cargo Audit passou após atualizar libsqlite3-sys para 0.40.0. O relatório manteve o aviso RUSTSEC-2026-0543 sobre `chrono` no lockfile. |
| Build | O Tauri gerou um ELF otimizado Linux x86_64 e um .deb amd64. O conteúdo e os metadados do pacote foram inspecionados. |

Os PNGs `browser-*` são capturas da demonstração no Chromium. Os PNGs `tauri-*` são capturas da WebView real, com dados fictícios cadastrados no SQLite de teste. Ambas as séries incluem 1920 × 1080, 1440 × 900, 1280 × 720 e 1024 × 768.

## Medições exploratórias

A saída Vite foi 37,76 kB gzip para JavaScript, 2,63 kB para CSS e 0,27 kB para HTML. Total inicial de 40,66 kB, com compressão calculada por arquivo pelo Vite. O executável Linux mediu 18.661.464 bytes. O .deb mediu 5.645.634 bytes.

| Medida | Resultado no smoke |
| --- | --- |
| Sessão WebDriver até UI pronta | 0,718 s, incluindo criação de sessão. Cache do sistema operacional não reinicializado. |
| Git em fixture pequena | Mediana de 1,3 ms em oito consultas IPC consecutivas. |
| Descoberta de dois candidatos | 1.875,9 ms de ponta a ponta, incluindo interação automatizada com o diálogo GTK. |
| Processo Rust | 204.168 KiB RSS / 105.323 KiB PSS. |
| WebKit de rede | 64.420 KiB RSS / 31.430 KiB PSS. |
| WebKit de conteúdo | 270.456 KiB RSS / 170.127 KiB PSS. |
| Soma | 539.044 KiB RSS / 306.880 KiB PSS. |
| CPU em repouso | Amostra de cerca de 2 s. 0,98% Rust, 0,00% WebKit de rede, 2,95% WebKit de conteúdo, como frações de um núcleo. |

RSS soma páginas compartilhadas que podem aparecer em vários processos. PSS distribui o custo dessas páginas. A medição exclui o driver, o Xvfb e os serviços do sistema. A meta de 200 MiB de memória agregada ficou acima do limite no Xvfb. Inicialização realmente a frio, desempenho com repositórios médios, crescimento de memória de longa duração e consumo em uma sessão Wayland de uso diário ainda precisam de avaliação.

## Limites de verificação

Os testes de segurança exercitam fixtures e o IPC local. A avaliação de acessibilidade foi funcional, com teclado, largura, estados e temas. A instalação do .deb em Debian ou Ubuntu, a AppImage, a integração completa com ferramentas externas e o uso de Git compactado em repositórios grandes requerem validação adicional. O Git Inspector ainda não calcula divergência upstream.
