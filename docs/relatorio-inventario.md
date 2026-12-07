# Relatório Técnico: Inventário e Verificação de Arquivos IFC e DWG

## 1. Arquivo IFC (`JN24_BLO_PB_ELE_IL&TO_Realista-IFC4X3.ifc`)

### Propriedades Principais
- **Versão**: IFC4 (esquema `IFC4X3_ADD2`).
- **Software de origem**: IfcOpenShell 0.8.6-alpha260421 e Bonsai 0.8.6-alpha260421-e4f5c63.
- **Data de criação**: 22/05/2026, 12:46:19 (UTC-3).
- **Precisão geométrica**: `1.0E-05`.
- **Número de objetos**: 154.820 entidades.

### Verificação de Unidades
- **Contexto geométrico**: `Body` (representação 3D).
- **Unidades**: Referenciadas em `IFCUNITASSIGNMENT`, mas não extraídas diretamente (requer análise mais detalhada).

---

## 2. Arquivo DWG (`JN24_BLO_PB_ELE_IL&TO.dwg`)

### Propriedades Principais
- **Versão**: AutoCAD 2018/2019/2020.
- **Tamanho**: 5.9 MB.

### Observações
- Não foi possível extrair metadados automaticamente (como unidades ou número de objetos) devido à falta de ferramentas específicas (`dwgread` ou `ODA File Converter` não estão instaladas).
- Recomenda-se verificação manual em software CAD (AutoCAD, BricsCAD, etc.).

---

## 3. Próximos Passos

### Prova de Abertura
- **IFC**: Arquivo aberto com sucesso e propriedades extraídas.
- **DWG**: Requer verificação manual em software CAD.

### Round-Trip (Exportar/Reimportar)
- **IFC**: Sugere-se exportar para STEP e reimportar para verificar perdas.
- **DWG**: Não aplicável sem ferramentas especializadas.

### Limitações
- **DWG**: Sem ferramentas disponíveis, a análise detalhada depende de intervenção manual.

---

**Data do relatório**: 07/12/2026
