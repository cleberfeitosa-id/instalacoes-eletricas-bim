# Levantamento técnico — IFC/DWG, plugin e integração OpenCAD

**Status:** auditoria inicial concluída; nenhuma alteração foi feita nos arquivos IFC/DWG originais.

## Conclusão executiva

O caso de referência é útil para iniciar o plugin: contém pontos, cargas, rótulos de circuito, comandos, quadros, geometrias de condutos e listas de cabos/materiais. Não contém, porém, uma topologia elétrica completa e normalizada que possamos simplesmente importar e tratar como verdade. Os circuitos aparecem principalmente em Psets do exportador suíte de referência; os trechos de conduto não carregam uma relação explícita circuito→trecho, e o IFC não representa circuitos/sistemas elétricos com as entidades e relações IFC correspondentes.

O principal bloqueio de integração que parecia existir foi reduzido: o OpenCAD instalado é 2026.47.0, e o contrato/API correspondente está disponível no código oficial do OpenCAD. O contrato permite construir um plugin nativo, selecionar e alterar entidades, persistir XDATA e receber alterações do documento. O código atual do projeto não usa essa API: o crate chamado `opencad-plugin` ainda é somente uma CLI JSON. Compilei o template oficial de plugin contra o contrato da versão instalada, mas ainda não carreguei nem testei um plugin dentro da aplicação.

## Inventário verificado nos arquivos locais

Hashes dos originais confirmados durante a auditoria:

- DWG: `decfbcbf824f14643b6848e0873df560fc5bc5348139fe7ce9a6816b024f2fd4`
- IFC: `ac82737361095cb768c53614b69ea4e7bd9ba06d33a64aa9cf3857bac6455f83`

### IFC4X3

A leitura local do IFC retornou schema **IFC4X3** e 1.298 produtos:

| Tipo | Quantidade | O que serve como base |
|---|---:|---|
| `IfcLightFixture` | 299 | Luminárias com potência, fp, quantidade de lâmpadas, circuito/quadro/pavimento e token de comando nos Psets do exportador |
| `IfcJunctionBox` | 320 | Caixas; 312 têm Pset de ponto/circuito, incluindo tomadas e interruptores |
| `IfcCableCarrierSegment` | 661 | Segmentos de eletroduto, canaleta, calha/suporte, com dimensões e itens associados |
| `IfcElectricDistributionBoard` | 3 | QM1, QD1, QD2; Psets registram tensão, esquema, fases, alimentação textual e proteção |
| Outros produtos | 15 | `IfcBuildingElementProxy`, `IfcFlowMeter`, fittings e estrutura espacial |

**Pontos/cargas e circuitos:** encontrei os Psets do exportador (potência/fp/fluxo), `Pset_ElectricalDeviceCommon-Ponto1` e `Circuito`. Os Psets incluem potência, fp, requisito de aterramento, tipo do ponto e campos `Circuito_N`, `Quadro_N`, `Pavimento_do_circuito_N` e `Comando_N`. A extração encontrou **44 chaves distintas de circuito/quadro/pavimento/descrição**, **731 campos de associação circuito em Psets** e **611 vínculos únicos elemento→circuito** após deduplicar a mesma caixa/circuito repetida em múltiplos comandos. O documento prévio de consolidação afirma 732 relações; a diferença de uma ocorrência precisa ser reconciliada antes de usar totais como baseline.

O campo `Tipo de ponto` nos Psets registra quantidades de dispositivos (não necessariamente a quantidade de entidades geométricas): 299 lâmpadas, 378 tomadas 2P+T, 53 interruptores simples e 2 interruptores paralelos. O IFC também registra 30 rótulos de comando e suas associações textuais. Na extração semântica, não encontrei um tipo de ponto explícito de interruptor intermediário/four-way; isso não prova que o símbolo não exista no DWG.

**Quadros:** os três boards trazem `3F+N`, fases `R+S+T` e tensão `380/220 V`. Os Psets indicam QM1 como alimentação de QD1 e QM1 como alimentação textual de QD2; os nomes/alimentações precisam ser normalizados e confirmados contra o projeto antes de construir a hierarquia canônica. Proteções e corrente nominal aparecem nos dados suíte de referência/Pset. Os Psets registram um campo `DPS - Quantidade`, mas isso sozinho não descreve a topologia ou os parâmetros necessários para verificar DPS/DR.

**Eletrodutos e cabos:** os 661 `IfcCableCarrierSegment` não têm Pset `Circuito`. Não há no arquivo `IfcDistributionCircuit`, `IfcDistributionSystem` nem relações `IfcRelConnects*`. Logo, não há grafo elétrico semântico circuito→caixa/segmento→condutor para importar diretamente. Há informações aproveitáveis: geometria, comprimento/dimensões e o Pset de itens associados do exportador, que pode listar eletrodutos e cabos por seção/cor e comprimentos estimados em cada segmento. Precisamos validar unidades, significado dos valores, precisão e consistência com geometria; não inferir automaticamente que essas listas identificam corretamente os circuitos que passam por cada trecho.

### DWG e DXF convertido

O DXF roundtrip local contém **110.792 entidades no modelspace** e 244 layers no total. A leitura das entidades em 33 layers elétricas/diagrama encontrou **21.512 entidades**, com conteúdo em layers de lâmpadas, tomadas, interruptores, quadros, caixas, conexões, condutos, fios por função/fase e diagrama unifilar, inclusive barramentos e disjuntores.

Isso é uma base gráfica valiosa para reconhecimento, visualização e comparação. Na inspeção do DXF roundtrip, nenhuma das 21.512 entidades desses layers tinha XDATA; portanto, os elementos do desenho convertido não carregam hoje a ligação persistente direta com GUID IFC nem um modelo elétrico próprio do plugin. A documentação existente registra uma prova separada IFC2PLAN com `OPENAEC_IFC_SOURCE` em geometria 2D projetada; esse mapeamento não deve ser confundido com XDATA elétrico no DXF de roundtrip.

Os layers `DI-*` mostram que o arquivo já contém um unifilar desenhado. Isso pode servir como referência visual e de validação; não significa que exista geração paramétrica do unifilar no plugin.

## Código e testes atuais

- `electric-calculation` é um núcleo Rust puro que calcula **um circuito por chamada JSON**: corrente de projeto, seleção experimental de seção/disjuntor e queda de tensão, sob as limitações declaradas no próprio crate. Não lê entidades CAD, pontos ou topologia.
- `opencad-plugin` não depende de `ocs_plugin_api`, não declara `cdylib` e implementa apenas uma interface mínima de metadados mais uma CLI que desserializa JSON. Portanto, ainda não é carregável como plugin nativo pelo OpenCAD.
- Testes executados: `cargo test --locked` no núcleo de cálculo (**9 passaram**) e no wrapper CLI (**1 passou**).

## Integração OpenCAD: o que confirmei

- O aplicativo instalado informa versão **2026.47.0**.
- Clonei o tag oficial `v2026.47`; o `ocs_plugin_api` desse tag define `API_VERSION = 28` e `API_VERSION_MIN_SUPPORTED = 3`. A documentação do HostApi descreve leitura de documento, consulta/paginação de entidades, seleção, criação/atualização, XDATA/XRecords, undo, entradas interativas e notificações; o API também encaminha deltas do documento a plugins que os assinam.[1][2]
- Compilei com sucesso o template oficial `plugin-template-v2` contra esse checkout/API (`cargo build --manifest-path docs/plugin-template-v2/Cargo.toml`). Isso comprova que o contrato e as dependências podem compilar nesta máquina. **Não** comprova que o plugin elétrico atual instala, carrega, grava dados ou funciona no OpenCAD; esse teste em host continua pendente.
- A arquitetura oficial separa host, plugin e motor de domínio; o plugin é um `cdylib` carregado fora do processo, e o motor deve poder funcionar sem dependência CAD. O contrato recomenda persistência de dados de domínio associada às entidades em XDATA para round-trip DWG/DXF.[1][2]
- O release v2026.47 documenta as mudanças de API 24–27; para o valor exato do contrato usado aqui, considerei o `manifest.rs` do tag clonado, que declara major 28. A auditoria não depende de funcionalidades posteriores ao tag.[3]

## Diagnóstico: aproveitar versus construir

| Área | Aproveitável agora | Lacuna a construir/verificar |
|---|---|---|
| Pontos/cargas | IFC já tem potência/fp/tipo/terra para muitos pontos; DXF tem geometria/layers | Importador robusto, esquema canônico, identificadores persistentes e edição sincronizada CAD↔modelo |
| Circuitos | Labels de circuito, quadro, pavimento e alguns comandos do exportador | Entidades de circuito normalizadas; validar inconsistências/duplicatas e possibilitar reatribuição |
| Comandos | Tokens de comando e tipos de interruptor simples/paralelo em Psets | Relações explícitas switch→retorno→luminárias e validação de three-way/four-way |
| Quadros/proteções | 3 quadros, tensão/fases/alimentações e dados textuais de proteções | Hierarquia validada, circuitos alimentadores, fases por saída, regras/propriedades DR/DPS e barramentos |
| Condutos/fios | 661 geometrias, dimensões e listas de materiais/cabos em Psets | Topologia conectada e relações por trecho; condutores efetivamente atravessando cada segmento; ocupação verificável |
| Quantitativos | Listas de itens do exportador e comprimentos candidatos | Medição reproduzível por percurso e função/fase, com unidades e critérios de perdas declarados |
| Unifilar | Layers e entidades do unifilar existente no DXF | Modelo gerador paramétrico, atualização e rastreio do diagrama ao circuito/quadros |
| Atualização | API do host anuncia mudanças e fornece handles/registros | Grafo de dependências, invalidação seletiva, estados stale e recálculo testado |
| Integração | SDK/contrato instalado e template compila | Adaptar crate atual a `cdylib`, adicionar manifesto/comandos/UI e provar salvar/reabrir em OpenCAD |

## Modelo de dados recomendado

Usar um **modelo elétrico canônico independente do OpenCAD**, com adaptadores IFC/DWG e adaptador do plugin. O handle CAD e o `GlobalId` IFC são referências externas, não identidade primária dos objetos do domínio.

- **Projeto:** unidades, tensão(s), frequência, sistema de aterramento, fases, padrão de cores, premissas/fontes normativas e versão do esquema.
- **Entidades elétricas:** `Board`, `Circuit`, `Load/Point`, `Switch`, `Junction`, `ConduitSegment`, `Conductor`, `ProtectiveDevice`, `Busbar`.
- **Grafo explícito:** nós representam terminais/caixas/pontos; arestas representam segmentos físicos. Associação ponto→circuito é separada de caminho circuito→segmentos. Condutores e funções (fase, neutro, PE, retorno, viajante) pertencem à rota por trecho; assim o mesmo eletroduto suporta combinações variadas de circuitos/fios.
- **Vínculo CAD:** UUID estável do objeto do plugin, handle do desenho, GUID IFC quando disponível, tipo/camada, estado de importação e procedência. Persistir referências/dados compactos em XDATA por entidade; usar registro de desenho versionado apenas para configuração/índice de projeto, sem tornar uma base externa opaca a única fonte de verdade.
- **Cálculos:** cada resultado guarda hash/versão de entradas, premissas, método/edição/fonte e estado (`válido`, `desatualizado`, `incompleto`, `bloqueado`). Mudança de dado deve invalidar dependências antes de qualquer relatório/diagrama afirmar que está atualizado.

## Próxima prova vertical recomendada

Antes de expandir as regras de cálculo, transformar o wrapper em um plugin nativo mínimo e provar o caminho completo em um desenho cópia do caso de referência:

1. compilar e carregar um `cdylib` no OpenCAD 2026.47;
2. selecionar uma entidade elétrica e identificar/guardar um UUID de domínio mais o vínculo ao handle;
3. gravar um registro XDATA versionado, salvar, fechar/reabrir o DWG e ler o vínculo de volta;
4. editar um atributo/circuito por comando do plugin e verificar undo e evento de alteração;
5. rodar no Circuito 2 (iluminação QD2, 32 pontos/luminárias conforme os dados consolidados) uma prova de importação→modelo canônico→relatório, comparando os valores com a referência aprovada;
6. preservar todos os arquivos originais; fazer qualquer anotação ou teste numa cópia derivada.

**Critério para seguir:** o vínculo sobrevive ao round-trip sem perder GUID/identidade; o modelo separa dados importados de dados inferidos/manualizados; comandos de alteração resultam em invalidação previsível. Só depois disso iniciar o motor de topologia por trechos e rastreamento de condutores.

## Limitações e pendências da auditoria

- O protótipo elétrico foi carregado e testado no OpenCAD Studio 2026.49 em perfil isolado, com documentos derivados; a prova de runtime e a limitação de leitura de painel estão em [`runtime-plugin-opencad.md`](runtime-plugin-opencad.md). A carga no perfil real depende de aprovação no Plugin Manager.
- O DXF não foi usado para inferir automaticamente conectividade geométrica entre 21.512 entidades. Proximidade/interseção gráfica não é suficiente para declarar conexão elétrica.
- A hierarquia de quadros e alguns totais têm divergências documentais; precisam ser reconciliados com o responsável pelo projeto.
- A matriz normativa continua aberta quanto a edição, acesso/licença e revisão independente. Os números do núcleo de cálculo atual permanecem experimentais.

## Benchmark funcional externo — ARGOPOWER

**Escopo:** inspiração de fluxo e padrões de interação, não proposta de copiar código, comandos, identidade visual ou propriedade intelectual. As capacidades listadas abaixo são as que o site/changelog do fornecedor afirma; não foram testadas por nós. O próprio site informa que o produto está em desenvolvimento/Beta e que cálculos automáticos exigem supervisão profissional.[4][5]

### Fluxo observado nas descrições públicas

O fluxo de ponta a ponta apresentado pelo ARGOPOWER organiza o trabalho em: distribuir luminárias e vincular interruptores/comandos; criar circuitos e atribuí-los aos pontos pelo gerenciador; traçar eletrodutos; processar dimensionamento e passagem de fios; gerar unifilar, multifilar, vista de quadro e prancha.[4] Isso valida a direção de produto que já definimos para nosso plugin — a unidade de trabalho é o projeto conectado, não um comando isolado de cálculo.

### Padrões úteis para o nosso desenho

| Padrão publicado | Adaptação ao plugin OpenCAD | Critério nosso |
|---|---|---|
| Gerenciador central de projeto/circuitos com atribuição aos pontos | Painel de circuitos/quadros ligado a uma seleção do desenho | Atribuição visível, auditável e editável; mudanças identificam o conjunto afetado |
| Vincular comando entre interruptor(es) e luminárias, com suporte publicado a interruptor intermediário | Modelo de comando explícito com terminais/retornos/viajantes; representar three-way/four-way como topologia, não só etiqueta | Mostrar elementos e condutores do caminho e validar combinações; nunca inferir só pelo texto do símbolo |
| Condutos “conectados de verdade”, processamento de fios e atualização quando o projeto muda | Grafo de nós/trechos; traçado e passagem são resultados derivados, persistidos com estado e algoritmo | Atualização delta: alteração invalida os resultados dependentes e o projeto informa quando falta dado |
| Processar/verificar antes de emitir dimensionamento e memorial; avisar quando o projeto mudou desde o último processamento | Pipeline explícito `recalcular → revisar avisos → aprovar/publicar`, com hash das entradas | Não gerar quadro/unifilar como “atual” se os cálculos estiverem stale ou incompletos |
| Verificações de erro e rótulos legíveis por trecho | Painel de achados clicáveis, zoom/highlight de entidades e organização de etiquetas | Cada aviso aponta para entidades, premissa, regra e ação de correção; não mascarar conflitos |
| Entregáveis derivados do mesmo modelo: unifilar, multifilar, quadro de cargas e vista do quadro | Geradores separados que consomem modelo/cálculos canônicos | Revisão de consistência: diagrama, circuitos e quadro de cargas reconciliam exatamente |
| Importação/exportação IFC e modelo 3D no mesmo fluxo | Manter IFC como adapter de intercâmbio; preservar GlobalId e identidade interna; desenhar/validar dados no DWG | Round-trip testado, unidades/unmapped properties reportadas, sem tratar geometria importada como topologia inferida |
| Changelog frequente e alegação de ampla suíte de testes | Registrar migrações do modelo, notas por versão e testes de regressão focados em relações/alterações | Cada bug corrigido ganha fixture/prova reproduzível; números de testes só após executar a suíte real |

O changelog público apresenta exemplos concretos de maturação do modelo: dois circuitos por ponto com potência por circuito, novas regras de dimensionamento/fatores de correção e seção do terra, aviso de projeto alterado após o último processamento, separação de circuito terminal versus queda acumulada, e correção de casos de fio/retorno em comandos paralelos.[5] Para nós, isso reforça que o modelo deve representar relações e proveniência explicitamente e ter fixtures de regressão para os casos de comando e recálculo.

A página BIM do fornecedor descreve importar IFC arquitetônico, posicionar a instalação em 3D e exportar o projeto elétrico em IFC com circuitos como sistemas.[6] No nosso caso, como já existe o IFC e o DXF de referência, a prioridade é um adapter que preserve/relacione identidades e produza relatório das lacunas — não assumir que a importação trará as relações de eletroduto/circuito que faltam no IFC.

### O que não assumir/copy

- “133 comandos”, “0,7% de desequilíbrio”, desempenho de milhares de trechos, conformidade normativa e “+1.500 testes” são afirmações públicas do fornecedor, não medições independentes nossas.[4]
- O número de comandos não é métrica de ergonomia para nós; priorizar poucos fluxos profundos que automatizam o modelo e oferecem undo/explicação.
- Steiner Tree aparece na comparação pública como abordagem de fiação automática.[4] Não copiar o rótulo nem escolher algoritmo antes de formular o problema de roteamento (obstáculos, caixas, custo, restrições por circuito, curvas, condutores compartilhados) e comparar soluções com casos de referência.
- O fornecedor informa que o software está em Beta/em desenvolvimento e alerta para supervisão de engenheiro.[4][5] Não usar a publicidade como evidência de que os cálculos estão normativamente corretos.
- As alegações públicas de preços/comparação com concorrentes não são necessárias ao nosso projeto e não foram incluídas como fatos de mercado.

## Fontes externas — benchmark ARGOPOWER

[4] https://argopower.com.br
[5] https://argopower.com.br/changelog
[6] https://argopower.com.br/projeto-eletrico-bim
[7] https://argopower.com.br/quem-somos

## Fonts externas — API OpenCAD

As afirmações sobre o contrato, arquitetura do plugin, persistência e API foram verificadas nas fontes oficiais referenciadas abaixo. Os quantitativos do IFC/DWG e resultados de testes desta auditoria foram obtidos diretamente dos arquivos/código locais, não dessas páginas.

## Sources

[1] https://github.com/HakanSeven12/OpenCADStudio/blob/v2026.47/docs/plugin-architecture.md
[2] https://github.com/HakanSeven12/OpenCADStudio/blob/v2026.47/crates/ocs_plugin_api/README.md
[3] https://github.com/HakanSeven12/OpenCADStudio/releases/tag/v2026.47
[4] https://argopower.com.br
[5] https://argopower.com.br/changelog
[6] https://argopower.com.br/projeto-eletrico-bim
[7] https://argopower.com.br/quem-somos
