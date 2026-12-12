# explorer-tap-rs

Base Rust da reimplementação compatível com o `ExplorerTAP.dll` oficial
2026.4.

## Estado

Esta etapa contém:

- crate `cdylib` para Windows;
- ABI COM `ITaskbarAppearanceService`;
- assinatura compatível de `InjectExplorerTAP`;
- definição da API versionada.

Ainda falta portar a parte que exige maior cuidado:

1. injeção segura no processo Explorer;
2. inicialização do XAML Diagnostics;
3. observação da árvore visual;
4. criação e registro do proxy COM;
5. pincéis Solid, Acrylic e Blur;
6. testes x64/ARM64.

A DLL oficial continua sendo usada pelo aplicativo até a paridade funcional.
