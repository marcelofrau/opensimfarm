# Referência agrícola do SimFarm 3000

## Catálogo DOS

Leitura dos 24 arquivos na instalação local `E:\PC\DOSBox\simfarm\SimFarm\CROPS`. Os nomes vêm do campo interno de cada arquivo, não dos nomes abreviados do DOS. O [leitor do OpenSimFarm](../engine/src/game/Crops.cpp#L106) lê os 70 bytes de parâmetros a partir de 5396. [`CropDef`](../engine/src/game/Crops.h#L25) define os offsets; o [mundo novo](../engine/src/game/WorldGen.cpp#L328) carrega os primeiros 16 cultivos da tabela nos slots iniciais.

Esta tabela registra valores da referência. As unidades internas de água, volume e preço não são intercambiáveis com as do remake. O preço de semente já inclui `max(5, P18 / 4)`; o preço-base da cultura é o valor bruto de `P14`.

| ID do remake | Arquivo DOS | Ciclo DOS | Semanas | Calor / frio | Água mín–máx | Semente / volume / preço-base |
|---|---|---|---:|---|---|---|
| `corn` | `CORN.CRP` | Anual | 12 | 166 / 0 | 14–18 | 32 / 289 / 150 |
| `wheat` | `WHEAT.CRP` | Anual | 34 | 0 / 0 | 4–7 | 5 / 1080 / 39 |
| `barley` | `BARLEY.CRP` | Anual | 34 | 0 / 0 | 3–7 | 5 / 758 / 41 |
| `potatoes` | `POTATOES.CRP` | Anual | 17 | 141 / 0 | 11–17 | 41 / 304 / 104 |
| `oats` | `OATS.CRP` | Anual | 34 | 0 / 0 | 4–7 | 5 / 990 / 37 |
| `rice` | `RICE.CRP` | Anual | 25 | 96 / 0 | 20–27 | 14 / 964 / 60 |
| `sorghum` | `SORGHUM.CRP` | Anual | 22 | 5 / 0 | 7–9 | 5 / 385 / 55 |
| `soybeans` | `SOYBEANS.CRP` | Anual | 17 | 141 / 0 | 2–4 | 5 / 637 / 65 |
| `cotton` | `COTTON.CRP` | Anual | 12 | 73 / 0 | 17–24 | 8 / 862 / 30 |
| `onions` | `ONIONS.CRP` | Anual | 22 | 122 / 0 | 7–9 | 113 / 383 / 119 |
| `tomatoes` | `TOMATOES.CRP` | Anual | 13 | 153 / 0 | 13–19 | 209 / 262 / 320 |
| `lettuce` | `LETTUCE.CRP` | Anual | 13 | 123 / 0 | 9–13 | 92 / 515 / 118 |
| `carrots` | `CARROTS.CRP` | Anual | 17 | 105 / 0 | 7–9 | 76 / 399 / 103 |
| `strawberries` | `STRAWBER.CRP` | Anual | 17 | 0 / 41 | 13–21 | 335 / 277 / 485 |
| `sugar_beets` | `SUGAR.CRP` | Anual | 41 | 43 / 0 | 3–5 | 13 / 105 / 871 |
| `peanuts` | `PEANUTS.CRP` | Anual | 22 | 0 / 0 | 7–9 | 17 / 2324 / 23 |
| `gladiolus` | `GLADIOLU.CRP` | Anual | 12 | 0 / 0 | 16–24 | 136 / 2736 / 30 |
| `sweet_corn` | Sem equivalente direto | — | — | — | — | — |
| `tobacco` | `TOBACCO.CRP` | Anual | 30 | 66 / 0 | 3–7 | 92 / 2188 / 27 |
| `sunflowers` | `SUNFLOWE.CRP` | Anual | 14 | 0 / 0 | 11–15 | 5 / 1279 / 34 |
| `grapes` | `GRAPES.CRP` | Perene | 47 | 136 / 0 | 7–10 | 91 / 38 / 2080 |
| `oranges` | `ORANGES.CRP` | Perene | 47 | 0 / 29 | 6–10 | 125 / 103 / 1904 |
| `almonds` | `ALMONDS.CRP` | Perene | 47 | 0 / 13 | 9–14 | 75 / 1443 / 91 |
| `apples` | `APPLES.CRP` | Perene | 47 | 0 / 70 | 10–17 | 100 / 2103 / 50 |
| Sem ID no remake | `SWEET.CRP` (**Sweet Potato**) | Anual | 17 | 147 / 0 | 12–16 | 43 / 345 / 120 |

O catálogo atual mantém milho-doce com balanceamento próprio e morango perene. Decidir se o remake preserva essas diferenças antes de habilitar o catálogo completo. O milho do remake continua com semente de $80, quatro semanas no cenário de referência, colheita de 64 e venda a $4 por unidade.

## Casos de referência: milho e maçã

Valores esperados calculados das rotinas C++ abaixo. São casos com entradas controladas; ainda não são traces de uma partida. Usam a escala original para testar a mecânica separadamente do balanceamento do remake.

### Crescimento semanal

Em [`WeeklyGrowth` e `GrowthRoutine`](../engine/src/game/Simulation.cpp#L967), iniciar cada cultura com idade, déficit térmico, frio e fase zerados. Fazer a semana coincidir com a fase do campo. Usar umidade 15 e nenhuma vala. O milho tem temperatura-base de 50 °F e necessita 166 unidades de calor por semana. A maçã não acumula déficit térmico e soma uma unidade de frio quando a temperatura fica abaixo de 45 °F.

| Semana | Temperatura (°F) | Idade de milho / maçã | Fase semanal de ambos | Déficit do milho | Estágio original do milho | Frio acumulado da maçã |
|---:|---:|---|---:|---:|---:|---:|
| 1 | 51 | 1 / 1 | 1 | 159 | 1 | 0 |
| 2 | 80 | 2 / 2 | 2 | 115 | 1 | 0 |
| 3 | 80 | 3 / 3 | 3 | 71 | 2 | 0 |
| 4 | 44 | 4 / 4 | 0 | 237 | 2 | 1 |
| 5 | 45 | 5 / 5 | 1 | 403 | 2 | 1 |

### Irrigação e estresse

Partir do mesmo estado inicial para cada linha: milho com fertilidade 200, zero pragas, ervas, doença, toxicidade e estresse. Forçar amostra aleatória `0` no ramo de penalidade. O alerta vem de [`FieldProblems`](../engine/src/game/Simulation.cpp#L526); a penalidade semanal vem de [`GrowthRoutine`](../engine/src/game/Simulation.cpp#L967).

| Umidade | Valas cheias / vazias | Faixa ajustada | Alerta | Penalidade | Aumento de estresse |
|---:|---|---|---|---:|---:|
| 12 | 0 / 0 | 14–18 | Seca | 128 | 1279 |
| 12 | 1 / 0 | 12–18 | Nenhum | 0 | 383 |
| 18 | 0 / 0 | 14–18 | Nenhum | 128 | 1279 |
| 19 | 0 / 0 | 14–18 | Excesso | 128 | 1279 |
| 19 | 0 / 1 | 14–20 | Nenhum | 0 | 383 |

### Colheita e rebrota

Com déficit e estresse zerados em [`HarvestValue`](../engine/src/game/Simulation.cpp#L1411), milho com idade 12 e preço 150 vale **4.334**. Se o estresse for 10.000, vale **3.673**. Maçã com idade 47 e preço 50 vale **10.514**. Esses são valores retornados pela função; o estoque mantém o volume original de 289 ou 2.103 separado da qualidade. Após a colheita, [`HarvestEnd`](../engine/src/game/Simulation.cpp#L1601) limpa o milho e mantém a maçã plantada, com idade 1 e déficit, frio, estresse e fase zerados.

Para a prova no Rust, comparar o estado após cada semana. Repetir com save após a semana 2 e exigir os mesmos valores das semanas 3–5.
