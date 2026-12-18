# SimFarm 3000 — Arquivo histórico de 2026-12-16

> **Substituído em 18/12/2026.** Para retomar, leia a [fila atual](todo.md#retomada-2026-12-18) e o [guia de execução](plan.md#onde-retomar). O commit `dae0d2c` já publicou o save v8 e o milho 3D. As instruções de publicação e o prompt abaixo pertencem à sessão anterior.

Documento autocontido para retomar o desenvolvimento em uma sessão nova sem perda de contexto, preferências visuais ou contratos técnicos.

> **Links canônicos:** [Plano mestre](../docs/simfarm-3000-plan.md) · [Guia Terra & Sol](plan.md) · [Fila de cartões](todo.md) · [Paridade agrícola](../docs/simfarm-3000-crop-parity.md) · [Especificação do sim](../docs/simfarm-3000-sim-spec.md) · [Pipeline de arte](../docs/simfarm-3000-art-pipeline.md)

---

## 1. Estado do Repositório e Git

- **Branch:** `main` sincronizada com `origin/main` até o commit **`5bb2f29`** (`docs(simfarm3000): sync plan, art pipeline, crop parity, and execution log`).
- **4 commits já enviados no checkpoint anterior:**
  1. `cc1a390` — `feat(simfarm3000): complete M2 simulation through 2F climate, water, and v7 saves`
  2. `b5bad31` — `feat(simfarm3000): add Warcraft III stylized 3D textures and seasonal terrain assets`
  3. `f1bc5f6` — `feat(simfarm3000): implement 3D stylized renderer, 4 seasons, farmyard, and debug HUD`
  4. `5bb2f29` — `docs(simfarm3000): sync plan, art pipeline, crop parity, and execution log`

### Alterações locais **verificadas e NÃO commitadas ainda** (aguardando inspeção visual ao vivo do Marcelo)
Todas compilam sem warnings e passam **104/104 testes**:

| Arquivo | O que foi feito |
|---|---|
| `simfarm3000/crates/sim/src/agronomy.rs` | `2F · Fertilidade e tratamentos`: `SoilHealth`, `TreatmentKind` (`Fertilizer` `$50`, `Pesticide`/`Herbicide`/`Fungicide` `$60`), `FieldAlerts`, consumo semanal de `N`/`P`/`K`, recuperação em dias alternados (`+1` N/P/K, `-2` toxicidade), pressões/resistências de pragas/ervas/doenças, rotação de cultura, toxicidade (`+32`), 2 testes de paridade com `engine/src/game/Simulation.cpp`. |
| `simfarm3000/crates/sim/src/world.rs` | `CURRENT_FORMAT_VERSION = 8` (compatível byte a byte com `v1–v7`), `SimCommand::ApplyTreatment`, `SimEvent::TreatmentApplied`, `soil: BTreeMap<FieldId, SoilHealth>`, `field_soil()`, `field_alerts()`, integração no passo diário/semanal e em `PlantCorn`. |
| `simfarm3000/crates/io/src/lib.rs` | Contrato de cabeçalho atualizado para `v8` + teste `fertility_treatments_toxicity_and_v7_compat_survive_v8_reload`. |
| `simfarm3000/crates/render/src/crops3d.rs` *(novo)* | **Milho piloto 3D**: sulcos arados 3D (`furrow_bed_mesh`), 5 estágios esculpidos (`Seedling`, `Sprout`, `Growing`, `Mature`, `Ripe` com espigas amarelo-manteiga), restolho pós-colheita (`corn_stubble_mesh`), balanço ao vento (`sway_crops`), sincronização reativa (`sync_crops`), atalhos interativos de debug (`P`/`G`/`F`/`H`) e 4 testes unitários. |
| `simfarm3000/crates/render/src/lib.rs` | Registro de `crops3d` (`setup`, `crop_pilot_input`, `sync_crops`, `sway_crops` em sub-chain) e caixa inicial de `SimWorld::default()` ajustado para **`$20.000`** (padrão jogável). |
| `simfarm3000/crates/ui/src/lib.rs` | Campo `crop_status` no `DebugHud` + linha de atalhos do piloto de milho (`P`/`G`/`F`/`H`). |
| `simfarm3000/apps/sf3k-game/src/main.rs` | `format_crop_status` exibindo caixa, temperatura (`°F`), número de campos, estágio do campo ativo, umidade (`%`), `NPK`, toxicidade e alertas (`COLD<50F:press M`, `DRY`, `WET`, `LOW-N`, `TOXIC`, `PESTS`, `WEEDS`, `DISEASE`). |
| `tasks/todo.md`, `tasks/plan.md`, `docs/simfarm-3000-plan.md`, `tasks/handoff.md` | Documentação e progresso sincronizados com `v8` e `104 testes`. |

### Arquivos untracked de rascunho/experimentos (**NÃO commitar**)
Manter fora do git (experimentos antigos/rascunhos):
- `analyze_midi.py`
- `simfarm3000/music/{proposals,claude_proposals,simcity_snes}/`
- `simfarm3000/assets/sprites/buildings/farmhouse_view_{0..3}.png`
- `simfarm3000/assets/sprites/props/oak_view_{0..3}.png`

---

## 2. Estado de Verificação Atual

Comandos executados em `H:\Workspace\opensimfarm\simfarm3000` (Windows, PowerShell):
- `cargo clippy --workspace --all-targets --locked -- -D warnings` → **PASSOU (0 warnings)**
- `cargo test --workspace --locked` → **PASSOU (104/104 testes)**:
  - `sf3k-assets-meta`: **6**
  - `sf3k-game`: **2**
  - `sf3k-io`: **14**
  - `sf3k-render`: **50** (inclui 4 novos de `crops3d.rs`)
  - `sf3k-sim`: **32** (inclui 2 novos de fertilidade/tratamentos)

---

## 3. Como Testar o Milho Piloto 3D na Próxima Sessão (Primeiro Passo!)

Marcelo ainda não pôde abrir a janela para ver o milho 3D ao vivo. Na próxima sessão, o **primeiro passo** é abrir o jogo em release e validar visualmente:

```powershell
Set-Location H:\Workspace\opensimfarm\simfarm3000
cargo run -p sf3k-game --release
```

### Teclas ativas no jogo
- **Câmera:** `WASD` pan, `Q`/`E` girar 90°, roda do mouse zoom (`0.10x`–`6.0x`), `Space` pausa/retoma.
- **Ferramentas de construção:** `1` Estrada pavimentada, `2` Cerca, `3` Vala de água, `4` Demolir (arraste com prévia vetorial).
- **Debug Mode (`F12` liga/desliga — inicia ligado):**
  - **Estações:** `]` próxima estação, `[` anterior, `\` Auto (calendário real), `F5` ciclar.
  - **Tempo/Luz/Câmera:** `-`/`=` velocidade (`1x..60x`), `N` `+1 dia`, `M` `+1 mês`, `R` girar sol `+45°`, `T` órbita automática suave.
  - **Piloto de Milho 3D:**
    - **`P`** — registra um campo `8×8` em um dos 3 lotes livres da fazenda inicial, compra 1 saca de semente (`$80`) e planta milho. (Pode apertar até 3× para plantar os 3 lotes!)
    - **`M`** (3 a 6×) — avança do inverno inicial (Mês 1, frio `<50°F`) para Primavera/Verão para haver calor real para o milho crescer.
    - **`G`** — avança **`+7 dias`** por vez para observar a evolução visual pelos 5 estágios (`Seedling` → `Sprout` → `Growing` → `Mature` → `Ripe`) e acompanhar `NPK`/umidade no HUD.
    - **`F`** — aplica fertilizante (`$50`) em todos os campos ativos (`NPK -> 255/255/255`).
    - **`H`** — colhe os campos maduros (`Ripe` → restolho dourado) e vende o milho colhido (`+$256` por campo).

### O que conferir visualmente antes de commitar
1. Silhueta, altura, proporção e cores dos 5 estágios de milho (close + zoom médio + panorama).
2. Legibilidade das espigas douradas no estágio `Ripe` e dos sulcos arados 3D.
3. Transição para o restolho dourado após colher (`H`) e remoção limpa ao demolir (`4`).
4. FPS estável com os 3 lotes plantados simultaneamente (`192` tiles de milho balançando ao vento).

---

## 4. Direção de Arte e Preferências Visuais Aprovadas pelo Marcelo (NÃO regredir!)

Ao ajustar ou criar qualquer novo asset/malha 3D na próxima sessão, preservar estas decisões explícitas do Marcelo:

1. **Estilo:** Low-poly 3D estilizado com personalidade próxima a **Warcraft III / Studio Ghibli** — **NUNCA** blocos/voxels achatados nem esferas lisas genéricas. Animais devem ter rosto/olhos esculpidos (já aplicado no cervo e nas renas).
2. **Terreno sereno/aveludado:** As texturas de chão (`meadow.png`, `meadow_autumn.png`, `meadow_winter.png`, `soil.png`) foram propositalmente simplificadas para um meio-termo calmo e limpo — **não** voltar para texturas hiper-ruidosas ou cheias de micro-detalhes. Solo da fazenda usa bordas suavizadas (`feathered_terrain_surface` em `ground.rs`).
3. **4 Estações com transições orgânicas:**
   - Cross-fade orgânico em manchas graduais no chão (`GroundCrossfadeState` em `ground.rs` + `seasons.rs`).
   - Queda de folhas no inverno por **dissolução granular** (`alpha-mask` com ruído, **não** diminuindo escala das copas!) revelando galhos secos esculpidos.
   - 12 espécies de árvores agrupadas em bosques ecológicos, incluindo **3 brasileiras** (**Araucária**, **Ipê** amarelo/roxo, **Flamboyant**), com pinheiros melhorados e palmeiras apenas perto d'água.
   - Primavera: narcisos amarelos + árvores floridas; Verão: bem verde; Outono: 6 paletas (amarelo/vermelho/laranja) + cogumelos + gnomos pequenos; Inverno: neve + árvores nevadas + trenó do Papai Noel com renas em velocidade/galope sincronizados.
4. **Sede da fazenda (`farmyard.rs`):** Mureta de pedra estilo cottage (não repetitiva), **lanternas na entrada dos muros** (Marcelo gosta muito delas!), e um **bonsai bem pequeno e sutil** perto da entrada da casa que acompanha as estações.
5. **Cercas e limpeza de props:** Cercas rústicas conectam perfeitamente nos pontos médios entre células (`edge_pair_hash` + `fence_rail_span`); estrada de terra (`surface.dirt_road`) já existe pronta para uso; gnomos, cogumelos, narcisos, mato e nenúfares **devem sumir automaticamente** quando estrada, cerca, vala ou campo é construído sobre a célula.
6. **Prévia de construção e câmera:** Overlay vetorial liso sem serrilhado (`preview_tile_mesh` em `tiles.rs`); órbita `T` suave sem tremer árvores (`IsoCamera::set_orbiting`).

---

## 5. Próximos Passos Recomendados (Ordem Exata)

1. **Passo 0 — Aceite visual + Commit do lote atual:**
   - Marcelo testa o Milho Piloto 3D ao vivo (`P`/`M`/`G`/`F`/`H`).
   - Se precisar de ajustes visuais (altura, densidade, cor das espigas, textura dos sulcos), refinar `crates/render/src/crops3d.rs`.
   - Assim que aprovado, fazer commit + push das mudanças de `2F · Fertilidade e tratamentos` (`v8`) + `Milho piloto 3D` + docs.
2. **Passo 1 — `2F · Colheita e catálogo jogável (24 culturas)`:**
   - Confirmar com Marcelo 2 decisões pendentes de paridade (ver [docs/simfarm-3000-crop-parity.md](../docs/simfarm-3000-crop-parity.md)):
     1. `sweet_corn` (no catálogo atual) vs `sweet_potato` (presente na instalação DOS).
     2. `strawberries`: manter anual (como no DOS) ou perene.
   - Generalizar `CornStock` em `crates/sim/src/crops.rs` para suportar todas as **24 culturas** (anuais + perenes com rebrota `HarvestEnd`), maturidade, janela de colheita, perda por atraso e qualidade/valor afetados por estresse (`HarvestValue`).
   - Atualizar save (`v9` ou extensão limpa mantendo compatibilidade `v1–v8`) + testes com save intermediário.
3. **Passo 2 — `2F · Economia, cidade e --report`:**
   - Empréstimos, limite de crédito e juros; impostos anuais; preços de mercado, histórico e contratos futuros; crescimento e voto da cidade; avaliação anual; evolução da sede (estágios 0–5); `sf3k-cli simulate --report`.
4. **Passo 3 — `Gate M2` → início do `M3`:**
   - Rodar soak determinístico de 400 dias na CLI com save intermediário e comparar hashes/lançamentos.
   - Depois avançar no **M3**: edifícios rurais (9 tipos, começando por silo e celeiro), quarteirões urbanos, HUD estilo SC4 (`New Game → Crop Picker → Field Inspector → Harvest → Market → Save → Load`) e famílias visuais 3D das 24 culturas.

---

## 6. Armadilhas Técnicas Já Resolvidas (Para Não Repetir!)

- **Pureza do `crates/sim`:** **ZERO** dependências de Bevy, `std::time::Instant`, `HashMap` ou `HashSet`. Sempre usar `BTreeMap`/`BTreeSet` e `sf3k_sim::Rng` (que expõe `next_u64()`, **não** `next_u32()`).
- **Proibição de assets originais:** Nunca referenciar `extracted_assets/` em código ou `manifest.yaml` (validado em `sf3k-assets-meta`).
- **Bevy 0.20.1:**
  - `.chain()` em `add_systems` tem limite de **20 elementos** na tupla externa — agrupe sistemas relacionados em sub-tuplas `(a, b, c).chain()`.
  - `Assets::get_mut` retorna `AssetMut<'_, T>` — usar `let Some(mut x) = ...` e passar `&mut x`.
- **Compatibilidade de saves `v1–v8`:**
  - `WorldState::new(seed)` mantém `cash: 0` para preservar testes de simulação/compatibilidade; o caixa inicial jogável (`$20.000`) fica em `SimWorld::default()` (`crates/render/src/lib.rs`).
  - `CreateField` só inicializa `world.soil` quando `world.format_version >= 8`, para não quebrar `legacy_field_creation_upgrades_and_preserves_ids_after_reload` (`v3`).
- **Teste do título da janela (`apps/sf3k-game`):** `space_freezes_and_resumes_the_farm_clock` exige `title.ends_with(" | Paused")` quando pausado — nunca mover `{status}` para longe do fim do título.
- **Ambiente Windows / PowerShell:**
  - Usar `;` em vez de `&&` em comandos PowerShell.
  - Link do binário de teste do `sf3k-game` em debug leva ~3–5 min no Windows; para iteração rápida em simulação/IO, rodar `cargo test -p sf3k-sim -p sf3k-io --locked` (~2s) e deixar o workspace completo para a verificação final.
- **Geração de texturas com Pillow (se precisar):** nunca aplicar `GaussianBlur` em desenhos com canal alpha `(0,0,0,0)` sobre base opaca (causa halos escuros); misturar camadas RGB diretamente.

---

## 7. Prompt Pronto Para Colar na Nova Sessão

> Estamos continuando o **SimFarm 3000** (`simfarm3000/`). Leia primeiro [tasks/handoff.md](tasks/handoff.md) e [tasks/todo.md](tasks/todo.md) para pegar todo o contexto, estado atual do git (`main` em `5bb2f29` + mudanças locais verificadas de `2F · Fertilidade e tratamentos` v8 e `Milho piloto 3D`), preferências visuais e próximos passos. Vou testar agora o piloto 3D de milho (`cargo run -p sf3k-game --release`) e te passo o feedback para ajustarmos/commitarmos e seguirmos para as 24 culturas jogáveis!
