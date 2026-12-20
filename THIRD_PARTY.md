# Componentes de terceiros

Este aplicativo combina controlador e backend Rust derivados dos contratos e
do código GPLv3 do TranslucentTB. A DLL oficial está incluída como alternativa.
Não é um porte integral do TranslucentTB para Rust nem uma versão oficial dele.

## ExplorerTAP.dll — TranslucentTB 2026.4, x64

- Autores: equipe TranslucentTB e colaboradores.
- Licença: GNU General Public License, versão 3 (GPL-3.0).
- Binário oficial sem alterações:
  https://github.com/TranslucentTB/TranslucentTB/releases/tag/2026.4
- Código correspondente, incluído no pacote:
  `TranslucentTB-2026.4-source.zip`
- Origem:
  https://github.com/TranslucentTB/TranslucentTB/tree/2026.4
- SHA256 de ExplorerTAP.dll:
  `EE4051D9E1805DC9B940CAA77816423F9CBA31A9F9B5EA51DB840405D365D19C`

O controlador usa a interface COM descrita no arquivo upstream
`ExplorerTAP/ITaskbarAppearanceService.idl`. O backend oficial faz a injeção,
inicializa XAML Diagnostics e altera os pincéis da barra. O controlador não
executa o TranslucentTB.exe original.

O conjunto é distribuído sob GPLv3; veja LICENSE.md.
Créditos detalhados e atribuição do logo fornecido pelo usuário estão em CREDITS.md.
As dependências Rust e suas licenças constam em Cargo.lock e no registro crates.io.

## ExplorerTAP.Rust.dll — Rust TAP 0.3.4

Código em `explorer-tap-rs`, derivado do ExplorerTAP 2026.4, sob GPL-3.0-only.
Incluído em `TranslucentRust-source.zip`, junto ao controlador.
As dependências e versões do componente constam em `explorer-tap-rs/Cargo.lock`.
Não usa o proxy C++ MIDL do original; preserva a ABI usada pelo controlador
e transporta chamadas à thread XAML por IPC local de tamanho fixo.
