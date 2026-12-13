# SimFarm 3000 — Proposta de trilha tracker

## Premissas

- Esta frente cobre composição e produção musical. O piloto não muda o jogo, o player, o manifesto de assets ou os efeitos sonoros.
- A trilha de SimFarm é a referência de linguagem musical: ritmo, fraseado, timbre e função no jogo. As novas faixas terão melodias e arranjos próprios, sem reaproveitar áudio ou transcrever as músicas originais.
- XM é o formato editável do piloto e também o arquivo de escuta. O plano atual prevê OGG no jogo. A reprodução direta de XM no jogo fica para uma decisão separada.

## Objetivo

Criar uma trilha que soe como SimFarm: música rural brincalhona, feita para acompanhar horas de jogo, com mais presença e dinâmica que a referência. A produção usa patterns editáveis e instrumentos baseados em samples. O caráter rural vem do fraseado, dos contratempos e das respostas entre instrumentos; o som mais moderno vem da articulação, do baixo definido e da percussão dinâmica.

## Piloto: `music.farm_day`

| Elemento | Direção inicial |
| --- | --- |
| Referência principal | `extracted_assets/xmi/genfarm.xmi` do SimFarm. Os oito XMI locais foram inspecionados; somente `genfarm` fundamenta este arranjo. |
| Pulso e harmonia | Preservar 120 BPM, 4/4 e o eixo em dó maior, com visitas ao fá. O pulso do bumbo e os contratempos da percussão vêm antes do baixo. |
| Paleta | Manter os papéis de fiddle, baixo acústico, cordas, marimba, bumbo e percussão afinada. Dar mais relevo aos ataques e acentos com samples acústicos. |
| Forma | Abertura percussiva, fiddle a partir do compasso 3, baixo e cordas no 9, marimba no 17 e retirada do bumbo no 25. O piloto usa 30 compassos e volta ao primeiro. |

Depois do piloto, usar a paleta aprovada como ponto de partida para os outros seis climas já previstos: título, prosperidade, tempos difíceis, rodeio, feira e celebração da fazenda. Cada clima terá motivo e arranjo próprios.

## Formato e fluxo de trabalho

- **Editor proposto:** OpenMPT. XM permite editar envelopes por instrumento e mapear samples por região de notas. Essas opções ajudam a dar articulação ao fiddle e peso ao baixo sem depender da dinâmica de um único sample.
- **Local do piloto:** `simfarm3000/music/farm_day.xm`, fora da árvore de assets do jogo. As fontes dos samples ficam registradas junto ao módulo.
- **Patterns:** manter papéis estáveis por canal para facilitar edição: `Bumbo | Percussão leve | Tom | Fiddle | Baixo | Cordas | Marimba | Chocalho`.
- **Execução manual:** abrir o `.xm` no tracker ou player, reproduzir com repetição e comparar com `genfarm.xmi`. O piloto não precisa de build do jogo.

## Aceite do piloto

1. Abrir o XM e tocar a faixa completa com os samples incorporados. Patterns, notas e instrumentos devem estar editáveis.
2. Ouvir a emenda do loop por três voltas. Procurar clique, silêncio involuntário ou quebra de andamento.
3. Comparar o XM com `genfarm.xmi` em volume semelhante. A escuta deve confirmar o clima rural e o balanço de SimFarm, com motivo próprio e produção mais definida.
4. Ouvir por cinco minutos como fundo. Conferir se a melodia perde destaque quando a atenção vai para outra tarefa, sem a faixa ficar monótona.

## Limites e decisão aberta

- **Sempre:** entregar fonte editável e procedência dos samples.
- **Aprovar antes:** produzir as outras faixas, adicionar dependências de áudio ou incluir módulos no jogo.
- **Nunca:** copiar melodias, áudio ou instrumentos extraídos do SimFarm para os assets distribuídos.
- **Aberto:** acertar o peso da percussão e da marimba na escuta do primeiro arranjo.
