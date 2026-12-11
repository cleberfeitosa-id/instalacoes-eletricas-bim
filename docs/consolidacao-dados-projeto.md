# Relatório de consolidação — Solicitações de dados do projeto

**Data:** 2026-12-06  
**Gerado por:** consolidação das respostas das 4 tasks-filha  
**Direção arquitetural:** OpenCAD Studio + suíte comercial de referência funcional (commit `3becd71`)

---

## 1. Dados do projeto (t_04ae08ac)

| Item | Situação | Fonte |
|---|---|---|
| **Tipologia/uso** | ✅ RESIDENCIAL | IFC IfcProject #154785 |
| **Revisão atual** | ⬜ Pendente — não consta no IFC | Responsável deve informar |
| **Software exportador** | ✅ Suíte de referência 2025 + Bonsai 0.8.6 + IfcOpenShell 0.8.6 | IFC IfcApplication |
| **Schema IFC** | ✅ IFC4X3 (IFC4X3_ADD2) | Header |
| **SHA-256 IFC** | `ac827373...6455f83` | Verificado |

📄 `docs/solicitacao-dados-projeto.md`

---

## 2. Unidades, pavimentos e circuitos candidatos (t_6fbc1f2e)

| Item | Situação |
|---|---|
| **Pavimentos** | ✅ 2 (Térreo, Superior) — confirmado IFC |
| **Unidades** | ⬜ A confirmar (salas comerciais) |
| **Circuito candidato 1** | ✅ **Circuito 2** — Iluminação, QD2, salas 103/104, 32×2×18W LED, fp 0,92 |
| **Circuito candidato 2–5** | ⬜ Pendentes — Cleber deve informar |

📄 `docs/resposta-circuitos-candidatos.md`

---

## 3. Normas e padrão da concessionária (t_b178af0c)

| Item | Situação |
|---|---|
| **ABNT NBR 5410:2004** | ✅ Identificada, cópia local verificada (hash `b3dc5383`) |
| **Município/UF** | ✅ Juazeiro do Norte/CE (confirmado pelo responsável) |
| **Concessionária** | ✅ Enel Ceará (confirmado pelo responsável) |
| **Padrão de fornecimento** | ✅ Enel CE — ET nº 124 v2/2019 (220/380V, 60Hz, até 75kW BT aéreo) |
| **Demais normas** | ⬜ A confirmar |

📄 `docs/solicitacao-normas-concessionaria.md`

---

## 4. Acesso normativo e revisor (t_a7a0d997)

| Item | Situação |
|---|---|
| **NBR 5410 cópia local** | ✅ Hash SHA-256 verificado |
| **Licença/autorização NBR 5410** | ⬜ A confirmar pelo responsável |
| **Revisor técnico** | ⬜ Usuário `desktop` declarou "Eu serei o revisor" — falta nome, habilitação e escopo formal |

📄 `docs/solicitacao-acesso-revisao.md`

---

## Pendências que bloqueiam o MVP

### 🔴 Bloqueante (depende de Cleber)

1. **Circuito 2–5:** fornecer mais 2–4 circuitos candidatos com dados e resultados conferidos
2. **Revisão do projeto:** confirmar número da revisão atual do IFC/DWG
3. **Localização e concessionária:** Juazeiro do Norte/CE, Enel Ceará (confirmado). Padrão de fornecimento: ET nº 124 v2/2019 registrado na matriz normativa
4. **Revisor:** confirmar nome, habilitação (CREA) e escopo de responsabilidade técnica

### 🟡 Pré-requisitos para implementação

- [ ] Cópia autorizada/licenciada da NBR 5410:2004 (a atual pode não ter licença para reprodução de critérios)
- [ ] Definição do processo de responsabilidade técnica para validação dos cálculos

---

## Dados já disponíveis para começar

- ✅ Arquivos IFC e DWG do caso de referência (JN24_BLO_PB_ELE_IL&TO)
- ✅ Plataforma de autoria definida: OpenCAD Studio. O histórico registra provas de API de automação, IFC2PLAN e persistência CAD; o ambiente atual identificado é OpenCAD 2026.47.0. O template oficial de plugin compila contra `ocs_plugin_api`, mas o plugin elétrico ainda não foi carregado/testado no host. Ver `docs/levantamento-tecnico-plugin.md`.
- ✅ Direção arquitetural definida: OpenCAD + suíte comercial de referência
- ✅ NBR 5410:2004 identificada (cópia local)
- ✅ 3 quadros elétricos (QM1, QD1, QD2), 380/220 V, esquema 3F+N
- ✅ 44 chaves distintas de circuito por quadro/pavimento/descrição
- ⚠️ Associações elemento→circuito: auditoria encontrou 731 campos / 611 vínculos únicos; registros prévios citam 732, diferença pendente de reconciliação
- ✅ 1 circuito candidato com dados conferidos (Circuito 2 — Iluminação)
- ✅ Revisor indicado (desktop; qualificação/escopo formal ainda pendentes)

---

## Recomendação atual

O próximo passo é a prova vertical documentada em `docs/levantamento-tecnico-plugin.md`: converter o wrapper CLI em um `cdylib` mínimo e verificar no OpenCAD 2026.47 carregamento, seleção de entidade e persistência/round-trip de um identificador elétrico em XDATA numa cópia do DWG. Depois, testar a importação de um circuito-piloto para o modelo canônico. Isso verifica a integração antes de ampliar cálculos; não declare conformidade até revisar os critérios normativos e comparar com referência técnica independente.
