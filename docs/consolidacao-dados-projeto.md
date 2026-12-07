# Relatório de consolidação — Solicitações de dados do projeto

**Data:** 2026-12-06  
**Gerado por:** consolidação das respostas das 4 tasks-filha  
**Direção arquitetural:** OpenCAD Studio + QiBuilder como referência funcional (commit `3becd71`)

---

## 1. Dados do projeto (t_04ae08ac)

| Item | Situação | Fonte |
|---|---|---|
| **Tipologia/uso** | ✅ RESIDENCIAL | IFC IfcProject #154785 |
| **Revisão atual** | ⬜ Pendente — não consta no IFC | Responsável deve informar |
| **Software exportador** | ✅ AltoQi Builder 2025 + Bonsai 0.8.6 + IfcOpenShell 0.8.6 | IFC IfcApplication |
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
| **Município/UF** | ⬜ Indisponível nos arquivos |
| **Concessionária** | ✅ Enel Ceará (confirmado pelo responsável) |
| **Padrão de fornecimento** | ⬜ Indisponível nos arquivos |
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
3. **Localização e concessionária:** Enel Ceará (confirmado pelo responsável). Pendente o padrão de fornecimento (documento/edição vigente da distribuidora) e o município/UF específico
4. **Revisor:** confirmar nome, habilitação (CREA) e escopo de responsabilidade técnica

### 🟡 Pré-requisitos para implementação

- [ ] Cópia autorizada/licenciada da NBR 5410:2004 (a atual pode não ter licença para reprodução de critérios)
- [ ] Padrão de fornecimento da concessionária (tabela de demandas, limites de proteção, etc.)
- [ ] Definição do processo de responsabilidade técnica para validação dos cálculos

---

## Dados já disponíveis para começar

- ✅ Arquivos IFC e DWG do caso de referência (JN24_BLO_PB_ELE_IL&TO)
- ✅ OpenCAD Studio validado (API de automação, IFC2PLAN, persistência DWG)
- ✅ Direção arquitetural definida: OpenCAD + QiBuilder como referência
- ✅ NBR 5410:2004 identificada (cópia local)
- ✅ 3 quadros elétricos, 44 circuitos, 732 relações elemento→circuito mapeadas
- ✅ 1 circuito candidato com dados conferidos (Circuito 2 — Iluminação)
- ✅ Revisor indicado (desktop)

---

## Recomendação

Com o que já temos, o próximo passo concreto é **iniciar o plugin de cálculo elétrico no OpenCAD Studio**, começando pelo dimensionamento do Circuito 2 (Iluminação, QD2, 32×2×18W LED) contra NBR 5410. Isso não depende dos dados pendentes de localização/concessionária — usa apenas a norma já identificada e as cargas conferidas.

As demais pendências (revisão, concessionária, circuitos adicionais) podem correr em paralelo sem bloquear o início da implementação.
