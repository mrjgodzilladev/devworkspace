# DW-02 — Inicialização e memória

## Processo direto

CachyOS x86_64, kernel 7.3.7-2-cachyos, WebKitGTK 2.54.4, GTK 3.24.52, Xvfb 21.1.26 e renderização por software. Foram feitas três execuções alternadas de cada ELF com dados, configuração e cache XDG novos. O disco e as bibliotecas do sistema mantiveram o cache normal do SO. O cronômetro termina na primeira janela X11 mapeada, antes de garantir que o conteúdo Svelte terminou de carregar. RSS e PSS foram lidos de `/proc` três segundos depois. A soma PSS inclui somente o ELF Rust e descendentes WebKit detectados.

| Mediana, catálogo vazio | V1 local, 0.1.0 (histórica) | V2 |
| --- | ---: | ---: |
| Execução direta até janela visível | 70,8 ms | 70,5 ms |
| RSS do processo Rust | 184,9 MiB | 184,0 MiB |
| PSS agregado | 351,6 MiB | 360,3 MiB |
| PSS do processo de conteúdo WebKit | 231,1 MiB | 242,4 MiB |

A primeira janela V1 da série apareceu após 284,7 ms. As demais execuções usaram as condições de cache normal do host. A referência anterior de cerca de 300 MiB veio de outra sessão Xvfb. A comparação acima usa o mesmo ambiente para ambos os binários. O SHA-256 da V1 coincide com o manifesto local em `artifacts/SHA256SUMS`.

## Sessão nativa com WebDriver

| Etapa | RSS Rust | PSS agregado |
| --- | ---: | ---: |
| Catálogo vazio | 185,9 MiB | 359,5 MiB |
| Um projeto | 199,2 MiB | 374,3 MiB |
| Cinco projetos, antes da série | 200,5 MiB | 396,2 MiB |
| Cinco projetos, após 60 consultas de stack | 200,6 MiB | 400,3 MiB |

A janela reportou prontidão da interface em 1,070 s a partir do pedido de criação da sessão WebDriver. Foram 3,4 ms de mediana para oito consultas de Git via IPC e 1,1 ms de mediana para 60 consultas de stack via IPC nos cinco projetos fictícios. Nas duas amostras com cinco projetos, o RSS Rust aumentou 96 KiB e o PSS agregado 4.244 KiB. A maior variação ocorreu no processo de conteúdo. As amostras incluem custo de renderização, seletor GTK e WebDriver, e não permitem inferir uma tendência de longo prazo.

O build Vite gerou 120.024 bytes de JavaScript e 10.158 bytes de CSS, cerca de 43,11 e 2,86 kB compactados por gzip. Esses são tamanhos de arquivos. O processo WebKit inclui alocações nativas, renderização e JavaScript. O heap JavaScript isolado e a composição em KDE/Wayland ficaram sem medição.

**Meta experimental de 200 MiB não atingida.** O processo de conteúdo responde por cerca de 67% do PSS mediano da V2 em repouso e ultrapassa sozinho essa meta. Os relatórios de stack em memória são limitados a 24 projetos e atualizados pela navegação ou pela ação explícita.

## Reprodução

```sh
xvfb-run -a -s '-screen 0 2048x1280x24' dbus-run-session -- env LIBGL_ALWAYS_SOFTWARE=1 \
  python3 scripts/desktop_benchmark.py artifacts/devworkspace-linux-x86_64 src-tauri/target/release/devworkspace --runs 3
```

Na coleta, o Xvfb foi extraído para /tmp e iniciado com cookie X11 em vez de usar o wrapper xvfb-run. O script de [smoke desktop](../scripts/desktop_smoke.py) reproduz a série com cinco projetos e registra RSS/PSS por processo nas quatro etapas. As [amostras de inicialização](benchmarks-v2.json) mantêm KiB e milissegundos na unidade de coleta.
