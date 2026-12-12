# Comparação funcional com TranslucentTB

Alvo validado deste controlador: **Windows 10/11 x64 e ARM64**. Os efeitos
XAML completos continuam validados principalmente no Windows 11.
O backend continua sendo ExplorerTAP 2026.4 oficial, sem alterações.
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
| Menu claro/escuro (extra) | Segue SystemUsesLightTheme; não modifica preferências do Windows e respeita alto contraste |
| Regras por processo, classe e título | Implementado; processo sem diferenciar maiúsculas, classe exata, título como substring literal |
| Aparência de regra quando janela fica inativa | Implementado via `inactive` |
| Ignorar janelas | Implementado por processo, classe e título |
| Linha da taskbar por estado | Implementado |
| Múltiplos monitores e mudanças de DPI | Implementado; reconexão física e builds distintas exigem validação adicional |
| Windows 10 | Controlador e configuração compatíveis; taskbar XAML/ExplorerTAP pode não oferecer todos os efeitos |
| ARM64 | Build nativa preparada; requer `ExplorerTAP.dll` ARM64 correspondente |
| Iniciar com o Windows | Tarefa `ONLOGON` sem administrador, antes da lista HKCU\Run; fallback automático para HKCU\Run |
| Persistência / recarga automática do arquivo | Implementado, gravação atômica e notificação nativa de diretório |
| Idioma automático e escolha manual | Português, inglês e espanhol; outros idiomas usam inglês |
| Restaurar barra ao sair / quando processo morrer | Implementado pelo backend oficial |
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
