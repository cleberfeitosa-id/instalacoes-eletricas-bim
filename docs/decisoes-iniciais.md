# Decision Log — Instalações Elétricas BIM

## Direção arquitetural (definida em 2026-12-06)

**Plataforma:** OpenCAD Studio (Rust, ocs_io, ocs_api) — escolhido como plataforma de CAD e autoria 2D/3D, não mais como candidato. Todo o desenvolvimento será em cima da sua arquitetura de plugin, API de automação e ecossistema.

**Referência funcional:** QiBuilder (AltoQi) — as funcionalidades-alvo do MVP espelham o fluxo de trabalho do QiBuilder: lançamento de pontos elétricos, associação a circuitos, dimensionamento de condutores/proteção conforme NBR 5410, e geração de pranchas/diagramas. Não se trata de clonar, mas de atingir o mesmo patamar funcional para o contexto brasileiro.

**Consequências:**
- A pilha de autoring CAD é OpenCAD (DWG nativo, IFC via ocs_io/ifc_plan, plugin SDK).
- O IFC exportado pelo QiBuilder (AltoQi_Builder psets) é o formato de intercâmbio de referência — ler, interpretar e reproduzir esses psets.
- O núcleo de cálculos elétricos (dimensionamento, queda de tensão, proteção) é independente do CAD, mas integrado via plugin.
- Nenhuma outra plataforma CAD (AutoCAD, BricsCAD, QGIS) será considerada como alternativa de autoring.

## Princípios

- Começar por um MVP restrito a instalações elétricas prediais de baixa tensão.
- OpenCAD Studio é a plataforma de autoring; plugin, leitura do caso IFC/DWG e persistência já foram validados e seguem como base.
- Núcleo elétrico e cálculos devem ser independentes de CAD/viewer.
- That Open/web-ifc será testado como adapter/leitor/escritor IFC somente após definir a necessidade; Fragments não será tratado como fonte de verdade semântica do projeto.
- Documentos IFC/DWG originais ficam fora do Git por padrão até autorização expressa e análise de licenciamento/privacidade.
- Toda afirmação de conformidade normativa precisa indicar norma/edição/escopo, premissas e teste de referência; o protótipo não substitui revisão e responsabilidade técnica.

## Pendências que bloqueiam o desenho do MVP

1. Receber IFC e DWG correspondentes, com autorização de uso.
2. Confirmar tipologia/uso, tensão/fases e o escopo da instalação.
3. Escolher 3–5 circuitos de referência e indicar resultados/premissas conferidos.
4. Confirmar acesso legítimo às normas e ao padrão de fornecimento da Enel Ceará (ET nº 124 v2/2019) aplicáveis.
5. Identificar quem revisará os cálculos e sob qual processo de responsabilidade técnica.

## Evidências iniciais

- Foi testada a release OpenCAD Studio v2026.48 em macOS arm64. A API de automação permitiu criar uma entidade `Point` com layer, atribuir XDATA, salvar DWG, reabrir em outro processo e ler de volta handle/layer/XDATA. Isso valida apenas persistência CAD básica, não plugin de elétrica nem importação IFC.
- O IFC comunitário temporário Duplex IFC2X3 foi lido via `web-ifc`. Possui amostra de elementos elétricos e propriedades, mas não representa necessariamente projeto brasileiro, circuito NBR 5410 nem o caso do usuário. Não é referência de cálculo.

## Evidências do caso de referência (JN24_BLO_PB_ELE_IL&TO)

### IFC (JN24_BLO_PB_ELE_IL&TO_Realista-IFC4X3.ifc)
- **SHA256**: `ac82737361095cb768c53614b69ea4e7bd9ba06d33a64aa9cf3857bac6455f83`
- **Schema**: IFC4X3 (header declara IFC4X3_ADD2) — 1.298 IfcProduct
- **Exportador**: IfcOpenShell 0.8.6-alpha260421 / Bonsai 0.8.6-alpha260421-e4f5c63
- **Pavimentos**: 2 (Térreo, Superior)
- **Quadros elétricos**: 3 (QM1 — medição 380/220V 125A, QD1 — Térreo 30 pólos 120A, QD2 — Superior 24 pólos 70A)
- **Circuitos**: 44 rótulos únicos — 25 no QD1 (Térreo), 19 no QD2 (Superior). Iluminação (8 circuitos, 1-4 em cada pavimento), TUG's (17 no QD1 numerados 5-25, 11 no QD2 numerados 5-19), emergência (QD1:25, QD2:19)
- **732 relações elemento→circuito** (via Pset `Circuito`, propriedades `Circuito_N` + `Quadro_N` + `Pavimento_do_circuito_N`; elementos podem pertencer a até 2 circuitos via `Circuito_1` e `Circuito_2`)
- **611 elementos com Pset Circuito**: 312 IfcJunctionBox + 299 IfcLightFixture
- **299 IfcFlowTerminal** (todos IfcLightFixture, sem IfcElectricAppliance/IfcFlowMeter elétrico)
- **661 IfcCableCarrierSegment** (eletrodutos/bandejas) — sem Pset Circuito, apenas geometria
- **3 IfcElectricDistributionBoard**: QM1, QD1, QD2
- **NÃO existem** IfcDistributionSystem, IfcDistributionCircuit ou IfcEnergyConversionDevice
- **Psets principais**: `Circuito` (circuito/quadro/pavimento/comando), `Identificação_Elemento` (aplicação/classe/descrição), `AltoQi_Builder` (dimensões/indicação/posição), `AltoQi_Builder-Ponto1` (potência/fp/fluxo), `Pset_ElectricalDeviceCommon-Ponto1` (HasProtectiveEarth, NominalCurrent), `Pset_LightFixtureTypeCommon`/`-Ponto1`

### DXF roundtrip (JN24_BLO_PB_ELE_IL&TO-roundtrip.dxf)
- **Origem**: DWG AutoCAD 2018/2019/2020, exportado por OpenCAD Studio 2026.48
- **SHA256 (original DWG)**: `decfbcbf824f14643b6848e0873df560fc5bc5348139fe7ce9a6816b024f2fd4`
- **Versão DXF**: AC1032 (AutoCAD 2018)
- **244 layers** — destaque: EL-Lâmpada, EL-Quadro de distribuição, QUADROS ELÉTRICOS, EL-Condutos (Alta/Baixa/Direta/Média/Piso/Teto), EL-Fios (Fase 1/2/3, Neutro, Retorno, Terra), EL-Interruptor, EL-Tomadas, EL-Caixa, EL-Conexões, EL-Textos conduto/fios, CABO, ELETRODUTO/S, DI-Barramento, DI-Disjuntor, DI-Fios, IFC-Luminária-Contorno, IFC-Caixa de passagem-Contorno
- **110.792 entities** no modelspace: LINE (71.337), LWPOLYLINE (14.910), ARC (13.068), MTEXT (5.672), CIRCLE (4.980), SPLINE (493), HATCH (190), ELLIPSE (120), TEXT (12), DIMENSION (7), INSERT (3)
- **226 blocos nomeados**: maioria de referências estruturais/arquitetônicas do IFC exportado

### Prova IFC2PLAN (Rust/ocs_io)
- Probe Rust em `/Users/xuxi/.hermes/cache/scratch/ifc-plan-probe/` — chama `ocs_io::ifc_plan::load_model()` e `ocs_io::ifc_plan::entities()` diretamente
- **Compilou e rodou com sucesso** (após corrigir: `objc2-foundation` faltante em `ocs_io/Cargo.toml`, `serde_json` faltante no probe, `.records` → `.records()`)
- Gerou 72.319 linhas 2D por pavimento (storey-0.json e storey-1.json, idênticos pois ambos com elevation 0.0 → mesmo plano de corte 1.2m)
- **96.9%** das linhas são de entidades elétricas:
  - IFCJUNCTIONBOX: 50.634 linhas (312 entidades únicas)
  - IFCCABLECARRIERSEGMENT: 21.243 linhas
  - IFCELECTRICDISTRIBUTIONBOARD: 12 linhas
  - IFCFLOWMETER: 12 linhas
  - IFCBUILDINGELEMENTPROXY: 1.080 linhas (não elétrico)
- **IfcLightFixture NÃO são projetados** — luminárias não têm geometria sólida 3D no IFC (representação simbólica/ponto), então `ifc_plan::entities()` não as intersecciona com o plano de corte
- **353 GlobalIds únicos** mapeados na projeção 2D
- XDATA `OPENAEC_IFC_SOURCE` preserva a tripla completa: `step_id|IFCTYPE|GlobalId` — ponte direta entre geometria 2D e entidade IFC original

### Limite identificado
Para circuitos de iluminação (IfcLightFixture), a projeção 2D via IFC2PLAN não captura as luminárias — será necessário extrair coordenadas do Placement 3D (IfcLocalPlacement/IfcAxis2Placement3D) diretamente do IFC, ou usar o DXF como fonte 2D (layers EL-Lâmpada, EL-Fios, etc.).
