# Desempenho e metodologia

## Arquitetura 0.2.0

- Uma thread de interface escrita em Rust sobre Win32; sem framework de UI.
- GetMessage/MsgWaitForMultipleObjectsEx bloqueiam quando não há trabalho.
- WinEvent hooks fora do processo, com agrupamento de eventos em 35 ms.
- Verificação de recuperação a cada 10 segundos; não é uma atualização
  visual periódica nem recria os pincéis.
- O modo estático não enumera janelas de aplicativos nem abre processos.
- Nomes de processos e títulos só são consultados quando as regras precisam.
- Cache por barra preserva blur/acrílico inalterados.
- Prévia RGBA limitada a um lote por 16 ms; sem loop de renderização contínuo.
- Arquivo de configuração observado por handle de diretório, sem worker thread.
- Log limitado a 256 KiB + um arquivo anterior; alterações bem-sucedidas de
  sliders não geram log por frame.
- Logo carregado como ícone pequeno do recurso do EXE. O PNG em alta resolução
  não é decodificado pelo aplicativo em repouso.

## Linha de base observada

No mesmo computador, controlador 0.1.1, captura de 10,016 s:

| Métrica do controlador | 0.1.1 |
|---|---:|
| Working set | 20,20 MiB |
| Memória privada | 2,62 MiB |
| Tempo de CPU na janela | 0,03125 s |
| Threads observadas | 2 |
| Handles | 236 |

Resultados da nova versão serão registrados após a medição local.

## Reproduzir

Com o aplicativo aberto:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\measure-idle.ps1 -Seconds 15
```

O script é somente leitura: não ajusta prioridade, não esvazia working set,
não encerra programas e não força otimizações globais do Windows.
Executar várias amostras sob carga e em repouso é mais útil que uma única captura.

Working set inclui páginas compartilhadas. Memória privada é outra medida,
não se deve somar as duas. Tempo de CPU é do controlador, **não** do Explorer,
do compositor, da GPU ou do Wallpaper Engine. O backend usa memória no
Explorer e blur/acrílico exigem trabalho gráfico; portanto não se promete
“consumo zero” nem uma porcentagem de melhora universal.
