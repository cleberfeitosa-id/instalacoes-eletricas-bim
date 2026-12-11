# Decision Log — Instalações Elétricas BIM

## Direção arquitetural (definida em 2026-12-06)

**Plataforma:** OpenCAD Studio (Rust, ocs_io, ocs_api) — escolhido como plataforma de CAD e autoria 2D/3D, não mais como candidato. Todo o desenvolvimento será em cima da sua arquitetura de plugin, API de automação e ecossistema.

**Referência funcional:** suíte comercial brasileira de projeto de instalações (sem menção de marca neste repositório; referência interna registrada no cofre) — as funcionalidades-alvo do MVP espelham esse fluxo de trabalho: lançamento de pontos elétricos, associação a circuitos, dimensionamento de condutores/proteção conforme NBR 5410, e geração de pranchas/diagramas. Não se trata de clonar, mas de atingir o mesmo patamar funcional para o contexto brasileiro.

**Consequências:**
- A pilha de autoring CAD é OpenCAD (DWG nativo, IFC via ocs_io/ifc_plan, plugin SDK).
- O IFC do projeto de referência (com os Psets do exportador) é o formato de intercâmbio de referência — ler, interpretar e reproduzir o esquema de dados observado nele.
- O núcleo de cálculos elétricos (dimensionamento, queda de tensão, proteção) é independente do CAD, mas integrado via plugin.
- Nenhuma outra plataforma CAD (AutoCAD, BricsCAD, QGIS) será considerada como alternativa de autoring.

## Princípios

- Começar por um MVP restrito a instalações elétricas prediais de baixa tensão.
- OpenCAD Studio é a plataforma de autoria escolhida. Auditoria atual: o aplicativo instalado é 2026.47.0; o contrato oficial `ocs_plugin_api` dessa geração foi identificado e o template compila, mas o plugin elétrico ainda não foi carregado/testado em runtime. Provas históricas de automação/persistência CAD não equivalem a integração elétrica nativa.
- Núcleo elétrico e cálculos devem ser independentes de CAD/viewer.
- That Open/web-ifc será testado como adapter/leitor/escritor IFC somente após definir a necessidade; Fragments não será tratado como fonte de verdade semântica do projeto.
- Documentos IFC/DWG originais ficam fora do Git por padrão até autorização expressa e análise de licenciamento/privacidade.
- Toda afirmação de conformidade normativa precisa indicar norma/edição/escopo, premissas e teste de referência; o protótipo não substitui revisão e responsabilidade técnica.

## Pendências para uso técnico e evolução

1. Confirmar autorização expressa/licença para usar os IFC/DWG como referência técnica e para publicar derivados.
2. Confirmar revisão vigente e conciliar tipologia declarada com o uso institucional do edifício.
3. Confirmar edição normativa aplicável, acesso legítimo ao texto e requisitos atuais da concessionária.
4. Formalizar revisor independente, qualificação e escopo de revisão dos cálculos.
5. Implementar e testar o plugin nativo com round-trip XDATA no OpenCAD; converter os Psets/importações em modelo canônico revisável antes de derivar topologia ou quantitativos.

## Evidências iniciais

- O inventário IFC/DWG do caso de referência foi extraído; a leitura dos Psets IFC, do DXF e o limite de ausência de topologia estão atualizados em `docs/levantamento-tecnico-plugin.md`.
- Foi registrada anteriormente uma prova de persistência CAD básica no OpenCAD 2026.48 e uma prova IFC2PLAN. A auditoria atual encontrou OpenCAD 2026.47.0 instalado; nem a prova histórica nem a compilação do template comprovam o carregamento do plugin elétrico ou seu round-trip de dados no host.
- O IFC foi lido via IfcOpenShell para esta auditoria. Ele contém amostra rica de propriedades do exportador de referência, mas não modela explicitamente a topologia de circuitos/condutos; não é uma referência completa de cálculo.

## Evidências do caso de referência (JN24_BLO_PB_ELE_IL&TO)

### IFC (JN24_BLO_PB_ELE_IL&TO_Realista-IFC4X3.ifc)
- **SHA256**: `ac82737361095cb768c53614b69ea4e7bd9ba06d33a64aa9cf3857bac6455f83`
- **Schema**: IFC4X3 (header declara IFC4X3_ADD2) — 1.298 IfcProduct
- **Exportador**: IfcOpenShell 0.8.6-alpha260421 / Bonsai 0.8.6-alpha260421-e4f5c63
- **Pavimentos**: 2 (Térreo, Superior)
- **Quadros elétricos**: 3 (QM1 — medição 380/220V 125A, QD1 — Térreo 30 pólos 120A, QD2 — Superior 24 pólos 70A)
- **Circuitos:** 44 chaves distintas por quadro/pavimento/descrição, conforme parser local.
- **Associações elemento→circuito:** auditoria local encontrou 731 campos de circuito nos Psets (`Circuito_N`) e 611 vínculos únicos elemento/circuito após deduplicação. Relatórios prévios registram 732 ocorrências; reconciliar essa diferença antes de usar o total como baseline.
- **611 elementos com Pset Circuito**: 312 IfcJunctionBox + 299 IfcLightFixture
- **299 IfcFlowTerminal** (todos IfcLightFixture, sem IfcElectricAppliance/IfcFlowMeter elétrico)
- **661 IfcCableCarrierSegment** (eletrodutos/bandejas) — sem Pset Circuito, apenas geometria
- **3 IfcElectricDistributionBoard**: QM1, QD1, QD2
- **NÃO existem** IfcDistributionSystem, IfcDistributionCircuit ou IfcEnergyConversionDevice
- **Psets principais**: `Circuito` (circuito/quadro/pavimento/comando), `Identificação_Elemento` (aplicação/classe/descrição), Psets do exportador de referência (dimensões/indicação/posição; potência/fp/fluxo), `Pset_ElectricalDeviceCommon-Ponto1` (HasProtectiveEarth, NominalCurrent), `Pset_LightFixtureTypeCommon`/`-Ponto1`. Os nomes literais dos Psets do exportador estão no inventário interno (cofre).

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
