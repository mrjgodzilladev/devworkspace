# Auditoria direcionada do DevWorkspace 0.1.0

## Avisos GLib/GIO

No CachyOS com GLib 2.90.2, GTK 3.24.52 e WebKitGTK 2.54.4, um teste direto em C criou um `GFileInfo` vazio e chamou `g_file_info_get_size`. O GIO emitiu exatamente os avisos investigados, incluindo `gfileinfo.c:1865`. Isso confirma o emissor e a condição imediata. Algum chamador pediu o tamanho de uma entrada cujo objeto não continha `standard::size`. O teste propositalmente incompleto não reproduz o caminho pelo qual o aplicativo teria recebido esse objeto. [API Gio.FileInfo.get_size](https://docs.gtk.org/gio/method.FileInfo.get_size.html)

A revisão local mostra que o DevWorkspace entrega a escolha de pastas a `tauri-plugin-dialog` 2.9.0, que usa o backend GTK3 de `rfd` 0.18.0. Esse backend chama `gtk_file_chooser_native_new`. GTK 3.24.52 chama `g_file_info_get_size` ao montar as colunas de tamanho do seletor. O explorador próprio obtém tamanhos de metadados Linux por descritor. O Rust e o frontend do projeto não chamam a API do GIO nem criam objetos `GFileInfo`. [Código do seletor GTK 3.24.52](https://github.com/GNOME/gtk/blob/3.24.52/gtk/gtkfilechooserwidget.c#L4811-L4818)

O seletor GTK isolado, com uma fixture local, abriu e navegou em Xvfb sem emitir o par de avisos. O smoke Tauri em Xvfb também passou, incluindo cadastro, importação e persistência, e os dois avisos específicos não apareceram no log dessa execução. A evidência do código aponta para o seletor GTK como o candidato mais forte. Falta a pilha da ocorrência original para confirmar o chamador ou atribuir participação ao WebKitGTK, ao KDE, ao portal ou a um provedor de arquivos. Mantenho essa limitação aberta porque os testes usaram X11 isolado e pastas locais fictícias. O backend de diálogo e o tratamento dos avisos permanecem como estavam.

## Dependências

- `chrono 0.4.45` consta como a dependência opcional `chrono_0_4` de `serde_with 3.25.0`, que chega por `tauri-utils`. O `cargo metadata` inclui a entrada no grafo de resolução, e lista apenas `alloc`, `default`, `macros` e `std` como features ativas de `serde_with`. O `cargo tree --locked --target all --all-features -i chrono@0.4.45` retornou `nothing to print`. Os 443 eventos `compiler-artifact` do build release com `custom-protocol` não incluem `chrono`. O lockfile Rust foi preservado e a auditoria com a base local manteve o aviso de pacote sem manutenção. [Resolução de features do Cargo](https://doc.rust-lang.org/cargo/reference/resolver.html#features) · [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)
- A migração adotou `@lucide/svelte 1.87.0`, que declara Svelte 5 como peer, no lugar de `lucide-svelte 0.468.0`. Os imports existentes continuaram disponíveis. O lockfile npm substituiu o pacote anterior e o bundle JavaScript mudou de 37,76 para 37,82 kB gzip. [Guia Lucide para Svelte](https://lucide.dev/guide/svelte/migration)

## Correções de publicação

- O Git Inspector passou a informar sempre que objetos em packfiles ficam fora da inspeção e que histórico e staging podem ficar parciais. A mesma área explica que o aplicativo não calcula divergência upstream e que referências locais podem estar desatualizadas. O README e o teste Playwright refletem esses limites.
- O `.gitignore` protege diretórios de compilação e distribuição, executáveis de nomes e extensões previstos, pacotes, ZIPs, bancos e auxiliares SQLite, backups pendentes e configurações locais comuns. Foram conferidas amostras com `git check-ignore --no-index`, incluindo os dois lockfiles, a configuração de CI e as capturas versionáveis. Os padrões atuam sobre nomes de arquivos. Caminhos pessoais colados dentro de arquivos versionáveis continuam sujeitos à revisão de conteúdo.

## Verificação

Passaram Rustfmt, 7 testes Rust, Clippy com `-D warnings`, Svelte Check, 4 testes Vitest, 5 testes Playwright e os builds web e release. A build auditada Linux x86_64 tem 18.660.312 bytes. O Cargo Audit consultou a base local e terminou com o aviso de `chrono` descrito acima.

O executável, o .deb e o ZIP locais foram atualizados para a revisão auditada. O pacote foi gerado e tem sua estrutura conferida, enquanto a instalação em Debian ou Ubuntu segue pendente.
