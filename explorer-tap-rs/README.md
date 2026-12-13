# explorer-tap-rs

Reimplementação Rust do componente ExplorerTAP 2026.4, adotada como padrão na
release 0.3.2 após teste experimental confirmado pelo usuário.
A alternativa oficial permanece disponível com `--official-tap`.

## Estado

Implementado e conectado no código:

- crate `cdylib` para Windows;
- ABI COM `ITaskbarAppearanceService`;
- exportação `InjectExplorerTAP` e proxy COM local compatível;
- `DllGetClassObject`, factory `TAPSite`/`IObjectWithSite` e API versão 4;
- gerenciamento de referências COM por RAII, limitado ao apartamento;
- callback COM `IVisualTreeServiceCallback2` com `QueryInterface`,
  `AddRef`, `Release`, despacho de Add/Remove e liberação de BSTRs;
- chamadas a `IXamlDiagnostics` para converter handles/objetos;
- carregamento de `Windows.UI.Xaml.dll` do diretório de sistema e chamada a
  `InitializeXamlDiagnosticsEx` com novas threads por tentativa;
- bootstrap por hook `WH_CALLWNDPROC` na thread da barra do Explorer;
- associação source/root/frame e registro de BackgroundFill/BackgroundStroke;
- transporte WM_COPYDATA de tamanho fixo, sem ponteiros XAML entre processos;
- pincéis sólido e acrílico, e blur com GaussianBlur/Flood/Composite;
- agregação WinRT de `XamlCompositionBrushBase` e overrides de conexão;
- restauração ao fechar o controlador por wait callback, sem polling periódico.

## Validação e limitações

**Não é homologado para todas as builds do Windows.** Compilação e testes não
provam compatibilidade completa com o Explorer de todas as versões do Windows.

Validado localmente em x64:

- contratos COM, identidade, referências e layout;
- carregamento do binário e ativação da factory nativa;
- criação/aplicação/restauração de pincéis em uma XAML Island isolada;
- carregamento da DLL nesse host, assinatura XAML Diagnostics e transporte IPC.

Pendente: teste end-to-end no Explorer real, reinício do Explorer, múltiplos
monitores/threads XAML, mudanças de tema e validação ARM64.

`KillExplorerWhenPackageUninstalls` retorna `E_NOTIMPL`: este componente não
gerencia pacotes MSIX e não deve encerrar o Explorer por alteração de pacote.
O controlador atual não usa esse método.

O transporte é próprio; não implementa o registro ROT/proxy MIDL do binário
oficial. A compatibilidade fornecida é a ABI usada pelo controlador Rust.

## Referências e licença

Port baseado no código GPLv3 do TranslucentTB e seus colaboradores:
https://github.com/TranslucentTB/TranslucentTB/tree/2026.4/ExplorerTAP

Contratos de callbacks e `IXamlDiagnostics` conferidos em `xamlOM.h` do SDK:
https://github.com/microsoft/win32metadata/blob/main/generation/WinSDK/RecompiledIdlHeaders/um/xamlOM.h

A licença GPLv3 do projeto está em `../LICENSE.md`.

## Validação isolada

```powershell
cargo test --manifest-path explorer-tap-rs/Cargo.toml --offline
cargo clippy --manifest-path explorer-tap-rs/Cargo.toml --all-targets --offline -- -D warnings
```

Build e testes nativos isolados (não injeta no Explorer):

```powershell
powershell -NoProfile -File tools/build-rust-tap.ps1 -NativeXamlTests
```

Gera `experimental-rust-tap/ExplorerTAP.Rust.Experimental.dll`, sem substituir
o binário oficial, instalar ou publicar release.

## Seleção explícita no controlador

Somente em ambiente de teste, com o controlador recompilado a partir destas
fontes: coloque a DLL experimental ao lado do EXE e use
`--experimental-rust-tap`. O cache da DLL é separado do cache oficial.
O argumento `--self-check --experimental-rust-tap` apenas carrega a DLL e
verifica o export; **não** testa a injeção.

Sem a opção experimental, a 0.3.2 carrega `ExplorerTAP.Rust.dll`.
Use `--official-tap` para escolher `ExplorerTAP.dll` oficial explicitamente.
Não execute dois controladores simultaneamente. Para testes end-to-end, prefira
uma VM/sessão limpa: DLLs XAML ficam presas no processo Explorer até ele terminar.
