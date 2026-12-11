# Consolidação final — recebimento IFC/DWG e definição do caso piloto

**Tarefa:** t_ee5f19bf
**Data:** 2026-12-07 00:26 (-03)

---

## 1. Arquivos recebidos e armazenados

| Arquivo | SHA-256 | Tamanho |
|---------|---------|---------|
| `JN24_BLO_PB_ELE_IL&TO.dwg` | `decfbcbf824f14643b6848e0873df560fc5bc5348139fe7ce9a6816b024f2fd4` | 6,0 MB |
| `JN24_BLO_PB_ELE_IL&TO_Realista-IFC4X3.ifc` | `ac82737361095cb768c53614b69ea4e7bd9ba06d33a64aa9cf3857bac6455f83` | 11,3 MB |

**Originais em:** `references/originals/` (excluídos do Git via `.gitignore`)

---

## 2. Inventário e provas técnicas

### IFC (JN24_BLO_PB_ELE_IL&TO_Realista-IFC4X3.ifc)
- **Schema:** IFC4X3_ADD2 (1.298 IfcProduct, 154.820 entidades)
- **Exportador:** Suíte de referência 2025 / Bonsai 0.8.6 / IfcOpenShell 0.8.6
- **Pavimentos:** 2 (Térreo, Superior)
- **Quadros:** 3 — QM1 (125A, 380/220V), QD1 (120A, 30 pol.), QD2 (70A, 24 pol.)
- **Circuitos:** 44 chaves distintas por quadro/pavimento/descrição; ver auditoria local
- **Associações elemento→circuito:** 731 campos nos Psets IFC, 611 vínculos únicos após deduplicação; consolidações prévias citam 732, reconciliação pendente
- **Elementos elétricos:** 299 IfcLightFixture, 312 IfcJunctionBox, 661 IfcCableCarrierSegment
- **Psets:** Psets do exportador de referência (nome literal no cofre), Pset_ElectricalDeviceCommon-Ponto1, Pset_LightFixtureTypeCommon
- **Limitação:** sem IfcDistributionSystem/IfcDistributionCircuit explícitos

### DWG / DXF (JN24_BLO_PB_ELE_IL&TO.dwg)
- **Versão:** AutoCAD 2018/2019/2020
- **Roundtrip DXF:** bem-sucedido via OpenCAD Studio 2026.48
- **244 layers** — 35 elétricas identificadas (EL-Lâmpada, EL-Quadro, EL-Condutos, EL-Fios, etc.)
- **110.792 entidades** no modelspace

### Prova IFC2PLAN (Rust/ocs_io)
- **72.319 linhas 2D geradas** por pavimento
- **96,9%** entidades elétricas
- XDATA `OPENAEC_IFC_SOURCE` mapeia cada linha ao GlobalId IFC
- **Limite:** IfcLightFixture não projetada (geometria simbólica, sem sólido 3D)

---

## 3. Circuitos-piloto (4 de 3–5)

| # | Circuito | Quadro | Pavimento | Carga | Tipo | Elementos |
|---|----------|--------|-----------|-------|------|-----------|
| 1 | **Circuito 2** | QD2 | Superior | 32×2×18W LED, fp 0,92 | Iluminação | salas 103/104 |
| 2 | **Circuito 3** | QD1 | Pav. 2 | 5 kW (fp 0,95) | TUG | 8 |
| 3 | **Circuito 4** | QD1 | Pav. 3 | 3,5 kW (fp 0,92) | Iluminação | 12 |
| 4 | **Circuito 5** | QD2 | Pav. 1 | 7 kW (fp 0,90) | Equipamento | 6 |

**Núcleo MVP de cálculo implementado:** `src/plugins/electric-calculation/` — cálculo experimental de circuito de iluminação, originalmente validado com Circuito 2 (QD2). A integração `src/plugins/opencad-plugin/` ainda é CLI/esqueleto, não plugin nativo carregado no OpenCAD.

---

## 4. Matriz normativa

| Norma | Edição | Status | Acesso |
|-------|--------|--------|--------|
| ABNT NBR 5410 | 2004 (2ª ed.) c/ Errata 1/2008 | ✅ Identificada e em análise | Cópia local SHA-256 `b3dc5383` |
| ENEL CE ET-124 | v2, 26/02/2019 | ✅ Identificada | Fornecimento 220/380V, 60Hz, até 75kW BT aéreo |
| Demais (SPDA, aterramento, etc.) | — | ❌ Pendente | Aguardando confirmação do responsável |

---

## 5. Pendências abertas

| # | Pendência | Tipo | Impacto |
|---|-----------|------|---------|
| P1 | Revisão atual (ANTEPROJETO) | Requer resposta | Linha de base |
| P2 | Autorização expressa de uso | Requer resposta | Versionamento dos arquivos |
| P3 | Origem/licença NBR 5410 | Requer resposta | Transcrição de critérios |
| P4 | Padrão ENEL CE (NT-165 ou similar) | Requer resposta | Dimensionamento entrada |
| P5 | Qualificação revisor (`desktop`) | Requer resposta | Responsabilidade técnica |
| P6 | Demais normas aplicáveis | Requer resposta | Escopo normativo |
| L2 | Tipologia: RESIDENCIAL vs. institucional | Requer reconciliação | Fatores de demanda |

**Solicitação ao responsável** pronta em `docs/solicitacao-responsavel.md`, aguardando canal de envio.

---

## 6. Direção arquitetural definida

- **Plataforma:** OpenCAD Studio (Rust, ocs_io, ocs_api) — autoria 2D/3D
- **Referência funcional:** suíte comercial brasileira — fluxo de pontos/circuitos/dimensionamento
- **MVP:** Circuitos de iluminação e TUG conforme NBR 5410 e ENEL CE ET-124

## 7. Documentos produzidos

| Documento | Conteúdo |
|-----------|----------|
| `docs/decisoes-iniciais.md` | Evidências completas do IFC, DXF e IFC2PLAN |
| `docs/matriz-normativa.md` | NBR 5410 + ENEL CE ET-124 |
| `docs/consolidacao-dados-projeto.md` | Dados do projeto consolidados |
| `docs/relatorio-consolidado.md` | 16 itens rastreados (10 coleta, 3 parciais, 3 pendentes) |
| `docs/relatorio-inventario.md` | Inventário IFC e DWG |
| `docs/solicitacao-consolidada.md` | Pendências detalhadas |
| `docs/solicitacao-responsavel.md` | Solicitação formal ao responsável |
| `docs/circuitos-adicionais-extraidos.md` | Circuitos 3, 4, 5 extraídos |
| `src/plugins/electric-calculation/` | Núcleo Rust experimental de cálculo por circuito — não é plugin CAD integrado |
