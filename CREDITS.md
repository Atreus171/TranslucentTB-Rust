# Créditos

## Esta versão

**[Atreus171](https://github.com/Atreus171)** — projeto, direção e identidade visual.

## TranslucentTB

Este aplicativo depende do trabalho da equipe **TranslucentTB** e de seus
colaboradores. A implementação dos pincéis XAML, a inicialização de XAML
Diagnostics e a integração dentro do Explorer foram portadas para Rust em
`explorer-tap-rs`, com base no **ExplorerTAP 2026.4** (GPLv3).
A DLL oficial sem modificações está incluída como backend alternativo.

- Projeto: https://github.com/TranslucentTB/TranslucentTB
- Autores destacados pelo projeto original: Ethan Smith (@ethanhs),
  Charles Milette (@sylveon), @MrAksel, @denosawr e todos os colaboradores.
- Colaboradores: https://github.com/TranslucentTB/TranslucentTB/graphs/contributors
- Licença: GNU GPLv3, incluída em LICENSE.md.
- Código correspondente: TranslucentTB-2026.4-source.zip.

O controlador Rust e a interface Win32 são uma implementação separada.
O módulo `coordinator.rs` usa a ABI de
`WindowsUdk/ShellViewCoordinator.idl` do TranslucentTB 2026.4, com a mesma GPLv3.
Não há afiliação nem endosso oficial do projeto TranslucentTB.


## Dependências

Rust, serde, serde_json, windows-sys, windows e windows-core.
`embed-resource` e as ferramentas MSVC são usados somente na compilação.
O aplicativo não usa WebView, Electron, Tao nem tray-icon em tempo de execução.
Veja Cargo.lock e THIRD_PARTY.md.
