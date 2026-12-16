# SimFarm 3000 — Atlas visual e de interação

**Especificação para Terra e Sol · desktop · proposta para aprovação.** Este documento define a aparência e o comportamento pretendidos, não o estado do protótipo. Medidas de interface são pixels lógicos a 100%. Textos entre aspas são textos do jogo, em inglês. Valores nos desenhos são exemplos, nunca defaults da simulação.

## 1. Identidade: a fazenda pela janela da cooperativa

Na tela inicial, a estrada de terra entra pelo canto inferior esquerdo, passa por um celeiro vermelho e desaparece atrás dos silos. No jogo, a mesma estrada vira instrumento de leitura: dá para seguir com os olhos o caminho da lavoura até o depósito. **O mapa mostra o lugar; o painel explica o que acontece ali.** Não cobrir o milho de números quando basta selecionar um campo.

Três materiais dão unidade ao jogo: **esmalte verde-petróleo** nos instrumentos, **papel marfim** nas fichas, **latão fosco** na seleção. Um recorte de canto e duas linhas de margem lembram etiquetas de armazém. Reservar essa assinatura para títulos, fichas e seleção; dispensar parafusos, imitação de madeira, ruído atrás de texto e molduras em cada número.

| Uso | Cor / especificação | Regra |
|---|---|---|
| Barra de instrumentos | `#203B38`, texto `#FAF4E5` | Fundo opaco atrás de números; a legibilidade não depende do terreno. |
| Ficha / texto | `#F4EFDF` / `#253532` | Título em tinta escura, descrição secundária `#475C55`, divisória `#C8C5B4`. |
| Seleção / foco | latão `#EAC46F` sobre escuro; contorno petróleo sobre marfim | Seleção tem marca persistente. Foco de teclado tem anel duplo, independente da seleção. |
| Ação principal | verde `#285748`, texto marfim | Um verbo principal por área: “Plant”, “Sell”, “Load Farm”. Botão secundário contornado. |
| Aviso / erro | ocre `#80520B` / vinho `#952F36` sobre marfim | Triângulo ou octógono + mensagem e reparo. Não tingir todo o painel. |
| Tipografia | IBM Plex Sans Condensed Bold; números JetBrains Mono Bold | Título de abertura 48, tela 28, seção 20, ações/corpo 16, legenda 14. Alinhar valores monetários pela direita. |
| Ritmo | grade de 4; intervalos 8/12/16/24 | Painel: margem 16, canto 6, borda 1. Cabeçalho 48, linha de tabela 36, alvo interativo mínimo 36×36. |

Ícones em grade de 32, masters 48: estrada em curva, cerca de duas travessas, vala com seção azul, válvula com volante, inspeção com lupa sobre folha. Mesma luz superior esquerda dos sprites; silhueta primeiro, detalhe depois. Estado ativo: fundo petróleo + filete de latão + nome. Desabilitado continua legível; tooltip explica a condição. Modais entram em 120 ms por opacidade; sem balanço de janela ou animação de contagem do saldo. “Reduced Motion” remove a transição.

## 2. HUD: um mapa, quatro pontos de apoio

Composição de referência a **1440×900**. Sem seleção, o espaço do inspetor é mapa. O minimapa nunca disputa o mesmo canto com ele.

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ Farm Menu │ Cedar Creek Farm      Week 2 · April     ☀ 64°F    $12,450   │
├───────────┘                                                            │
│ [Inspect]                                      ┌─ Field 03 ──────────×┐ │
│ [Fields]               MAP                     │ Corn · Growing       │ │
│ [Build]           ┌───┐                        │ Moisture     Low     │ │
│ [Water]           │   └··· preview             │ No water reaches    │ │
│ [Manage]                                       │ this field.         │ │
│ [Layers]                                       │ [Show Irrigation]   │ │
│                                                └─────────────────────┘ │
│ ┌─ Minimap ─┐                                                          │
│ └───────────┘                                                          │
├──────────────────────────────────────────────────────────────────────────┤
│ Paved Road · Drag to preview                      Pause │ Normal ▾     │
└──────────────────────────────────────────────────────────────────────────┘
```

- **Norte, 48 de altura:** “Farm Menu”, nome da fazenda, data, clima, caixa. Data abre calendário/previsão; clima abre “Weather Forecast”; caixa abre o resumo financeiro. Valores ficam estáveis quando os dígitos mudam. Pausa aparece também por escrito, nunca só por ícone.
- **Oeste:** trilho de 64 com botões de 48; rótulo curto ou tooltip. “Inspect” seleciona; “Fields” oferece campo e plantio; “Build” agrupa estradas, pontes, cercas, portões, edifícios e demolição; “Water” agrupa vala, bomba, válvula e torre; “Manage” abre loja, mercado, banco, cidade e relatórios; “Layers” abre vistas de dados. A bandeja de 224 abre ao lado do trilho; escolher ferramenta recolhe a bandeja. Máquinas, animais e avião entram em “Manage” no M4. Não expor ações ainda inexistentes.
- **Leste:** inspetor de 320, a 12 da borda e abaixo da barra. Título, identidade do objeto, estado, causa, ação. Rola somente o conteúdo; botão fechar permanece acessível. Selecionar outro campo atualiza a mesma ficha. Ao fechar, o objeto continua visível.
- **Sudoeste:** minimapa 176×112 acima do rodapé; água azul, campos ocres, edifícios claros, perímetro selecionado destacado. Polígono do viewport acompanha zoom/rotação. Clique reposiciona a câmera sem aplicar ferramenta. Cabeçalho recolhe o minimapa.
- **Sul, 44 de altura:** à esquerda ferramenta, gesto e custo; à direita pausa e seletor “Slow / Normal / Fast / Ultra”. Ao arrastar: “Paved Road · 6 cells · $120”. Custo desconhecido não aparece como gratuito. A dica acompanha a borda inferior quando não couber perto do cursor.
- **Responsividade:** a partir de 1280 de largura lógica usar composição completa. Abaixo disso, remover nome duplicado da barra, recolher minimapa e reduzir trilho a 48. Abaixo de 1000, bandeja e inspetor se substituem. Em 800×600, diálogos usam a área útil inteira com rodapé fixo e corpo rolável. Aplicar breakpoints **depois** da escala da UI. Em telas largas, não esticar formulários ou tabelas para ocupar o mapa.

## 3. Entrada, seleção e ferramentas

| Situação | Comportamento |
|---|---|
| Exploração | WASD ou arraste do meio deslocam; roda muda zoom; Q/E giram em quartos de volta. O HUD permanece imóvel. A roda dentro de uma lista rola a lista, não a câmera. |
| Inspeção | Clique esquerdo em célula ocupada abre a ficha da entidade. Telhado ou copa visível pode selecionar o objeto; ferramenta de construção sempre usa o chão sob o ponteiro. Clique no terreno mostra tipo e posse. |
| Construção | Fantasma igual à peça final, com contorno por célula. Válido: linha contínua e marca positiva; inválido: hachura diagonal, cruz e motivo. Mostrar área, custo e saldo previsto quando disponíveis. Caminhos seguem L, bulldoze mostra retângulo até 64×64. Uma soltura gera no máximo um comando. |
| Cancelamento | `Esc` durante arraste cancela sem mudar o mundo; fora de arraste fecha primeiro o modal, depois a bandeja/ficha, por último abre pausa. Soltar sobre HUD, fora da janela ou perder foco cancela. Não trocar ferramenta no meio de uma confirmação. |
| Camadas | Uma camada temática por vez, selecionada em “Layers”: “Ownership”, “Moisture”, “Soil Fertility”. Mostrar legenda com unidade/faixas e opção “None”. Posse distingue jogador/cidade/livre por traços; umidade usa progressão claro–escuro + legenda; fertilidade usa pontos em densidade crescente. Prévia e seleção continuam acima da camada. |
| Mensagens | Sucesso local discreto por 3 s. Recusa ao lado da ação: “Not enough cash. Short by $250.” Eventos com localização oferecem “Show on Map”. Repetições idênticas se agrupam com contagem; falha de save permanece visível até dispensar. |

Tab percorre controles visíveis na ordem de leitura; Enter ativa o botão focado. Modal retém foco e o devolve ao controle de origem. Nunca dar foco inicial a “Overwrite”, “Discard” ou “Quit”. Tooltip após 350 ms de hover ou imediatamente por foco: **nome → efeito → custo/atalho**. Não esconder instrução essencial só em tooltip. Texto normal com contraste mínimo 4,5:1; indicadores e bordas essenciais 3:1. Manter foco visível também sobre mapa claro e escuro.

## 4. Menus e navegação

```text
Title ── Continue / Load Farm ──────────────────────────── Farm
  ├──── New Farm → Climate & Map → Review → Start Farm ── Farm
  ├──── Settings / Credits / Quit
  └──── Map Editor (M7)
Farm ── Farm Menu → Resume / Save Farm / Load Farm / Settings / Main Menu
```

**Title.** Cena original pintada em faixas de profundidade: cerca e flores em primeiro plano, sede e curva de estrada no centro, cidade no horizonte. Marca “SimFarm 3000” no céu claro. Menu opaco de 320 à esquerda; não gravar textos na ilustração. “Continue” mostra nome e data do último save válido. Sem save, “New Farm” recebe foco; save ilegível oferece “Load Farm” e explica o erro. Créditos incluem arte, áudio e licenças de fonte.

**New Farm.** À esquerda, nome e quatro cartões de clima, cada qual com céu, chuva e estação de cultivo descritos em palavras. À direita, miniatura do mapa gerada com a mesma seed, estilo e dimensões que serão usados na partida. “Back” preserva escolhas. “Review” resume nome, clima, seed, terreno e saldo inicial do cenário. “Start Farm” só fecha depois da criação bem-sucedida. Em tamanho compacto, empilhar mapa e campos.

**Farm Menu / Settings.** Menu pausa o tempo; “Resume” restaura a velocidade anterior, inclusive se já estava pausado. Inspetores comuns não pausam. Em “Settings”: “Display” (janela, tela cheia, escala da UI), “Audio” (música, efeitos, amostra), “Accessibility” (movimento reduzido, padrões de camada, contraste), “Controls” (mapa de atalhos); “Language” quando houver localização em M7. Alterações gráficas que ocultem a janela precisam de reversão temporizada. Ao sair de fazenda alterada: “Save and Leave”, “Discard Changes”, “Stay”. Falha de save mantém a fazenda aberta.

**Save Farm / Load Farm.** Lista por modificação recente; mostrar nome, data no jogo, data real e saldo. Miniatura só se disponível; ausência não significa corrupção. Detalhe à direita, “New Save” separado de “Overwrite”. Confirmação cita o nome exato. Save incompatível ou danificado mantém sua linha e motivo, sem botão de load ativo. Primeiro uso: “No farms saved yet.” Nenhuma falha pode destruir sessão ou arquivo anterior.

## 5. Fichas e telas de jogo

Três formatos: **ficha** lateral para olhar e agir no mapa; **livro** central de até 840 de largura para comparar ou editar; **aviso** de até 440 para uma decisão. Livro tem cabeçalho, corpo rolável e rodapé com resultado e ação. `Esc` volta sem confirmar. Enquanto um livro cobre o mapa, bloquear comandos de construção. Não congelar uma cotação silenciosamente: revalidar a operação ao confirmar e explicar qualquer mudança.

| Entrada → tela | Composição e ação | Vazio, limite ou retorno |
|---|---|---|
| Fields → **Crop Picker / Almanac** | Catálogo de ilustrações 160×120; filtros de estação e tipo. Detalhe compara janela de plantio, água, maturação, insumos e preço. “Select Crop” retorna à prévia no campo. Almanac é leitura. | Sem resultados: “Clear Filters”. Incompatibilidade informa o motivo antes de gastar. |
| Inspect → **Field Inspector** | Nome e cultura, faixa ilustrada dos cinco estágios, umidade e saúde com valor, fertilidade e pragas. Uma linha explica o principal limitador. “Show Irrigation”, “Plant” ou “Harvest” conforme estado. | Campo vazio orienta a plantar; campo imaturo informa por que não se pode colher. |
| Build → **Buildings / Buy Land** | Catálogo por uso, miniatura, footprint, custo, capacidade. “Place” volta ao mapa; girar câmera não altera área aprovada. Lote mostra contorno e saldo posterior. | Posse ou área ocupada destaca só o conflito. Fazenda inicial 16×16; compra 8×8. |
| Inspect → **Building / Storage** | Nome, ocupação `used / capacity`, conteúdo e ações específicas. Silo lista produto e quantidade; galpão lista vagas e máquinas; sede oferece resumo da fazenda. | “Empty” explícito. Lotação informa onde liberar espaço. |
| Manage → **Farm Shop** | Abas “Buy” e “Sell”; estoque, preço unitário, quantidade, subtotal e caixa restante. Confirmar com verbo e quantidade. | Impedir quantidade negativa, venda acima do estoque e dupla compra por clique repetido. |
| Caixa / Manage → **Finances / Bank** | Resumo com receitas, despesas e disponível; extrato com data, descrição e valor. Banco separa principal, juros, limite e próximo vencimento. “Borrow” e “Repay” têm prévia. | Sem lançamentos: manter cabeçalhos. Renegação explica falta de limite ou saldo. |
| Manage → **Market & Futures** | Cotação atual, histórico com eixos e unidades, tabela por cultura. Contrato explicita preço, quantidade, vencimento e obrigação. “Sell Now” e “Sign Contract” são ações distintas. | Sem histórico suficiente, mostrar amostras existentes. Nunca desenhar tendência inventada. |
| Clima → **Weather Forecast** | Faixa de céu da estação, hoje em destaque, sequência de previsão com chuva, vento e temperatura; unidades junto aos valores. | Delimitar último período previsto; além dele, “No forecast available”. |
| Manage → **Town Vote / Farm Bureau** | Voto mostra propostas lado a lado, efeito e “Cast Vote”; resultado substitui botões. Avaliação anual usa ficha datada com indicadores, comparação anterior e parecer do assessor. | Sem votação: próxima oportunidade se conhecida. Sem ano anterior: traço, não zero. |
| M4 · Manage → **Equipment / Livestock** | Frota por máquina, implemento, condição, localização e trabalho; “Assign” mostra campo elegível. Rebanho por espécie, necessidades, cercado, condição e valor. “Locate” centraliza sem editar. | Máquina ocupada explica o trabalho atual; animal sem água aponta para inspeção do cercado. |
| M4 · Hangar → **Crop Duster** | Preparação com combustível, carga, desgaste e comandos. Em voo, substituir paleta por instrumentos de altitude, rumo, carga e combustível; sombra fornece referência do solo. | Exibir motivo de decolagem bloqueada. Pouso ou queda encerra HUD de voo e mostra resultado real. |
| M4 · **Disasters / County Events** | Aviso compacto: ícone, nome, local, efeito, “Show on Map”. Tornado, enchente e enxame têm silhuetas distintas. Feira e rodeio usam bandeirola e retrato, sem ocupar a janela inteira. | Alertas não roubam foco de um contrato, de um save ou de um arraste. |
| M5 · Fields → **Field Layout** | Retângulo acompanha o ponteiro; etiqueta “Width × Height”, células, semente, custo e rendimento estimado. | Estimativa marcada como tal; erro aponta posse, sobreposição ou limite. |
| M7 · Title → **Map Editor** | Barra “Scenario Editor”, paleta de terreno, água, posse e edifícios; ficha de propriedades e “Validate Scenario” antes de “Save Scenario”. | Lista de erros com célula e “Locate”. Diferenciar arquivo de cenário de save jogável. |

## 6. Direção do mundo

Usar a [bíblia de assets](simfarm-3000-art-pipeline.md) para dimensões, pivôs e catálogo. A imagem deve funcionar em três distâncias: no zoom distante reconheço **fazenda, cidade e rio**; no médio, **que campo precisa de mim**; no próximo, **o que plantei e qual máquina trabalha**.

A direção de acabamento combina malhas 3D low-poly estilizadas e texturas pintadas à mão inspiradas em Warcraft III com a clareza de miniatura e sazonalidade de [Land & Liege](https://landandliege.com/#world). Mundo e HUD operam na resolução nativa da janela (sem filtro de pixelização em tela nem troca discreta de 4 sprites). A silhueta do objeto pode passar da área ocupada, e uma variante de estação mantém a mesma âncora no solo.

- **Chão e água:** massa de grama contínua com variação de valor pequena, sem tabuleiro permanente. Terra preparada revela sulcos, restolho revela corte. Margens fazem a curva do rio; brilho curto nas águas, nunca uma sequência de flashes em todos os tiles. Estrada, cerca e vala conectam também em curvas e entroncamentos. Água corrente e vala seca diferem por forma interna, não apenas por azul.
- **Edifícios:** sede creme com varanda = lar; celeiro vermelho com vão escuro = animais; silo cilíndrico galvanizado = estoque; galpão baixo e aberto = máquinas. A cidade forma uma rua compacta, com fachadas voltadas para a via. Um objeto ocupa várias células, mas tem uma só silhueta 3D contínua; em qualquer giro de 90°, a oclusão em profundidade resolve-se no espaço 3D mantendo todas as fachadas, beirais e sombras coerentes com a base.
- **Lavouras:** semeado mostra sulco e marca de semente; broto rompe a linha; vegetativo fecha parte da terra; floração introduz detalhe claro; maduro ganha massa característica. Murcho inclina e quebra o ritmo das fileiras. Milho forma colunas, trigo forma tapete, pomar mostra copas separadas. A textura da terra continua visível entre fileiras jovens. As cinco fases visuais não criam regras novas de simulação.
- **Máquinas e animais:** direção de deslocamento legível pela cabeça ou cabine. Animação acompanha atividade: rodas e implemento em trabalho, sem rodar parado. Contato de casco/roda com o chão e sombra curta evitam aparência flutuante. Em voo, separar avião e sombra conforme altitude.
- **Clima e estação:** pintar a mesma propriedade como série de quatro vinhetas: brotos e terra úmida; verão verde com pó na estrada; colheita ocre; inverno de árvores abertas. Clima regional e estado simulado prevalecem: inverno não implica neve universal. Efeitos ficam abaixo do HUD; em movimento reduzido, substituir partículas fortes por sinais estáticos. Luz principal superior esquerda e sombras frias preservam volume.
- **Retratos:** quatro personagens originais: assessora agrônoma com lenço verde, gerente da cooperativa com colete, meteorologista com capa ocre, juíza da feira com fita azul. Recorte de busto e fundo discreto. A assessora ganha expressão contente ou preocupada; expressão não substitui mensagem. Usar retrato em parecer, previsão e evento, não em toda notificação.

## 7. Pranchas de aceite para Terra e Sol

| Prancha | Composição a entregar | Critério de aprovação |
|---|---|---|
| **A · First Morning** | Mesma seed: sede, rio, rua e lavoura; HUD recolhido e com ficha aberta; 1440×900 e 800×600. | Reconhecer sede, limite do campo e água sem legenda. Nenhum botão essencial cortado. |
| **B · One Field Needs Water** | Campo selecionado, “Moisture: Low”, camada de umidade, conexão de vala antes/durante/depois. | Jogador identifica causa, custo e resultado. O solo só muda após soltar. |
| **C · Harvest Receipt** | Cultura madura, colheita em estoque, venda, caixa atualizado e lançamento correspondente. | Ficha, mercado e extrato usam a mesma quantidade, unidade e valor. |
| **D · Save on a Rainy Day** | Save válido, lista vazia e arquivo inválido; abandonar operação com teclado. | Erro legível, foco restaurado, sessão preservada, sem confirmação destrutiva por padrão. |
| **E · Four Corners** | Mesmo celeiro, árvore, cerca e máquina nas quatro orientações (e durante a transição `Q`/`E`), com hover na frente e atrás, nos três zooms. | Silhueta legível nos quatro ângulos; sem halo, fresta, base deslizante, sombra desconectada ou oclusão invertida entre objetos próximos. |

**Sol** entrega as composições, a janela real e o caminho de interação. **Terra** fornece estados reproduzíveis para vazio, válido, bloqueado, concluído e erro; confirma valores exibidos contra o sim. Registrar resolução, escala, seed, heading e zoom. Testar teclado, alto contraste e texto longo. Fotografias de conceito aprovam direção; capturas do executável e interação real aprovam implementação.
