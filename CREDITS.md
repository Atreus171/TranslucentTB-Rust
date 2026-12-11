# Créditos

## Esta versão

**[Atreus171](https://github.com/Atreus171)** — projeto, direção e identidade visual.

## TranslucentTB

Este aplicativo depende do trabalho da equipe **TranslucentTB** e de seus
colaboradores. A implementação dos pincéis XAML, a inicialização de XAML
Diagnostics e a integração dentro do Explorer são realizadas pelo
**ExplorerTAP.dll oficial 2026.4**, sem modificações.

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

## Logo

Imagem em alta resolução fornecida pelo usuário:
`TB Rust logo R.png`.
O arquivo foi preservado em `assets/logo-original.png`.
Os tamanhos do ICO são derivados diretamente desse arquivo, sem redesenhar,
recortar ou remover elementos. Créditos e direitos de marcas contidas na
imagem permanecem com seus respectivos titulares.

## Dependências

Rust, serde, serde_json e windows-sys.
`embed-resource` e as ferramentas MSVC são usados somente na compilação.
O aplicativo não usa WebView, Electron, Tao nem tray-icon em tempo de execução.
Veja Cargo.lock e THIRD_PARTY.md.
