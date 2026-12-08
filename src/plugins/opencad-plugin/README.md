# Elétrica — Projeto e Cálculo (OpenCAD Studio)

> English overview of the project: [README.md](../../../README.md).

Plugin nativo (`cdylib`) para lançar, dimensionar e documentar instalações
elétricas prediais dentro do OpenCAD Studio 2026.49. O desenho é a fonte de
verdade: o projeto fica num XRecord do DWG e cada ponto guarda seu UUID,
circuito e dados de carga numa XDATA da própria entidade.

> Cálculos experimentais (Tabelas 35/36/37 da NBR 5410). Não substituem
> revisão por profissional habilitado nem constituem aprovação normativa.
> As verificações apontam pendências; não emitem parecer de conformidade.

## O que o plugin faz (v0.8.0)

| Área | Recurso |
|---|---|
| Projeto | tensão padrão, sistema, frequência, temperatura, concessionária, norma |
| Quadros | cadastro de QD/QM com hierarquia (alimentador), fases, tensão própria e disjuntor geral |
| Circuitos | tipo, quadro, fase (R/S/T/auto), comprimento, método (A1–D), isolação, agrupamento, DR declarado (sensibilidade/polos/corrente), disjuntor manual, tensão própria, comutação simples/three-way/four-way |
| Quadros + DPS | hierarquia, fases, disjuntor geral e DPS declarado (tipo, In kA, Up kV, polos) |
| Condutores | composição por função (fases, neutro, PE, retornos, viajantes) e reserva de orçamento |
| Pontos | vínculo por seleção/handle, potência, fp, ambiente, área molhada; **símbolos agrupados** (uma tomada explodida em linha+círculo+hatch conta como um ponto) e registro do bloco/tipo de origem |
| Eletrodutos | **marcação pela camada**, sem origem/destino: selecione o traçado (ou use as camadas configuradas) e o plugin mede, classifica o nível e atribui o circuito selecionado; a **indicação de condutores** desenha um traço por condutor, etiqueta por circuito e a especificação (material, Ø, polegada, nível) |
| Símbolos | registro por projeto (papel → bloco do desenho) para luminária, tomada, interruptor, TUE, quadro, disjuntor, DR e DPS; sem bloco, o diagrama usa a biblioteca vetorial interna |
| Símbolos | biblioteca de blocos pronta em `assets/simbolos-eletricos.dxf` (luminária, tomada, interruptores, TUE, quadro, disjuntor, DR, DPS, caixa) com atributos CIRCUITO/POTENCIA/DESCRICAO, além do registro papel → bloco do projeto |
| Automação | 19 ferramentas (`project_get`, `board_upsert`, `circuit_upsert`, `point_assign`, `calculate`, `verify`, `report_export`, `tag_points`, `diagram_draw`, `conduit_upsert`, `conduit_tag`, `conduit_mark`, `symbols_set`, `import_layers`, `export_json`…) para IA, MCP e CI |
| Cálculo | corrente, seção mínima por tipo, capacidade corrigida, disjuntor, queda de tensão, status por circuito |
| Quadros | balanceamento automático de fases por demanda, desequilíbrio por quadro |
| Verificações | 20+ regras com severidade, elemento afetado, ação e referência; navegação do achado até a entidade |
| Desenho | etiquetas de circuito nos pontos, unifilar e multifilar (um traço por condutor) do quadro em camadas próprias |
| Entrega | resumo CSV, pontos CSV, quantitativos CSV e memorial Markdown com quadros, fases, condutores e pendências |

## Requisitos

- OpenCAD Studio 2026.49 (API de plugin 46).
- macOS arm64 (binário compilado neste repositório) ou compilar para a
  plataforma desejada.
- Licença do plugin: GPL-3.0-only, a mesma do `ocs_plugin_api`.

## Instalação

### Pelo Plugin Manager (releases do GitHub)

No OpenCAD Studio: **Plugin Manager → Adicionar repositório** →
`cleberfeitosa-id/instalacoes-eletricas-bim`, depois escolha a release (por
exemplo `v0.7.0`) e **Instalar**. Se a lista aparecer vazia, atualize a entrada
do repositório: o Manager lê as *releases*, não o código do `main`.

Cada release precisa publicar exatamente dois assets:

- `plugin.toml`
- `libelectric_opencad_plugin-macos-aarch64.dylib`

(`macos-aarch64` para Apple Silicon; `macos-x86_64`, `linux-x86_64`,
`windows-x86_64` para as outras plataformas, com a extensão correspondente.)
Sem esse par o host responde "0 versões instaláveis".

### Manual (desenvolvimento)

```sh
cd src/plugins/opencad-plugin
cargo build --release

DEST="$HOME/Library/Application Support/OpenCADStudio/plugins/com.feitosa.eletrico"
mkdir -p "$DEST"
cp plugin.toml target/release/libelectric_opencad_plugin.dylib "$DEST/"
```

Reinicie o OpenCAD Studio. Na primeira carga de um plugin de terceiros o host
pede aprovação (registro em `plugins/plugin.lock.json`); aprove no
**Plugin Manager**. Nenhum consentimento é gravado por este repositório.

### Empacotar uma release

```sh
./scripts/package-release.sh 0.7.1
gh release create v0.7.1 dist/plugin.toml \
  dist/libelectric_opencad_plugin-macos-aarch64.dylib --title "v0.7.1"
```

## Fluxo de trabalho

Abra o painel pelo ribbon **Elétrica → Painel** ou pelo comando `ELEC_PANEL`.

1. **Projeto** — tensão padrão, sistema, frequência, temperatura ambiente,
   concessionária e norma. **Salvar configuração**.
2. **Quadros** — **Adicionar** cria `QD1`, `QD2`… Preencha nome, quadro de
   alimentação, fases e disjuntor geral e clique **Salvar**. Use **Carregar**
   antes de editar um quadro já existente (o formulário mostra um quadro por
   vez; o plugin recusa salvar um quadro para o qual o formulário não foi
   carregado).
3. **Circuitos** — preencha nome/tipo/quadro/fase/comprimento/método/isolação,
   composição de condutores e clique **Adicionar**. O ID é automático
   (`C1`, `C2`, …). **Carregar** traz o circuito selecionado para edição.
4. **Pontos e cargas** — selecione entidades no desenho, escolha circuito,
   tipo, potência, fp, ambiente e marque “área molhada” quando aplicável;
   clique **Atribuir aos selecionados**. O vínculo é gravado na entidade
   (XDATA) e no projeto.
5. **Calcular** — agrega cargas por circuito, aplica a seção mínima do tipo,
   calcula corrente, seção, disjuntor e queda, e marca o resultado como
   atualizado. Alterar qualquer entrada invalida o cálculo.
6. **Verificar** — roda as regras e lista os achados. Selecione um achado e
   use **Ir para o achado** para selecionar a entidade (ou as entidades do
   circuito) no desenho.
7. **Etiquetar pontos** — desenha `C1 · 60 W` junto a cada ponto vinculado na
   camada `ELEC-ETIQUETAS`. Rodar de novo substitui as etiquetas anteriores
   (quando o host suporta consulta por camada).
8. **Unifilar do quadro** — clique no ponto de inserção e o plugin desenha o
   diagrama esquemático do quadro selecionado na camada `ELEC-UNIFILAR`.
9. **Exportar** — grava quatro arquivos ao lado do caminho escolhido:
   `<nome>.csv` (projeto, quadros e circuitos), `<nome>-pontos.csv`,
   `<nome>-quantitativos.csv` e `<nome>.md` (memorial). Exige cálculo
   atualizado.

## Comandos

| Comando | Função |
|---|---|
| `ELEC_PANEL` | abre/fecha o painel e sincroniza o estado do projeto |
| `ELEC_REFRESH` | relê o projeto e atualiza o painel |
| `ELEC_SAVE_CONFIG` | salva a configuração do projeto |
| `ELEC_ADD_BOARD` | cria quadro com o ID livre seguinte (`QD1`, `QD2`, …) |
| `ELEC_LOAD_BOARD` | carrega o quadro selecionado no formulário |
| `ELEC_SAVE_BOARD` | grava alterações do quadro carregado |
| `ELEC_DELETE_BOARD` | exclui quadro sem circuitos e sem quadros filhos |
| `ELEC_ADD_CIRCUIT` | cria circuito com o ID livre seguinte |
| `ELEC_SAVE_CIRCUIT` | grava alterações do circuito carregado |
| `ELEC_LOAD_CIRCUIT` | carrega o circuito selecionado no formulário |
| `ELEC_DELETE_CIRCUIT` | exclui circuito sem pontos |
| `ELEC_ASSIGN_POINT` | vincula a seleção ao circuito/ponto configurado |
| `ELEC_LOAD_POINT` | carrega o ponto da entidade selecionada |
| `ELEC_CLEAR_POINT` | remove XDATA e ponto do projeto da seleção |
| `ELEC_CALC` | recalcula todos os circuitos |
| `ELEC_VERIFY` | roda as regras de verificação e lista os achados |
| `ELEC_GO_FINDING` | seleciona no desenho a entidade do achado escolhido |
| `ELEC_HIGHLIGHT` | seleciona as entidades do circuito |
| `ELEC_TAG_POINTS` | desenha as etiquetas de circuito nos pontos |
| `ELEC_UNIFILAR` | insere o unifilar esquemático do quadro |
| `ELEC_MULTIFILAR` | insere o multifilar do quadro (um traço por condutor) |
| `ELEC_EXPORT` | exporta resumo, pontos, quantitativos e memorial |
| `ELEC_MARK_CONDUITS` | marca como eletroduto a seleção (ou as camadas configuradas), medindo, classificando o nível e atribuindo o circuito selecionado |
| `ELEC_TAG_CONDUITS` | desenha a indicação de condutores (traços + especificação) nos trechos com geometria |
| `ELEC_CLEAR_CONDUITS` | remove a marcação de eletroduto da seleção |
| `ELEC_SET_SYMBOL` | define o bloco selecionado como símbolo do papel escolhido no painel |

## Regras de verificação

Cada achado traz código, severidade, alvo, ação e referência. As regras
dependem apenas do modelo; o vínculo XDATA↔entidade é conferido no host.

| Código | Severidade | Regra |
|---|---|---|
| `TEN-001` | erro | tensão padrão não configurada |
| `TEN-002` | erro | circuito usa tensão padrão inexistente |
| `QDR-001` | aviso | projeto sem quadro |
| `QDR-002` | aviso | circuito sem quadro |
| `QDR-003/004` | erro | quadro pai inexistente / hierarquia com ciclo |
| `QDR-005` | info | quadro sem circuitos |
| `QDR-006` | aviso | quadro sem disjuntor geral declarado |
| `QDR-007` | erro | circuito aponta para quadro inexistente |
| `ELE-000` | aviso | nenhum circuito criado |
| `ELE-001` | erro | ponto aponta para circuito inexistente |
| `ELE-002` | aviso | circuito sem pontos |
| `ELE-003` | aviso | ponto sem handle de entidade (migração) |
| `ELE-004` | info | interruptor com potência declarada |
| `ELE-005` | aviso | ponto de carga sem potência |
| `DIM-001` | erro | seção abaixo do mínimo adotado para o tipo |
| `DIM-002` | erro | dimensionamento não encontrado |
| `DIM-003` | aviso | cálculo desatualizado |
| `DIM-004/007` | info | circuito pendente de cálculo |
| `DIM-005` | aviso | queda acima do limite adotado |
| `DIM-006` | info | aviso de dimensionamento herdado do cálculo |
| `PRO-001` | erro | `Ib > In` |
| `PRO-002` | erro | `In > Iz` |
| `FAS-001` | aviso | desequilíbrio de fases acima do limite |
| `FAS-002/003` | erro | fase ou fases do circuito incompatíveis com o quadro |
| `SEG-001` | aviso | ponto em área molhada sem DR declarado |
| `SEG-002` | info | DR em circuito trifásico com neutro (conferir polos) |
| `SEG-003` | erro | circuito sem condutor de proteção |
| `SEG-004` | info | circuito de comando sem viajantes declarados |
| `SEG-005` | info | TUE sem DR declarado |
| `REV-001` | info | cálculo ainda não executado |
| `DR-001` | erro | DR declarado com corrente menor que o disjuntor |
| `DR-002` | erro | polos do DR incompatíveis com fases + neutro |
| `DR-003` | aviso | sensibilidade de DR fora de 30/100/300/500 mA |
| `DPS-001` | info | quadro sem DPS declarado |
| `DPS-002` | aviso | DPS declarado sem In (kA) ou Up (kV) |
| `DPS-003` | aviso | polos do DPS incompatíveis com o quadro |
| `CMD-001` | erro | modo de comutação com menos interruptores que o mínimo |
| `CMD-002` | erro | viajantes declarados diferentes dos exigidos pelo modo |
| `CMD-003` | aviso | comutação sem interruptores vinculados no desenho |
| `CON-001` | erro | trecho de eletroduto com comprimento inválido |
| `CON-002` | aviso | trecho sem origem ou destino |
| `CON-003` | info | trecho que não compartilha nenhum circuito |
| `CON-004` | erro | trecho referenciando circuito inexistente |
| `CON-005` | erro | identificador de trecho duplicado |
| `CON-006` | erro | ocupação do eletroduto acima do limite adotado (40%) |
| `CON-007` | aviso | diâmetro declarado menor que o exigido pela ocupação |
| `CON-008` | info | trecho sem geometria associada no desenho |
| `XDT-001/002` | aviso | XDATA da entidade diverge do projeto / entidade ausente |

Limites declarados: seção mínima por tipo (iluminação/comando 1,5 mm²,
TUG/TUE 2,5 mm²) e queda máxima (4%) são **parâmetros de projeto** adotados
neste plugin, revisáveis no núcleo; não são conclusão de conformidade. O
balanceamento de fases é uma sugestão derivada (maior carga primeiro, menor
fase acumulada), nunca um valor gravado sem revisão. O unifilar e as
etiquetas são desenhos derivados do modelo — a fonte continua sendo o modelo.

## Quantitativos

- Comprimento de condutor = percurso **declarado** do circuito × número de
  condutores da função × (1 + reserva%). Não é medição geométrica.
- Eletroduto = soma dos **trechos** declarados, cada trecho contado uma única
  vez mesmo quando compartilhado por vários circuitos. Sem trechos declarados,
  o total é um piso pela soma dos percursos dos circuitos.
- Diâmetro do trecho: usa o declarado ou sugere o menor comercial pela taxa de
  ocupação adotada (40% da seção interna); `CON-006/007` apontam o que não
  fecha.
- Caixas = pontos vinculados; disjuntores = quantidade por corrente nominal
  calculada; DRs por sensibilidade; quadros com DPS declarado; circuitos por
  modo de comutação.

## Persistência

- **Projeto**: XRecord `PROJECT` sob o dicionário `FEITOSA_ELEC`, JSON em
  chunks de 127 bytes, schema **v7**. Migra automaticamente v1–v6
  (projetos antigos entram sem trechos, DPS, DR estruturado e comutação; as
  verificações apontam o que falta). `export_json`/`import_json` permitem
  versionar o modelo fora do DWG; a importação valida quadros, circuitos e
  pontos antes de gravar.
- **Ponto**: XDATA `FEITOSA_ELEC` na entidade, campos
  `["2", uuid, circuito, tipo, potência, fp, descrição]`.
- Alterações de entrada incrementam `revision` e invalidam o cálculo; o
  resultado guarda a revisão que o produziu.

## Ferramentas de automação (API v25)

O plugin declara 16 ferramentas que o host lista em `plugins` e executa por
`plugin_call` (uma chamada = um passo de undo). Elas não leem o espelho do
painel: cada ferramenta carrega o projeto do XRecord, valida os argumentos e
grava. É o caminho para IA, MCP e CI sem GUI — inclusive em `--serve`.

| Ferramenta | Uso |
|---|---|
| `project_get` / `project_set` | ler o modelo completo / configurar nome, tensão, sistema, frequência, temperatura, concessionária, norma |
| `board_upsert` | criar/atualizar quadro com hierarquia, fases, disjuntor geral e DPS |
| `circuit_upsert` / `circuit_delete` | criar/editar circuito (DR, comutação, condutores) / excluir sem pontos |
| `point_assign` / `point_clear` | vincular handles (ou a seleção) a um circuito com XDATA / remover vínculo |
| `conduit_upsert` | trecho de eletroduto compartilhado entre circuitos |
| `calculate` / `verify` | dimensionar e gravar / rodar regras e conferir XDATA↔desenho |
| `tag_points` / `diagram_draw` | etiquetas nos pontos / unifilar ou multifilar do quadro na origem informada |
| `report_export` | resumo, pontos, quantitativos (CSV) e memorial (Markdown) |
| `import_layers` | classificar entidades pela camada e vinculá-las a um circuito |
| `export_json` / `import_json` | versionar/reimportar o projeto com validação |

Exemplo headless (`OpenCADStudio --serve`, uma requisição JSON por linha):

```json
{"protocol":1,"request_id":"1","op":"plugin_call","document_id":2,
 "plugin":"com.feitosa.eletrico","tool":"board_upsert",
 "arguments":{"id":"QD1","name":"Geral","phases":1,"main_breaker_a":40}}
```

`plugins` mostra o `input_schema` de cada ferramenta; o host recusa argumentos
fora do schema antes de chamar o plugin.

## Biblioteca de símbolos

`assets/simbolos-eletricos.dxf` (gerado por `scripts/make_symbol_library.py`)
traz blocos típicos em milímetros, nas camadas `EL-Luminarias`, `EL-Tomadas`,
`EL-Interruptor`, `EL-Equipamentos`, `EL-Quadros`, `EL-Protecoes` e
`EL-Caixas`:

`LUMINARIA_LED`, `TOMADA_2PT`, `INTERRUPTOR_SIMPLES`, `INTERRUPTOR_3WAY`,
`TUE_EQUIPAMENTO`, `QUADRO_DISTRIBUICAO`, `DISJUNTOR`, `DR_2P`, `DPS_T2`,
`CAIXA_PASSAGEM`.

Cada bloco tem atributos `CIRCUITO`, `POTENCIA` e `DESCRICAO` para
preenchimento no editor. Como o host não expõe criação de blocos para plugins,
a biblioteca é usada no desenho (abrir o DXF, copiar os símbolos para o
template e rodar `BLOCK`, ou inserir o DXF como base). Depois, selecione um
bloco e use **Símbolos do projeto → Definir do bloco selecionado**; o unifilar
passa a inserir aquele bloco. Sem definição, o diagrama usa a biblioteca
vetorial interna.

## Símbolos dos pontos

O ponto elétrico pode ser um **bloco** ou um **símbolo agrupado**. Em desenhos
de referência os símbolos vêm explodidos (linha + círculo + hatch + texto na
mesma camada, sem bloco): nesse caso o vínculo agrupa todos os handles num
único ponto (`"group": true` em `point_assign`), com XDATA em cada entidade e
quantitativo contando um ponto. O nome do bloco (ou o tipo da geometria) fica
gravado em `entity_type`, então o relatório mostra o que foi vinculado.

`require_block` (opcional) recusa entidades que não sejam referência de bloco;
use quando o padrão do escritório for biblioteca de blocos. O host 2026.49 não
expõe criação de blocos pela API de plugin, então converter geometria em bloco
é feito no editor (`BLOCK`) ou pela automação (`block_define`).

## Limitação relevante do host

O host 2026.49 não oferece `panel_snapshot_for_plugin` a plugins
out-of-process (“Authenticated panel snapshots are not supported by this
host”). Por isso os **comandos** mantêm um espelho dos campos do painel
alimentado por `HostNotification::PanelAction` (`on_notification`) e usam esse
espelho. Consequência prática para o uso por comandos: **editar valores pelo
painel**; cálculo/verificação/exportação funcionam sem ele. As **ferramentas**
não têm essa dependência — criam e editam o modelo direto no XRecord, e são o
caminho recomendado para automação sem GUI.

## Verificação executada

- `cargo test` no núcleo: **11 testes** (Tabelas 35/36/37, fatores, seção
  mínima, limite de queda customizável, fórmulas mono/trifásica).
- `cargo test` no plugin: **65 testes** (modelo, migração v1/v2/v3, DPS, DR,
  comutação, trechos compartilhados, balanceamento de fases, regras,
  quantitativos, relatórios, etiquetas/unifilar/multifilar, ferramentas com um
  host em memória, unicidade de IDs do painel).
- `cargo clippy --all-targets`: sem avisos.
- Painel: o circuito selecionado na lista é o alvo de Salvar (sem passo "carregar"); seções novas de **Eletrodutos** e **Símbolos do projeto**.
- Projeto real **JN24 (PB)**: conduítes lidos de `EL-Condutos (Teto)` (linhas, 4,00 m) e `EL-Condutos (Baixa)` (splines, 5,45 m); símbolos explodidos de `EL-Interruptor`/`EL-Tomadas` agrupados em um ponto cada; indicação de condutores (5 textos) e etiquetas (2) gravadas; cálculo OK; exclusão de circuito após transformar o grupo em bloco limpou o vínculo órfão; DWG salvo e reaberto com modelo, cálculo e camadas intactos.
- Runtime no host 2026.49 por `--serve` (perfil isolado, sem janela), v0.5.0:
  documento novo → quadro com DPS → 2 circuitos (three-way e DR) → trecho
  compartilhado → 5 pontos → cálculo (C1 e C2 OK) → verificação (0 erro,
  0 aviso) → etiquetas (5) → unifilar (20 entidades) → multifilar → 4
  relatórios → salvar DWG → reabrir em outra instância com projeto, pontos,
  cálculo e camadas idênticos. Undo após redesenhar o unifilar restaura as 24
  entidades anteriores. Detalhes em `docs/runtime-plugin-opencad.md`.

## Build e testes

```sh
cargo fmt --check
cargo test
cargo build --release
```

O `plugin.toml` declara `api_version = 46`, `ribbon_order = 120` e o prefixo
`ELEC_`. O binário exporta `ocs_plugin_api_version`, `ocs_plugin_register` e
`ocs_plugin_run` via `export_plugin!`.
