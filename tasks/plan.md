# SimFarm 3000 — Guia de implementação para Terra e Sol

[Plano mestre e escopo M0–M7](../docs/simfarm-3000-plan.md) · [Fila de trabalho](todo.md) · [Handoff atual](handoff.md) · [Regras da simulação](../docs/simfarm-3000-sim-spec.md) · [Direção de arte](../docs/simfarm-3000-art-pipeline.md)

O primeiro objetivo é provar que uma pessoa consegue apontar, prever e construir no mapa certo. O segundo é provar que uma fazenda produz e vende uma safra sem depender da janela. Só então vale produzir em escala as telas e a arte. O M1 visual foi aceito no Windows (validação Linux adiada); **o marco atual é M2 (cartões 2A–2E + 2F clima/água e fertilidade/tratamentos concluídos; piloto 3D de milho implementado e pendente revisão visual; próximos passos: 24 culturas jogáveis e economia/cidade)**.

## Revisão de aceite visual do M1

O teste do Marcelo confirmou que o hover some fora do mapa e que as ferramentas respondem. O aceite ainda depende da câmera, da leitura do terreno, das conexões e do resultado da demolição. A revisão cabe em quatro entregas que podem ser avaliadas separadamente:

| Entrega | Resultado na janela | Depende de |
|---|---|---|
| Câmera | `Q`/`E` giram suavemente em quartos de volta, com hover alinhado durante a transição. O zoom abre até enquadrar a fazenda inteira no mapa e fecha mais que o limite atual. `WASD` segue os eixos da tela em qualquer rotação; duas teclas movem na diagonal. O pan para antes de perder o mapa de vista. | Projeção e picking já verificados em 1A. |
| Terreno e margens | Regiões de grama usam texturas próprias e transições suaves, sem um tom aleatório por célula. O rio usa trechos de margem retos, diagonais e curvas côncavas/convexas. O perímetro mostra espessura de solo com faces sombreadas. A margem diagonal e a espessura são visuais nesta revisão; a grade jogável continua a mesma. | Cena base da seed 1. |
| Construções e objetos | Estradas mais estreitas mostram solo nas laterais, acostamento e calçada onde couber. Estradas, cercas e valas ligam pontas, retas, curvas e junções pelos vizinhos, inclusive quando um trecho é removido. Árvores e outros objetos ficam sobre o chão; uma copa pode encobrir várias células sem aumentar a ocupação. | Separar superfície de chão e representação do que está sobre ela. |
| Demolição | Remover uma construção revela o chão que havia embaixo, com a mesma textura e cor. Limpar uma área de grama não pinta um retângulo de terra nua. A prévia, o limite de 64×64 e o cancelamento continuam iguais. Saves antigos continuam legíveis; quando um save antigo já perdeu o chão sob uma estrada, a regra de restauração precisa ser explícita. | Separação de chão e construções; checagem de compatibilidade com save v1. |

Escopo aprovado: separar o mapa jogável da representação visual de qualquer entidade. A mesma regra de âncora vale para árvores, casas, tratores, animais e NPCs. Uma casa pode ter ocupação real de várias células; retrato, malha ou sprite podem exceder essa área sem alterá-la. Provar a separação com os objetos estáticos já presentes no M1; tratores, animais e NPCs entram quando seus estados existirem no sim.

Ordem de revisão: câmera; chão e objetos persistentes; composição das margens, conexões e volumes; regressão na janela. Usar a mesma cena para comparar rio, perímetro, curvas, árvore e demolição antes/depois nas quatro orientações. HUD e menus seguem no M3.

Decisões para este incremento:

- Zoom com nove níveis, de 0,12× a 6×, mantendo a abertura inicial em 1×. Limitar o foco ao chão jogável, inclusive durante rotação e resize; o subsolo da borda não recebe ferramentas.
- A camada visual pode exceder os limites da célula que ancora o objeto. O renderer usa geometria no mundo, com oclusão pela altura real da representação, enquanto o picking das ferramentas continua no plano do chão.
- Água e grama geográficas pertencem ao chão; vias e adereços pertencem à camada de objetos. O render resolve conexões dos quatro vizinhos e atualiza esses vizinhos depois de cada edição. A margem diagonal nasce da interpolação visual entre células de água, sem alterar a simulação.
- Saves v1 continuam legíveis e uma leitura seguida de gravação mantém os bytes. Quando v1 não guardou a superfície sob estrada, árvore ou pedra, restaurar grama ao remover; sob ponte antiga, restaurar água. Novos saves e edições de construção usam v2.
- A composição do M1 foi aprovada como base visual. O acabamento passou pela revisão abaixo e consolidou-se na [direção 3D estilizada com texturas pintadas](../docs/simfarm-3000-art-pipeline.md#1-visual-bible--stylized-low-poly-3d--hand-painted-textures). Variantes de primavera, verão, outono e inverno preservam as âncoras e entram quando o sim fornecer data e clima em escala visual.

Revisão da primeira prancha: renderizar o mundo na resolução nativa. Sombras no chão acompanham o objeto correspondente. Validar três zooms, rotação, picking e construção após redimensionar para uma janela com dimensões ímpares.

### Revisão seguinte (histórico — substituído pelo passe 3D estilizado): sprites, luz e terreno

> **Nota histórica:** Os experimentos de `Arte 2D` com sprites discretos em 4 vistas (`farmhouse_view_*`, `oak_view_*`) e árvores em fatias voxel foram descartados após comparação na janela. A remoção das ondas finas no terreno (`meadow.png`) e a iluminação compartilhada (sol direcional + ambiente frio + sombras projetadas) foram incorporadas ao passe 3D estilizado abaixo.

| Ordem | Experimento na cena M1 | Evidência para aceite |
|---|---|---|
| 1 · Terreno | Comparar a grama atual com uma versão sem as ondas finas, usando manchas irregulares. Se ainda cintilar à distância, testar níveis pré-filtrados só no chão. | Capturas pareadas da mesma seed, em três zooms e durante a rotação. Os biomas continuam legíveis sem bandas repetidas ou cintilação perceptível. |
| 2 · Arte 2D | Provar uma casa e uma árvore com imagens isométricas desenhadas como sprites inteiros. Pintar volumes e grupos de folhas na silhueta; usar a pilha atual, se útil, só como guia. Preparar as vistas para `Q`/`E` e manter os pivôs atuais. | Comparar as quatro vistas e gravar a transição. Verificar ancoragem, troca de vista e oclusão entre dois objetos próximos. Só depois expandir para a prefeitura e as outras árvores. |
| 3 · Luz compartilhada | Comparar a cena plana com um preenchimento ambiente e um sol direcional de referência. Na copa, separar topo iluminado, massa interna e parte inferior. Separar sombra de contato da sombra que a copa ou a casa projeta no chão. | Luz e sombras seguem a mesma direção no mundo quando a câmera gira. Ao demolir uma árvore, a sombra some junto. Avaliar iluminação indireta dinâmica só se a comparação mostrar uma falta perceptível. |

O teste usa resolução nativa. A grade jogável, o picking e a ocupação continuam independentes da arte. Cada incremento deve abrir no Windows e passar a suíte de render. Antes de expandir o catálogo, rodar a suíte do workspace, Clippy e revisar a prancha com Marcelo.

### Passe 3D estilizado: infraestrutura e paisagem (aceito no Windows)

A nova referência para vegetação e volumes é Warcraft III: formas 3D estilizadas e texturas pintadas, com silhuetas fortes no zoom inicial. Os testes anteriores com sprites inteiros ficaram planos; arredondar os voxels do carvalho reduziu os degraus, mas deixou laterais cortadas. Usar malhas próprias de tronco, galhos e massas assimétricas de copa. Manter cartões 2D pontuais para folhas, mato e fumaça. A referência é visual; a arte do jogo continua original. Preservar iluminação, grade discreta, ocupação e picking já verificados.

| Cartão | Trabalho e dependência | Aceite na mesma seed |
|---|---|---|
| V1 · Faixas de estrada | Em `render/src/scenery.rs`, desenhar a faixa sobre o eixo da pista. Deduzir retas, curvas e cruzamentos das conexões pavimentadas; encaixar o ritmo entre células. A via continua conectada ao trecho de terra, onde a pintura termina. | Conferir reta longa, L, T, cruzamento, transição para terra e remoção de trecho. Faixas têm espaçamento regular, acompanham a curva e não atravessam o cruzamento. |
| V2 · Vala | Revisar seção em `scenery.rs`: borda de terra, talude e superfície de água rebaixada. Resolver a continuidade com os vizinhos antes de animar. | Conferir reta, curva, junção, ponta e válvula; água sem buracos ou aparente vazamento. Construir e demolir preserva o chão. |
| V3 · Água em movimento | Após V2, compartilhar a lógica visual de água entre a malha contínua do rio (`ground.rs`) e a faixa estreita da vala. Usar movimento lento em coordenadas de mundo, com menos contraste à distância. | Gravar rio e valas no mesmo enquadramento. A ondulação fica dentro da água, não salta em emendas, não gira com a câmera e não recria moiré. O movimento é visual, sem assumir fluxo hidráulico no sim. |
| V4 · Árvore 3D | Fazer primeiro um carvalho em `trees.rs` e `scenery.rs`, com galhos integrados, copas sobrepostas e paleta pintada. Comparar com o carvalho de fatias antes de substituir outras espécies. | Em quatro rotações e dois zooms, a copa continua assimétrica e legível; a base, a ocupação e a sombra permanecem coerentes. Sem degraus voxel nem laterais cilíndricas. |
| V5 · Vento | Após V4, mover levemente galhos e partes da copa, com fases diferentes por árvore. Tronco e raízes ficam firmes. | Gravar duas árvores no mesmo quadro. A copa se move pouco e em ritmos distintos; a sombra acompanha, sem tremor no tronco. |
| V6 · Bosques, mato e folhagem | Concentrar mais árvores nos mapas novos, em bosques com clareiras entre eles. Em `details.rs` e nos assets, agrupar tufos, folhas largas e pequenas flores em manchas mais densas. | Comparar a mesma seed. Preservar fazenda inicial, cidade, rio e saves existentes. Sem mato na pista, na vala ou na água; detalhe volta ao liberar grama. |
| V7 · Fumaça | Adicionar poucas partículas por chaminé ativa, com subida gradual, deriva leve e dissipação. Usar a representação 2D para o efeito e vincular o emissor ao edifício. | Ver fumaça nascer na boca da chaminé em qualquer ângulo, sem atravessar o telhado. A emissão para ao remover o edifício; partículas somem naturalmente. |
| V8 · Fauna ambiente | Começar com um pequeno bando de aves em voo e um tipo de animal selvagem em solo. Usar trajetórias no mundo e passo visual no renderer. Aves podem cruzar rio; o animal em solo segue trechos livres e contorna água e construções. | Ver o bando bater asas e cruzar a cena ao girar a câmera. Ver o animal andar sem atravessar água ou construção. Validar que nenhum bloqueia ferramentas ou entra no save. |

**Revisões:** V1–V3 primeiro; V4–V5 formam o piloto visual de vegetação; V6–V8 completam a camada de detalhes. Em cada lote, rodar a suíte do renderer e capturar a janela Windows. Antes de fechar o passe, rodar workspace e Clippy e conferir o mesmo percurso de rotação, zoom e arraste. Água, vento, fumaça e fauna ambiente usam tempo do renderer e não alteram saves, RNG ou simulação. Antes de expandir para todas as espécies, revisar silhueta e movimento do carvalho na janela.

## Próximo passe: sede, lavouras e cidade

### O que a referência confirma

| Sistema | Evidência em OpenSimFarm | Decisão para SimFarm 3000 |
|---|---|---|
| Sede | [`DrawHomestead`](../engine/src/game/Editing.cpp#L191) desenha uma casa de 2×2 e peças de pátio numa área de 3×3, com seis estágios (0–5). [`Simulation.cpp`](../engine/src/game/Simulation.cpp#L3251) liga os estágios ao caixa. | Usar o lote reservado de 8×8. Dar ao pátio piso, borda baixa e acesso próprios, distinguindo a sede da terra de cultivo. Desenhar cada estágio no mesmo lote, sem ocupar as três áreas agrícolas nem deslocar a cerca externa. Separar o primeiro acabamento visual dos gatilhos econômicos dos estágios. |
| Lavoura | [`Editing.cpp`](../engine/src/game/Editing.cpp#L116) valida o campo de 8×8 no original. [`WeeklyGrowth`](../engine/src/game/Simulation.cpp#L1010) roda a progressão semanal e [`HarvestEnd`](../engine/src/game/Simulation.cpp#L1601) distingue anuais de perenes. | Renderizar linhas de plantio dentro dos limites do campo; obter cultura e fase do simulador. Milho é o primeiro caso jogável. Usar uma cena de amostra para comparar os demais modelos antes de habilitar o plantio deles. |
| Edifícios rurais | [`Shop.cpp`](../engine/src/game/Shop.cpp#L50) lista nove tipos e [`ShopFootprint`](../engine/src/game/Shop.cpp#L171) lê largura e altura dos bytes 8 e 9 no catálogo carregado. | Conferir as nove dimensões com dados do jogo disponíveis localmente antes de fechar o catálogo. As medidas da tabela de arte são propostas. Guardar a ocupação lógica separada da geometria e validar todas as células da construção, inclusive nas bordas. |
| Cidade | [`PlaceTownPlotCells`](../engine/src/game/Editing.cpp#L231) monta blocos de 8×8. [`RedrawTownPlot`](../engine/src/game/Editing.cpp#L257) muda a composição conforme tipo e nível. [`TownGrowthWeek`](../engine/src/game/Simulation.cpp#L2562) gasta 25 pontos do fundo da cidade para subir um nível, com limite 13 em [`TownChangeLevel`](../engine/src/game/Simulation.cpp#L2496). | Mostrar uma cidade inicial legível, com ruas e lotes conectados. Produzir kits residenciais, comerciais/cívicos e parque. Testar densidades baixa, média e alta em cenário de amostra. No jogo, o renderer escolhe a variante a partir do tipo e nível registrados pelo simulador. Aeroporto e feira entram quando seus fluxos forem integrados. |

### Ordem de entrega

1. **Sede demarcada + milho em cena de referência.** Fechar escala, encaixe das bordas do pátio, linhas de plantio e os cinco estágios visuais. Usar arte 3D estilizada, texturas próprias e versões leves no panorama. Conferir os quatro lados da câmera e a prévia de ferramentas junto ao pátio.
2. **Edifícios rurais + lote urbano piloto.** Validar primeiro um silo, um celeiro e um quarteirão residencial, depois completar as nove construções rurais e os kits urbanos. Usar o cenário de amostra para expor cada modelo no mapa. No jogo normal, só instanciar edifícios realmente presentes na simulação.
3. **Catálogo em cena e expansão.** Completar as 24 culturas por família visual, com silhueta madura reconhecível e estágio murcho. Completar os seis estágios da sede e ligar os blocos urbanos ao crescimento e à retração da cidade. Manter as dimensões e construções dos saves existentes; validar a aparência em release no Windows.

Todos os recursos visuais são originais. A referência serve para tamanhos, estados e regras. A cena de amostra permite revisar arte sem depender da compra de edifícios, da passagem de meses ou do desbloqueio de culturas.

### Paridade agrícola com OpenSimFarm

O [levantamento da instalação DOS e os casos de referência](../docs/simfarm-3000-crop-parity.md) já estão disponíveis para a implementação.

O catálogo atual tem 24 culturas com valores provisórios. Antes de habilitar as demais, cruzar o catálogo com os `.CRP` que o OpenSimFarm consegue carregar localmente. [`CropDef`](../engine/src/game/Crops.h#L25) define calor, frio, limites de água, tolerâncias, consumo dos três nutrientes, resistências, duração, rendimento, janela de colheita e rebrota. A simulação C++ usa 16 slots ativos; isso não comprova que as 24 culturas do remake têm correspondência direta. Para cada cultura, registrar o arquivo usado e os valores conferidos. Quando não houver equivalente verificável, documentar o balanceamento próprio. Não incluir arquivos `.CRP` no jogo.

| Sistema | Comportamento a reproduzir | Prova comparável |
|---|---|---|
| Clima e água | [`RefreshFields`](../engine/src/game/Simulation.cpp#L914) atualiza a umidade e conta valas na borda. Valas cheias reduzem a exigência mínima; vazias elevam o limite superior. [`GrowthRoutine`](../engine/src/game/Simulation.cpp#L967) acumula estresse por seca e excesso de água. A [seca declarada](../engine/src/game/Disasters.cpp#L327) afeta a umidade global e acaba com chuva suficiente. | Comparar uma lavoura seca, a mesma lavoura com irrigação e uma lavoura encharcada. Conferir os limites exatos: o alerta de excesso e a penalidade semanal usam comparações diferentes. |
| Calor e frio | [`WeeklyGrowth`](../engine/src/game/Simulation.cpp#L1010) acumula déficit térmico e frio conforme a cultura e atualiza a fase semanal. A [geada](../engine/src/game/Disasters.cpp#L160) tem efeito por cultura. | Repetir a mesma cultura em dois climas. Comparar déficit, frio acumulado, fase e efeito da geada. |
| Fertilidade e manejo | [`Adjust` e `DailyFields`](../engine/src/game/Simulation.cpp#L811) tratam os três contadores de nutrientes, sua reposição e a redução da toxicidade em dias alternados. O crescimento drena nutrientes por cultura. [`CompleteJob`](../engine/src/game/Simulation.cpp#L1648) repõe os nutrientes ao adubar; pesticida, herbicida e fungicida zeram a infestação correspondente, reduzem sua taxa de retorno a um quarto e somam 32 de toxicidade no tratamento terrestre. A [pulverização aérea](../engine/src/game/Flight.cpp#L279) tem efeitos próprios e fica na integração de M4. | Comparar solo antes e depois de duas safras e da adubação. Para cada defensivo, medir infestação, taxa de retorno, toxicidade e estresse antes e depois. Testar cultura resistente, tratamento errado e aplicações repetidas. |
| Colheita e rebrota | [`HarvestValue`](../engine/src/game/Simulation.cpp#L1411) combina maturidade e estresse para calcular qualidade e valor. [`StoreHarvest`](../engine/src/game/Simulation.cpp#L1441) guarda volume e qualidade separadamente. [`WeeklyGrowth`](../engine/src/game/Simulation.cpp#L1033) permite perder a safra por atraso; [`HarvestEnd`](../engine/src/game/Simulation.cpp#L1601) limpa a anual e mantém a perene plantada. | Comparar colheita antecipada, madura, sob estresse e após a janela. Colher uma anual uma vez e uma perene duas vezes sem replantar. Conferir volume, qualidade e valor separadamente. |

O aceite do M2 compara os valores de referência por dia ou semana — umidade, nutrientes, pressão de pragas/ervas/doenças, toxicidade, estresse, fase e resultado da colheita. Rodar os mesmos cenários com save intermediário. No M3, o inspetor mostra esses estados e suas causas diretamente do simulador. A arte mostra a fase real ou a perda da safra.

## Onde retomar

Para HUD, menus, composição do mapa e estados interativos, usar o [Atlas visual e de interação](../docs/simfarm-3000-interface.md). As pranchas A–E definem os cenários de revisão conjunta.

| Entrada no workspace `simfarm3000/` | O que existe | Lacunas abertas / o que não presumir |
|---|---|---|
| `apps/sf3k-game/src/main.rs`, `crates/render/src/{lib,camera,tiles,tools}.rs` + 12 módulos visuais (`ground,road,water,scenery,trees,details,terrain_grid,fauna,farmyard,seasons,season_fx,crops3d`) | Janela, câmera 2:1 com 9 zooms (`0,10×–6,0×`), giro `Q`/`E` + órbita suave `T`, relógio em `FixedUpdate` (50 Hz + `Space` pausa), prado contínuo (`192×192`) com 4 estações e cross-fade orgânico em manchas, 12 espécies de árvore 3D (incl. Araucária, Ipê, Flamboyant) com queda granular de folhas no inverno, sede demarcada com mureta cottage/lanternas/bonsai, água animada, fauna esculpida, trenó de Natal e adereços sazonais, **piloto 3D de milho (5 estágios + sulcos + restolho + atalhos `P`/`G`/`F`/`H`)** e Debug Mode (`F12`). | `scenery.rs` ainda cai em `_ => {}` para `CellObject::Pump` e `ClosedValve` (não renderiza bomba nem válvula fechada). `tiles::sync_tiles` atualiza `TileEntities` (`scenery.spawn`), mas não atualiza `TerrainTile` nem `ground.rs` ao mudar o solo. Piloto 3D de milho aguarda revisão visual ao vivo; fluxo de save/load e HUD completo de ferramentas pertencem ao M3. |
| `crates/sim/src/{lib,world,worldgen,grid,coords,rng,calendar,crops,agronomy,irrigation,weather}.rs` | Mundo `192×192` com fazenda `16×16` cercada + prefeitura, relógio (`257` ticks/dia, `336` dias/ano) com 4 estações, `BuyLand` (`$9,000`/64 células), `CreateField` (IDs estáveis), `irrigation` BFS + contagem de valas de borda, `weather` (4 climas + `forecast` puro), `agronomy.rs` completo para **2F clima/água + fertilidade/tratamentos** (NPK, recuperação em dias alternados, infestações/resistências, rotação, `ApplyTreatment`, toxicidade, geada e `FieldAlerts`) e ciclo completo do milho + catálogo das 24 culturas. | **Lacunas de auditoria:** `Bulldoze` (`world.rs::partition_cells`) só protege `Building(0)` (sede), não protegendo `Building(1)` (prefeitura) nem `OwnerId::Town`; `BuildPath` (`can_build_path`) não verifica posse (`OwnerId::Town`) nem `TerrainKind::Water`. No 2F, só o milho está plantável no ciclo ativo; faltam habilitar as 24 culturas jogáveis (maturação/janela/qualidade/rebrota perene), banco/empréstimos, mercado/futuros, cidade e avaliação. |
| `crates/assets-meta/src/lib.rs`, `data/catalog/`, `assets/manifest.yaml`, `tools/gen_m1_sprites.py` | Validação do manifesto embutido (`include_str!`), verificação de headers PNG RGBA8 e caminhos sem `extracted_assets/`; catálogos de 24 culturas e 4 climas com balanço provisório. | `machines.yaml`, `animals.yaml` e `buildings.yaml` ainda têm apenas IDs mínimos de M0; regras de dimensão por categoria e cobertura exaustiva de enums ficam para o M3. |
| `crates/io/src/{lib,replay}.rs`, `apps/sf3k-cli/src/main.rs` | Save `.sfarm` **`v1`–`v8`** (`CURRENT_FORMAT_VERSION = 8`, compatibilidade byte a byte v1–v7), hash `blake3`, `verify_replay()` com checkpoint e CLI com `new`, `simulate`, `corn-demo`, `crops`, `replay`, `info`, `verify`, `unpack`, `pack`. | `simulate` ainda não possui `--report`; `autoplayer` é de M4. Não duplicar lógica de simulação na CLI. |
| `crates/ui/src/lib.rs`, `crates/audio/src/lib.rs`, `music/farm_day.xm` | `UiPlugin` com `DebugHud` (FPS, ms/frame, TPS, zoom, mapa, setup, pausa, estação, controles de debug e telemetria agrícola: caixa, temperatura, estágio do campo, umidade, `NPK`, toxicidade e alertas); `AudioPlugin` stub; piloto tracker `music/farm_day.xm` (`Daybreak Acres`, fora de `assets/`). | HUD completo estilo SC4, diálogos e playback de áudio pertencem ao M3. |

## Divisão sugerida

**Terra:** estado, catálogo, regras, persistência e CLI. **Sol:** câmera, arte, interação, HUD e áudio. A divisão é por responsabilidade, não por modelo. Quem altera um contrato entrega um exemplo reproduzível para quem o consome. Ambos podem testar o mesmo cenário; somente um altera o contrato compartilhado por vez.

```mermaid
flowchart LR
    I[Mouse ou HUD] --> P[Prévia pura no sim]
    P --> V[Overlay e custo]
    V -->|soltar e confirmar| C[Comando ordenado]
    R[Replay da CLI] --> C
    C --> S[Mesmo passo de simulação]
    S --> W[Estado persistente]
    S --> E[Eventos para render, HUD e áudio]
    W --> F[Save e retomada]
```

### Contratos para não implementar duas vezes

- **Transação:** Sol envia intenção em coordenadas de célula, nunca pixels ou saldo calculado pela UI. Terra valida posse, limites, custo e ocupação conforme a ferramenta. Na confirmação, revalida o estado atual. Compra de lote e criação de campo são indivisíveis; caminho pode aplicar células válidas, conforme a prévia. Falha não debita dinheiro nem anuncia sucesso. A UI precisa receber o motivo da recusa.
- **Identidade:** célula identifica chão; campo e edifício têm identidade própria. Um clique em qualquer célula da mesma construção inspeciona a mesma entidade. Não duplicar colheita, cobrança ou sprite principal por célula ocupada.
- **Tempo:** entradas do mesmo tick mantêm ordem de submissão. Avançar sem comandos precisa funcionar. CLI controla ticks explicitamente; FPS, tooltip e consulta de previsão nunca consomem RNG. Registrar tick, ordem e comando para repetir a entrada. Adotar a ordem de `Simulation::TimerTick`, `DayTick` e `WeekTick`, documentando adaptações antes de alterar resultados.
- **Dados:** cada parâmetro econômico ou agrícola precisa de unidade, periodicidade, fonte e caso de borda. Quando a referência lê dados originais indisponíveis, marcar o valor como balanceamento próprio. Não preencher lacunas com zero. Para importar o catálogo completo, verificar IDs duplicados, referências ausentes e limites invertidos.
- **Save:** incluir estado que afeta o próximo tick (fase, RNG, saldo, estoques, campos, previsão e trabalhos ativos conforme introduzidos). Não salvar câmera como regra agrícola nem reconstruir fase aleatória no load. Antes de mudar layout, guardar amostra v1 e resultado esperado. Ler a versão antiga explicitamente, migrar e testar. Validar o arquivo novo antes de substituir o último save válido.
- **Arte e clique:** um quadrado unitário no mundo vira um losango 2:1 na tela. A textura de chão ocupa as quatro pontas; uma árvore ou casa cresce acima da base. Usar pivô e ocupação do manifesto, desenhar uma única copa/telhado por objeto, ordenar pelo ponto de apoio e testar quem oculta quem após girar. Não usar o retângulo transparente do PNG como área de construção. O [IsoCity](https://github.com/victorqribeiro/isocity/blob/master/js/main.js) ilustra a separação em `drawTile` e `drawImageTile`; sua arte não faz parte da entrega.

## Como escolher a regra certa

Consultar `engine/src/game/` por símbolo, não portar o arquivo inteiro. Para o calendário, `Simulation.cpp::DayTick` executa o dia 7, inclusive as necessidades de dia ímpar, antes de virar a semana. A umidade antiga ainda participa da atualização semanal. Um teste que apenas confere a data não detecta essa inversão.

| Dúvida | Fonte de comportamento | Evidência pedida |
|---|---|---|
| Compra e saldo | `Simulation.cpp`: `BuyPlot`, `Spend`, `PostCash` | Comparar células e saldo antes/depois. Separar preço fixo do remake do cálculo `PlotLandValue` do original. |
| Plantio, crescimento e receita | `Crops.cpp`; `Simulation.cpp`: `WeeklyGrowth`, `HarvestPay` | Mesma cultura e condições, anotar fase, quantidade, destino e lançamento financeiro; não confundir colher com vender. |
| Água | `Irrigation.cpp`; `Simulation.cpp`: `FillWaterTowers` | Descrever topologia, válvula, fonte e células alcançadas; comparar rede conectada e interrompida. |
| Trabalhos, animais e eventos | `Machines.cpp`, `Animals.cpp`, `Traffic.cpp`, `Flight.cpp`, `Disasters.cpp` | Identificar gatilho, estado anterior, transição, consequência e condições que impedem repetição. |

## Entrega entre Terra e Sol

Exemplo para **compra de terra**: mapa de teste com lote livre, saldo inicial `$10,000`, preço `$9,000`. Terra demonstra prévia de 64 células sem mutação; confirmação deixa `$1,000` e transfere exatamente 64 células. Repetir a compra não muda o hash do estado no mesmo tick de teste. Sol mostra o mesmo preço na prévia e o novo limite no mapa. A fazenda inicial continua 16×16; isso não muda o tamanho do lote.

No relato de cada cartão: indicar revisão, plataforma, seed, entrada, resultado esperado/observado e contagem de testes. Para diferenças visuais, anexar imagens da mesma câmera antes/durante/depois. Registrar **passou / falhou / não executado** separadamente. Repetir no Linux quando o gate exigir; Windows não substitui Linux. Ao fechar o marco, aguardar o aceite do Marcelo.
