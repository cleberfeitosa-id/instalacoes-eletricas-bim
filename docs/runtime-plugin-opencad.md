# Runtime do plugin elétrico no OpenCAD Studio 2026.49

**Status:** prova de runtime concluída em perfil isolado em 2026-12-07. O plugin
foi instalado no perfil real em
`~/Library/Application Support/OpenCADStudio/plugins/com.feitosa.eletrico/`,
mas a primeira carga depende da aprovação do usuário no Plugin Manager.

## Ambiente verificado

- OpenCAD Studio **2026.49** (`build_rev b261dd3cec12`, API de plugin **46**).
- Plugin `com.feitosa.eletrico` v0.3.0, `cdylib` arm64.
- `ocs_plugin_api` v2026.49 por dependência git; `opencaddocument` no rev do host.
- Teste com `HOME` e `OCS_PLUGINS_DIR` próprios, sem tocar no perfil comum nem
  nos DWG/IFC de referência.

## Fluxo executado via MCP (host real, GUI)

1. Documento novo com 3 círculos, seleção dos 3.
2. `ELEC_PANEL` abriu o painel; `panel_action` preencheu projeto:
   220 V, monofásico, 60 Hz, 30 °C, Enel Ceará, NBR 5410.
3. `btn_save_config` persistiu a configuração.
4. `ELEC_ADD_CIRCUIT` criou `C1 — Iluminação social`, 30 m, B1, PVC.
5. `btn_assign_point` vinculou os 3 círculos como luminárias 60 W, fp 0,92.
6. XDATA conferida nas 3 entidades:
   `["2", uuid, "C1", "luminaria", "60.00", "0.920", "Sala"]`.
7. `ELEC_CALC`: 180 W, 0,89 A, disjuntor 10 A, seção 1,5 mm², queda 0,31%,
   status OK.
8. `ELEC_EXPORT` gerou resumo CSV, pontos CSV e memorial Markdown.
9. DWG salvo em `e2e-persist-*.dwg`; editor encerrado; nova instância abriu o
   arquivo e o painel mostrou 1 circuito, 3 pontos e cálculo atualizado.
10. `ELEC_VERIFY` e `ELEC_HIGHLIGHT` concluíram sem erro; 3 entidades
    selecionadas.

## Achados de contrato do host

- `HostApi::panel_snapshot_for_plugin` **não é implementado** para plugins
  out-of-process nesta versão; a chamada retorna
  `Authenticated panel snapshots are not supported by this host`.
- A solução adotada é espelhar os campos no plugin via
  `HostNotification::PanelAction` (`on_notification`) e usar esse estado nos
  comandos. O espelho é a fonte dos drafts; o host continua renderizando o
  painel.
- `DialogValue::ChoiceOptions` é necessário para atualizar as listas de
  circuitos em tempo real; `DialogValue::Choice` só troca a seleção.
- `panel_action` no MCP usa as `options` declaradas no `PanelDef` para
  preencher o texto padrão de uma `Choice`; para automação, envie `text`
  explícito quando a lista for dinâmica.
- Plugin de terceiro recém-instalado exige aprovação em `plugin.lock.json`;
  o repositório não grava esse consentimento.

## Limites atuais

- Um circuito por chamada de cálculo; não há ainda topologia de trechos,
  eletrodutos, comandos three-way/four-way nem quadros hierárquicos.
- O cálculo é o núcleo experimental (`electric-calculation`), Tabelas 35/36/37,
  e não constitui aprovação normativa.
- A edição de valores depende do painel aberto; comandos de cálculo,
  verificação e exportação funcionam sem ele.

## v0.4.0 — quadros, fases, verificações e desenho derivado

**Status:** compilado e testado fora do host (`cargo test`: 11 no núcleo de
cálculo + 44 no plugin). Instalado no perfil real
(`plugins/com.feitosa.eletrico/`) com hash conferido. **Não recarregado no
host nesta rodada** — a prova de runtime abaixo encerra na v0.3.0.

Mudanças que o teste no host precisa cobrir:

1. **Schema v3.** Projetos v2 abrem e migram sem perder cálculo; o registro
   antigo deve continuar legível após salvar/reabrir.
2. **Quadros.** `ELEC_ADD_BOARD`/`ELEC_LOAD_BOARD`/`ELEC_SAVE_BOARD`/
   `ELEC_DELETE_BOARD`, hierarquia e fases. Confirmar que o formulário
   recusa salvar um quadro para o qual não foi carregado.
3. **Fases.** Balanceamento derivado (maior carga primeiro) e
   desequilíbrio; conferir com um quadro trifásico de 3 circuitos.
4. **Verificações.** `ELEC_VERIFY` popula a tabela, a linha de comando e a
   lista de achados; `ELEC_GO_FINDING` deve selecionar a entidade (ou as
   entidades do circuito).
5. **Desenho derivado.** `ELEC_TAG_POINTS` cria
   `ELEC-ETIQUETAS` + textos; rodar de novo deve remover as etiquetas
   anteriores (`query_entities` por camada). `ELEC_UNIFILAR` usa
   `start_interactive` + `CommandStep::CommitManyAndEnd`; verificar undo e
   camada `ELEC-UNIFILAR`.
6. **Exportação.** Quatro arquivos (resumo, pontos, quantitativos, memorial).
7. **Seção mínima.** TUG/TUE devem sair com 2,5 mm² mesmo em carga baixa;
   conferir no memorial (parâmetro de projeto, não conclusão normativa).

Se `query_entities`, `entities_batch` ou `add_entities` não estiverem
disponíveis no host out-of-process desta versão, as etiquetas/unifilar devem
falhar com mensagem clara (e não corromper o projeto) — é o ponto de contrato
a verificar primeiro.

## v0.5.0 — ferramentas de automação (API v25), trechos, DPS/DR e multifilar

**Status:** validado no host real 2026.49 (`build_rev b261dd3c`, API 46) por
`OpenCADStudio --serve`, em perfil isolado (`OCS_PLUGINS_DIR` + `HOME` próprios,
`plugin.lock.json` com o hash do binário e consentimento explícito de teste).
Nenhuma escrita no perfil comum foi feita nesta rodada.

### Contrato do host confirmado

- `query_entities` por camada, `entities_batch` e `add_entities` **funcionam**
  no caminho out-of-process desta versão. As etiquetas e os diagramas usam
  esses três e não precisam de `start_interactive` quando chamados como
  ferramenta.
- `plugins` lista o plugin carregado com `api_version: 46` e as 16 ferramentas;
  `plugin_call` valida `arguments` contra o `input_schema` antes de chamar o
  plugin. `--serve` já entra com a automação habilitada (`control.enabled`).
- `plugin.lock.json` v1 aceita entradas `{sha256, library, version,
  repository}`. Sem entrada aprovada o plugin **não carrega** em `--serve`
  (não há GUI para o diálogo de consentimento); o carregamento aparece no
  stderr como `Loaded plugin: Elétrica — Projeto e Cálculo (com.feitosa.eletrico 0.5.0)`.

### Fluxo executado (E2E, uma sessão `--serve` + reabertura em outra)

1. Documento novo; 5 círculos por `run CIRCLE`.
2. `project_set` (220 V, monofásico, 60 Hz, 30 °C, Enel Ceará, NBR 5410).
3. `board_upsert` QD1 (1F, 40 A, DPS Tipo 2 · 40 kA · 1,5 kV · 2P).
4. `circuit_upsert` C1 (iluminação, 20 m, B1, three-way com 2 pontos) e C2
   (TUG, 15 m, DR 30 mA 2P).
5. `conduit_upsert` T1 (QD1 → CAIXA-1, 12,5 m, compartilhado por C1 e C2).
6. `point_assign`: 2 luminárias 60 W fp 0,92 (C1), 2 interruptores (0 W, C1),
   1 tomada 2P+T 1200 W em área molhada (C2).
7. `calculate`: C1 OK (10 A, 1,5 mm², queda 0,14%) e C2 OK (10 A, 2,5 mm²,
   queda 0,57%).
8. `verify`: **0 erros, 0 avisos** (comutação e DR agora fecham: viajantes
   assumidos pelo modo e interruptores vinculados).
9. `tag_points`: 5 textos em `ELEC-ETIQUETAS`.
10. `diagram_draw` unifilar na origem (100,0,0): 20 entidades em
    `ELEC-UNIFILAR`; multifilar na origem (200,0,0): substitui as 20 por 24.
11. `report_export`: resumo, pontos, quantitativos (CSV) e memorial (MD).
12. `export_json`, `save` DWG (30.957 bytes); nova instância `open`: projeto,
    5 pontos, cálculo atual, camadas e verificação idênticos.
13. **Undo e camada:** redesenhar o unifilar cria 20 entidades e remove 24;
    um `undo` restaura as 24 anteriores. `tag_points` + `undo` mantém a
    camada consistente. As camadas `ELEC-ETIQUETAS` e `ELEC-UNIFILAR` não acumulam lixo.
14. `import_json` do arquivo exportado: aceito, com o mesmo resumo.

### Correções que o E2E forçou

- Interruptor com 0 W era recusado por `validate_point_inputs` (a mensagem já
  dizia "entre 0 e 100.000 W"). Agora 0 W é válido e não entra na demanda;
  sem isso não era possível vincular os interruptores de um three-way.
- `circuit_upsert` com comutação declarada e sem `wiring` explícito assumia 0
  viajante e acusava CMD-002 no circuito recém-criado; os viajantes do modo
  entram na composição assumida.
- `installed_power_w` devolvia `-0.0` no JSON.

## v0.6.0 — geometria de eletrodutos, indicação de condutores e símbolos agrupados

**Status:** validado no host 2026.49 por `--serve`, em perfil isolado, com o
projeto real `JN24_BLO_PB_ELE_IL&TO.dwg` (**cópia** de trabalho; o original em
`~/Downloads` não foi alterado). Saída salva em
`.../dwg-inspect/JN24-teste-plugin-v2.dwg` (5,32 MB) e reaberta em outra sessão.

### O que foi exercitado no desenho real

- **Eletrodutos a partir da geometria.** `EL-Condutos (Teto)` tem linhas;
  `EL-Condutos (Baixa)` tem splines. Dois trechos criados por `conduit_upsert`
  com `handles`: T1 (Teto) mediu 4,00 m das linhas; T2 (Baixa) mediu 5,45 m
  das splines (comprimento pelos *fit points*). `level` veio da camada.
- **Indicação de condutores.** `conduit_tag` gravou 5 textos em
  `ELEC-ELETRODUTOS` (cabeçalho do trecho + circuito/fases/neutro/PE/retornos/
  viajantes/seção por circuito); nenhum trecho foi pulado depois de tratar
  `Spline` e `MText`.
- **Símbolos explodidos.** `EL-Interruptor` (linha+círculo+hatch) e
  `EL-Tomadas` (MText) não são blocos: foram vinculados com `"group": true`,
  um ponto por conjunto, XDATA em cada entidade e uma etiqueta por ponto
  (2 em `ELEC-ETIQUETAS`).
- **Cálculo e verificação.** C1 OK (10 A, 1,5 mm², 0,10%), C2 OK (10 A,
  2,5 mm², 0,75%); 0 erros e 0 avisos.
- **Bug do bloco reproduzido e fechado.** O grupo de tomadas foi convertido em
  bloco por `block_define` (insert `1BB365`); o circuito C2 foi excluído **sem
  força** — o vínculo órfão foi limpo (`orphan_points_removed: 1`) e a
  exclusão concluiu.
- **Persistência.** Projeto, 2 trechos, 2 pontos, cálculo atual e as camadas
  `ELEC-ETIQUETAS` (2) e `ELEC-ELETRODUTOS` (5) sobreviveram ao salvar/reabrir.

## v0.7.0 — símbolos do projeto, indicação simbólica e painel

**Status:** validado no host 2026.49 por `--serve` no projeto real JN24 (cópia).
64 testes, `fmt` e Clippy limpos. DWG salvo com 5,32 MB e reaberto.

- **Símbolos.** `symbols_set` registra papel → bloco do desenho
  (`luminaria` ← `logo-UFCA-pb` neste teste) e o unifilar passa a inserir a
  referência de bloco; sem registro, usa a biblioteca vetorial interna
  (luminária, tomada, interruptor, TUE, quadro, disjuntor, DR, DPS). O
  registro persiste no XRecord e reapareceu no `project_get` após reabrir.
- **Indicação de condutores simbólica.** `conduit_tag` desenhou 16 entidades
  em `ELEC-ELETRODUTOS` para dois trechos: um traço por condutor (4 em C1,
  3 em C2), etiqueta por circuito e cabeçalho com material, Ø sugerido pela
  ocupação, polegada comercial e nível (`PVC Ø20 mm (1/2")`, `Aço …`).
- **Painel.** Salvar circuito grava no circuito selecionado (sem etapa de
  carregar); seções de Eletrodutos (origem/destino/nível/comprimento/material/
  circuitos) e Símbolos do projeto (papel + definir do bloco selecionado).
- **Contrato do host.** `block_define` (automação) continua sendo o caminho
  para converter geometria em bloco; a API de plugin não expõe criação de
  blocos, por isso o símbolo é uma referência a um bloco já existente.

## v0.8.0 — eletroduto pela camada e biblioteca de símbolos

Validado no host 2026.49 por `--serve` no JN24 (cópia).

- **Sem origem/destino.** `conduit_mark` (e `ELEC_MARK_CONDUITS`) marca a
  seleção ou varre `conduit_layers` (padrão `EL-Condutos*`, `ELETRODUTO*`,
  `ELETRODUTOS*`): um trecho por entidade, comprimento medido, nível da camada
  e circuito do circuito selecionado. No teste: 3 trechos (2 Teto, 1 Baixa),
  6,37 m, nenhum campo de origem/destino preenchido; `CON-002` só reclama de
  preenchimento parcial.
- **Indicação.** 18 entidades em `ELEC-ELETRODUTOS` (3 cabeçalhos, traços de
  condutor e etiquetas); os três trechos com C1 atribuído.
- **Persistência.** DWG salvo (5,32 MB) e reaberto: 3 trechos e 18 entidades na
  camada.
- **Biblioteca.** `assets/simbolos-eletricos.dxf` com 10 blocos e atributos
  CIRCUITO/POTENCIA/DESCRICAO, gerada por script; a API de plugin não cria
  blocos, então a biblioteca entra pelo template/desenho e `symbols_set` mapeia
  o papel para o bloco.

### Pendências declaradas desta rodada

- O painel ainda não tem editor de trechos (origem/destino/circuitos); hoje o
  caminho completo é por ferramentas (IA/CI/automação) e o comando
  `ELEC_ADD_CONDUIT` cria o trecho a partir da seleção com origem/destino
  provisórios.
- A indicação de condutores é um bloco de texto por trecho na camada
  `ELEC-ELETRODUTOS`; separar por `EL-Fios (Fase 1/Neutro/Terra/Retorno)` como
  no desenho de referência exige desenhar as linhas de fio, não só etiquetar.
- Símbolos de unifilar por bloco (estética) ainda não configuráveis; o diagrama
  continua esquemático.

### Pendências desta rodada

- `import_layers` foi exercitado no host com `kind` explícito (o `--serve` não
  cria camadas de projeto); a classificação por nome de camada está coberta no
  teste unitário e falta um DWG real com camadas `LUMINARIA`/`TOMADA`.
- A aprovação no perfil real continua pendente de decisão do usuário.
