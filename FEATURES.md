# Comparação funcional com TranslucentTB

Release 0.3.3: **Windows x64**, com efeitos XAML direcionados ao Windows 11.
ARM64 e builds distintas do Shell exigem compilação e validação adicionais.
Backend padrão Rust TAP; ExplorerTAP 2026.4 oficial como alternativa.
“Implementado” não significa testado em todas as builds do Windows.

| Recurso do original | Estado nesta versão |
|---|---|
| Normal / Opaca / Transparente / Blur / Acrílico | Implementado |
| Cor RGB + alpha + prévia ao vivo | Editor RGBA nativo, prévia em todos os monitores, Cancelar restaura o estado |
| Aparências por janela visível e maximizada | Implementado, por monitor e com prioridade por ordem Z |
| Iniciar aberto | WindowsUdk ShellViewCoordinator e evento de visibilidade; fallback público IAppVisibility |
| Pesquisa aberta | WindowsUdk ShellViewCoordinator (Search e FindInStart); fallback experimental por processo |
| Visão de Tarefas aberta | WindowsUdk ShellViewCoordinator; fallback experimental por MultitaskingViewFrame |
| Economia de bateria / energia | Implementado: status de energia e notificações dos GUIDs públicos |
| Na bateria (extra) | Estado independente de economia, ativado por alimentação da bateria sem carregador |
| Menus / Sobre (extra) | Menus e Sobre escuros, opacos; respeita alto contraste |
| Regras por processo, classe e título | Implementado; processo sem diferenciar maiúsculas, classe exata, título como substring literal |
| Aparência de regra quando janela fica inativa | Implementado via `inactive` |
| Ignorar janelas | Implementado por processo, classe e título |
| Linha da taskbar por estado | Implementado |
| Múltiplos monitores e mudanças de DPI | Implementado; reconexão física e builds distintas exigem validação adicional |
| Windows 10 | Controlador e configuração compatíveis; taskbar XAML/ExplorerTAP pode não oferecer todos os efeitos |
| ARM64 | Não publicado na 0.3.3; requer build de ambos os componentes e validação |
| Iniciar com o Windows | Tarefa `ONLOGON` sem administrador, antes da lista HKCU\Run; fallback automático para HKCU\Run |
| Persistência / recarga automática do arquivo | Implementado, gravação atômica e notificação nativa de diretório |
| Idioma automático e escolha manual | Português, inglês, espanhol, italiano, hindi, ucraniano, chinês, japonês, francês, russo, alemão, coreano, polonês, holandês e turco |
| Restaurar barra ao sair / quando processo morrer | Implementado pelo Rust TAP, com wait callback sem polling |
| Ocultar ícone da bandeja | Não implementado, para preservar um caminho acessível para sair e restaurar |
| Aero Peek / taskbar clássica no Windows 10 | Fora do alvo atual |
| RoundedTB / ExplorerPatcher | Não certificados; podem substituir a taskbar XAML esperada |
| Todas as chaves do JSON original | Não; o controlador tem esquema próprio documentado |
| Menus Fluent/XAML e demais traduções do original | Não; menus Win32 nativos foram escolhidos para reduzir dependências |
| Atualizações via Microsoft Store / MSIX | Não; distribuição portátil |

## Prioridades

Economia de energia > Na bateria > Visão de Tarefas > Iniciar (monitor) > Pesquisa (monitor) >
regra da janela maximizada superior ou da janela em primeiro plano >
maximizada > visível > desktop.

Não é possível prometer “todos os recursos, melhor em qualquer máquina”
com base apenas em compilação. O contrato WindowsUdk foi integrado a partir
do IDL do original, com liberação de referências e assinatura dos eventos.
Como é uma API privada do Windows, indisponibilidade é registrada no diagnóstico;
os fallbacks não têm a mesma garantia e permanecem experimentais.
