# Elétrica — Projeto e Cálculo (OpenCAD Studio)

Plugin nativo (`cdylib`) para lançar, dimensionar e documentar instalações
elétricas prediais dentro do OpenCAD Studio 2026.49. O desenho é a fonte de
verdade: o projeto fica num XRecord do DWG e cada ponto guarda seu UUID,
circuito e dados de carga numa XDATA da própria entidade.

> Cálculos experimentais (Tabelas 35/36/37 da NBR 5410). Não substituem
> revisão por profissional habilitado nem constituem aprovação normativa.
> As verificações apontam pendências; não emitem parecer de conformidade.

## O que o plugin faz (v0.4.0)

| Área | Recurso |
|---|---|
| Projeto | tensão padrão, sistema, frequência, temperatura, concessionária, norma |
| Quadros | cadastro de QD/QM com hierarquia (alimentador), fases, tensão própria e disjuntor geral |
| Circuitos | tipo, quadro, fase (R/S/T/auto), comprimento, método (A1–D), isolação, agrupamento, DR, disjuntor manual, tensão própria |
| Condutores | composição por função (fases, neutro, PE, retornos, viajantes) e reserva de orçamento |
| Pontos | vínculo por seleção no desenho, potência, fp, ambiente, área molhada |
| Cálculo | corrente, seção mínima por tipo, capacidade corrigida, disjuntor, queda de tensão, status por circuito |
| Quadros | balanceamento automático de fases por demanda, desequilíbrio por quadro |
| Verificações | 20+ regras com severidade, elemento afetado, ação e referência; navegação do achado até a entidade |
| Desenho | etiquetas de circuito nos pontos e unifilar esquemático do quadro em camadas próprias |
| Entrega | resumo CSV, pontos CSV, quantitativos CSV e memorial Markdown com quadros, fases, condutores e pendências |

## Requisitos

- OpenCAD Studio 2026.49 (API de plugin 46).
- macOS arm64 (binário compilado neste repositório) ou compilar para a
  plataforma desejada.
- Licença do plugin: GPL-3.0-only, a mesma do `ocs_plugin_api`.

## Instalação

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
| `ELEC_EXPORT` | exporta resumo, pontos, quantitativos e memorial |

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
- Eletroduto = soma dos percursos declarados; compartilhamento entre circuitos
  ainda não é modelado, então o valor é um piso.
- Caixas = pontos vinculados; disjuntores = quantidade por corrente nominal
  calculada.

## Persistência

- **Projeto**: XRecord `PROJECT` sob o dicionário `FEITOSA_ELEC`, JSON em
  chunks de 127 bytes, schema **v3**. Migra automaticamente v1 e v2
  (projetos antigos entram sem quadro e sem composição de condutores; as
  verificações apontam o que falta).
- **Ponto**: XDATA `FEITOSA_ELEC` na entidade, campos
  `["2", uuid, circuito, tipo, potência, fp, descrição]`.
- Alterações de entrada incrementam `revision` e invalidam o cálculo; o
  resultado guarda a revisão que o produziu.

## Limitação relevante do host

O host 2026.49 não oferece `panel_snapshot_for_plugin` a plugins
out-of-process (“Authenticated panel snapshots are not supported by this
host”). Por isso o plugin mantém um espelho dos campos do painel alimentado
por `HostNotification::PanelAction` (`on_notification`) e usa esse espelho nos
comandos. Consequência prática: **editar valores pelo painel**; comandos de
cálculo/verificação/exportação funcionam sem o painel, mas criação/edição de
quadros, circuitos e atribuição de pontos leem o último estado do painel.

## Verificação executada

- `cargo test` no núcleo: **11 testes** (Tabelas 35/36/37, fatores, seção
  mínima, limite de queda customizável, fórmulas mono/trifásica).
- `cargo test` no plugin: **44 testes** (modelo, migração v1/v2, serialização
  XRecord, balanceamento de fases, regras de verificação, quantitativos,
  relatórios, etiquetas/unifilar, unicidade de IDs do painel).
- Runtime no host: provado na v0.3.0 em perfil isolado (XDATA, cálculo,
  exportação, salvar/reabrir DWG). **A v0.4.0 ainda não foi recarregada no
  host**; o `docs/runtime-plugin-opencad.md` lista o roteiro de revalidação.

## Build e testes

```sh
cargo fmt --check
cargo test
cargo build --release
```

O `plugin.toml` declara `api_version = 46`, `ribbon_order = 120` e o prefixo
`ELEC_`. O binário exporta `ocs_plugin_api_version`, `ocs_plugin_register` e
`ocs_plugin_run` via `export_plugin!`.
