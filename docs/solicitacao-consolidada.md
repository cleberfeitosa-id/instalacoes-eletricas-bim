# Solicitação de dados complementares — consolidação

**Tarefa:** t_6c73f413  
**Data:** 2026-12-07 00:00 (-03)

---

## O que foi extraído diretamente dos arquivos

| Item | Resultado | Fonte |
|---|---|---|
| **Tipologia/uso declarada** | RESIDENCIAL | IfcProject no IFC elétrico (`JN24_BLO_PB_ELE_IL&TO_Realista-IFC4X3.ifc`) |
| **Software exportador (elétrico)** | Suíte de referência 2025 / Bonsai 0.8.6 / IfcOpenShell 0.8.6 | IfcApplication no cabeçalho IFC |
| **Software exportador (arquitetônico)** | Autodesk Revit 2026 (PTB) / ODA SDAI 25.12 | IFC arquitetônico (`JN25_BLOCO_O_RVT_ARQ_041125.ifc`) |
| **Pavimentos elétricos** | 2 (Térreo, Superior) | IfcBuildingStorey no IFC elétrico |
| **Pavimentos arquitetônicos** | 7 níveis (Calçada, Térreo, Forro, P. Superior, Forro Superior, Laje Final, Reservatório) | IfcBuildingStorey no IFC arquitetônico |
| **Quadros elétricos** | QM1 (125A, 380/220V), QD1 (30 pólos, 120A), QD2 (24 pólos, 70A) | IFC elétrico |
| **Circuitos totais** | 44 (25 QD1, 19 QD2) | IFC elétrico |
| **Circuito candidato 1 (de 3–5)** | Circuito 2 — Iluminação, salas 103/104, QD2, 32×2×18W LED, fp 0,92 | Resposta de Cleber (eng. responsável) |
| **NBR 5410** | 2004 (2ª ed.), Errata 1/2008 | Cópia local `/Users/xuxi/Downloads/NBR-5410.pdf` (SHA-256 b3dc5383) |
| **Revisor indicado** | `desktop` | Comentário no Kanban |
| **Município/UF** | Juazeiro do Norte, Ceará | Endereço no IFC arquitetônico Revit |
| **Concessionária** | ENEL Distribuição Ceará | Geolocalização por município/UF |
| **Tensão nominal** | 380/220V, trifásico | QM1 no IFC elétrico |
| **Processo** | 23507.004949/2023-88 | IfcProject no IFC arquitetônico |
| **Fase do projeto** | ANTEPROJETO | IfcProject no IFC arquitetônico |
| **Responsável modelo (arq)** | carlos.magnoJDCLQ | IfcPerson no IFC arquitetônico |
| **Endereço do empreendimento** | Av. Tenente Raimundo Rocha, 163 — Bairro Cidade Universitária, Juazeiro do Norte/CE, CEP 63048-080 | IFC arquitetônico |

---

## O que permanece pendente (com justificativa)

### Requerem ação do responsável

| # | Pendência | Justificativa da indisponibilidade |
|---|---|---|
| P1 | **Número da revisão atual** | O IFC não possui campo de revisão preenchido. A fase declarada é ANTEPROJETO. A data do arquivo (2026-05-22) não pode ser usada como revisão. |
| P2 | **Autorização expressa de uso dos arquivos** | Os arquivos contêm identificação de processo, endereço e responsável. Não há autorização registrada para versionamento ou publicação. |
| P3 | **Origem/licença da cópia da NBR 5410** | O arquivo PDF existe localmente, mas não há comprovação de aquisição legítima ou licença de uso. |
| P4 | **Norma ENEL CE de fornecimento** | A ENEL CE foi identificada, mas o documento vigente (NT-165 ou CNC-OMBR-MAT-18-0125-EDCE) e sua edição precisam ser confirmados. |
| P5 | **Qualificação profissional do revisor** | `desktop` declarou-se revisor, mas não informou nome civil, registro profissional (CREA/CAU), escopo de habilitação ou processo de responsabilidade técnica. |
| P6 | **Demais normas aplicáveis** | Não identificadas nos arquivos. Dependem do escopo técnico final (SPDA, aterramento, incêndio, acessibilidade). |
| P7 | **2–4 circuitos candidatos adicionais** | Recebido 1 de 3–5 (Circuito 2, Iluminação QD2). A obtenção dos demais falhou por erro de API no perfil analistadados (HTTP 400 — provider experientiallabs.ai). |

### Requer reconciliação

| # | Divergência | Descrição |
|---|---|---|
| L2 | **Tipologia: RESIDENCIAL vs. institucional** | O IFC elétrico declara `RESIDENCIAL`, mas o projeto real é o Bloco O do Campus Juazeiro do Norte da UFCA — tipologia institucional/educacional. A discrepância pode alterar fatores de demanda e normas aplicáveis. |

---

## Resumo para o responsável

**Solicitação ao responsável (Cleber/desktop):**

1. Confirmar a **revisão atual** do projeto (a fase atual é ANTEPROJETO).
2. Autorizar **expressamente o uso** dos arquivos IFC/DWG para este projeto de referência técnica.
3. Esclarecer a **divergência de tipologia**: RESIDENCIAL no modelo elétrico ou institucional (UFCA)?
4. Informar a **edição vigente do padrão de fornecimento da ENEL CE** aplicável ao endereço.
5. Confirmar a **licença/origem da NBR 5410** e, se houver, informar outras normas aplicáveis.
6. Fornecer **qualificação profissional** (nome civil, registro CREA/CAU) e aceite formal como revisor.
7. Enviar **2–4 circuitos adicionais** com dados e resultados conferidos, seguindo o modelo do Circuito 2 já enviado.

---

## Documentos produzidos nesta tarefa

- `docs/decisoes-iniciais.md` — atualizado com dados do IFC arquitetônico e novo status de pendências
- `docs/matriz-normativa.md` — corrigida com ENEL CE identificada
- `docs/relatorio-consolidado.md` — relatório completo de 16 itens rastreados
- `docs/solicitacao-consolidada.md` — este documento, consolidação final
