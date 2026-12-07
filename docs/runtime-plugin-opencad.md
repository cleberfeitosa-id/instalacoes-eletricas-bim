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
