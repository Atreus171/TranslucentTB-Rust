# Translucent Rust 0.3.4

Controlador e backend **Rust/Win32 nativos**, portátil.
A release 0.3.4 disponibiliza Windows x64. ARM64 requer build e validação separados.
Usa **Rust TAP**, baseado no ExplorerTAP 2026.4, para os pincéis XAML da barra.
O backend oficial está incluído como alternativa explícita (`--official-tap`).
Não é um porte integral do TranslucentTB nem uma versão oficial dele.

## Objetivo do projeto

Este é um projeto **nativo, enxuto e orientado a desempenho**, criado com foco
em iniciar o mais rápido possível, consumir o mínimo de CPU e memória em
repouso e responder imediatamente às mudanças do Windows. O controlador evita
WebView, varreduras contínuas e workers permanentes: usa eventos Win32,
notificações de energia e reconexão sob demanda.

Sem **slop de engenharia**: cada recurso deve justificar seu custo de memória,
CPU e complexidade, com fallback seguro quando uma API não existir na versão
do Windows em uso.

O objetivo é obter a melhor combinação prática de velocidade, estabilidade e
baixo consumo, validada por medições reais em cada versão do Windows.

## Executar

Versão portátil: extraia `TranslucentRust-Windows10-11-x64.zip` e abra
`Translucent TB Rust.exe`, mantendo `ExplorerTAP.Rust.dll` na mesma pasta.
Para instalação tradicional, execute `Translucent TB Rust Setup.exe`; ele
solicita UAC e instala em `C:\Program Files\Translucent TB Rust`.
Feche versões antigas e o TranslucentTB original antes de abrir.
Não requer administrador. A primeira conexão pode levar até 35 segundos.

### Novidades da 0.3.4

- Backend Rust TAP adotado após teste experimental do usuário, com alternativa oficial.
- Menus nativos e diálogo Sobre escuros e opacos; alto contraste tem prioridade.
  Acrílico em popups Win32 não é aplicado para evitar fundos claros inconsistentes.
- Correção de regras de janela vazando entre monitores.
- Versão do EXE verificada contra Cargo.toml durante o build.
- Instalador registra desinstalação e aguarda o encerramento da instância anterior.

As APIs XAML do Explorer variam por versão do Windows. Os testes nativos isolados
passaram e o usuário confirmou o teste experimental, mas não há garantia de
compatibilidade com todas as builds, múltiplos monitores ou ARM64.

## Recursos

- Aparências Normal, Opaca, Transparente, Blur e Acrílico.
- Configuração independente de cor, opacidade, blur e borda por estado.
- **Na bateria**: estado independente, acima de Economia de bateria; ativa
  ao usar a bateria sem carregador e restaura a aparência ao conectar.
- O menu e o editor seguem o tema claro/escuro do **sistema Windows**,
  sem alterar o tema do Windows. Alto contraste é respeitado.
- Editor RGBA nativo com **prévia ao vivo**; Cancelar desfaz a prévia.
- Janelas visíveis/maximizadas e regras por monitor.
- Regras por processo, classe, título e variação `inactive`.
- Filtros de janelas ignoradas.
- Iniciar aberto e economia de bateria/energia.
- Pesquisa e Visão de Tarefas **experimentais**.
- Português, inglês, espanhol, italiano, hindi, ucraniano e outros idiomas, com detecção do idioma da interface do Windows,
  fallback para inglês e troca manual sem reiniciar.
- Inicialização opcional com o Windows via tarefa `ONLOGON` (prioridade antes
  da lista HKCU\Run), instância única e restauração ao sair.
- Opção **Verificar atualizações**: consulta a última release do GitHub, baixa
  o pacote correto e reinicia o aplicativo após atualizar.
- Gravação atômica das preferências e recarga automática após salvar no editor.
- Tela **Sobre e créditos** ao TranslucentTB; fontes e GPLv3 incluídos.

Veja **FEATURES.md** para uma comparação completa, incluindo as lacunas.
Compatibilidade com toda build do Windows ou com modificadores de taskbar
não é garantida.

## Otimizações

Sem Tao, tray-icon, WebView ou worker próprio em repouso.
Os eventos do Windows substituem as varreduras a cada 800 ms. Um watchdog de
10 segundos mantém a recuperação sem atualizar o efeito continuamente.
O modo estático não enumera janelas de aplicativos nem consulta executáveis.
Veja **PERFORMANCE.md** para medições e limites da comparação.

## Configuração

`%LOCALAPPDATA%\TranslucentRust\settings.json`

Use **Configuração e regras…**. O arquivo é recarregado automaticamente;
**Recarregar configuração** também está disponível. Arquivos inválidos não
substituem a configuração ativa.

- `language`: `auto`, `pt`, `en`, `es`, `it`, `hi`, `uk` (entre outros).
- Estados: `desktop`, `visible_window`, `maximized_window`, `start_opened`,
  `search_opened`, `task_view_opened`, `on_battery`, `battery_saver`.
- `null` desativa um estado opcional.
- Cores: `#RGB`, `#RGBA`, `#RRGGBB` ou `#RRGGBBAA`.
- Alpha `00` é transparente; `FF` é opaco.
- `blur_radius`: 0 a 750.
- `process_rules`: regras por `process_name`, `window_class`, `window_title`,
  `appearance` e opcionalmente `inactive`.
- `ignored_windows`: filtros com processo, classe e/ou título.
- Processo não diferencia maiúsculas; classe é exata; título usa substring
  literal, não expressão regular.

`settings.example.json` mostra um exemplo. Preferências antigas continuam
válidas; novos campos usam valores padrão.

## Diagnóstico e CLI

O menu **Abrir diagnóstico** mostra
`%LOCALAPPDATA%\TranslucentRust\diagnostics.log`.

```powershell
.\Translucent TB Rust.exe --self-check
.\Translucent TB Rust.exe --shutdown
.\Translucent TB Rust.exe --preview blur --language es --exit-after-ms 30000
```

`--self-check` verifica DLL/COM/ícone sem injetar no Explorer.
`--preview clear|blur|opaque` e `--language auto|pt|en|es|it|hi|uk` criam uma sessão
temporária que não salva preferências; `opaque` usa magenta para diagnóstico.
`--shutdown` solicita encerramento normal da nova versão.

## Compilar

Requer Rust x86_64-pc-windows-msvc, MSVC Build Tools e Windows SDK:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

O script gera ICO a partir de `assets/logo-original.png`, executa testes,
compila, valida o SHA256 do pacote oficial e empacota fontes/licenças.
Saída: `dist/`, `TranslucentRust-Windows10-11-x64.zip` (portátil) e
`dist/Translucent TB Rust Setup.exe` (instalador).

Para compilar ARM64, instale o alvo Rust correspondente e execute:

```powershell
rustup target add aarch64-pc-windows-msvc
powershell -File .\build.ps1 -Architecture arm64
```

O controlador, menus e configuração funcionam no Windows 10. A integração
XAML completa depende do `ExplorerTAP.dll` oficial e permanece direcionada à
taskbar XAML do Windows 11; no Windows 10 o processo inicia de forma segura,
mas efeitos específicos da taskbar podem não estar disponíveis.

## Desenvolvimento do backend Rust

O componente `explorer-tap-rs` implementa hook, serviço COM e pincéis XAML em Rust.
O app usa esse backend por padrão na 0.3.4. Build, testes isolados, limitações e a opção
`--experimental-rust-tap` estão em [explorer-tap-rs/README.md](explorer-tap-rs/README.md).

**GPLv3**. Consulte CREDITS.md, THIRD_PARTY.md e LICENSE.md.
