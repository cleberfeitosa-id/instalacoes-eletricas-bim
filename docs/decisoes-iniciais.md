# Decision Log — Instalações Elétricas BIM

## Princípios

- Começar por um MVP restrito a instalações elétricas prediais de baixa tensão.
- OpenCAD Studio é candidato para CAD e authoring 2D; validar plugin, leitura do caso IFC/DWG e persistência antes de fixar a arquitetura.
- Núcleo elétrico e cálculos devem ser independentes de CAD/viewer.
- That Open/web-ifc será testado como adapter/leitor/escritor IFC somente após definir a necessidade; Fragments não será tratado como fonte de verdade semântica do projeto.
- Documentos IFC/DWG originais ficam fora do Git por padrão até autorização expressa e análise de licenciamento/privacidade.
- Toda afirmação de conformidade normativa precisa indicar norma/edição/escopo, premissas e teste de referência; o protótipo não substitui revisão e responsabilidade técnica.

## Pendências que bloqueiam o desenho do MVP

1. Receber IFC e DWG correspondentes, com autorização de uso.
2. Confirmar tipologia/uso, tensão/fases e o escopo da instalação.
3. Escolher 3–5 circuitos de referência e indicar resultados/premissas conferidos.
4. Confirmar acesso legítimo às normas e às exigências da concessionária aplicáveis.
5. Identificar quem revisará os cálculos e sob qual processo de responsabilidade técnica.

## Evidências iniciais

- Foi testada a release OpenCAD Studio v2026.48 em macOS arm64. A API de automação permitiu criar uma entidade `Point` com layer, atribuir XDATA, salvar DWG, reabrir em outro processo e ler de volta handle/layer/XDATA. Isso valida apenas persistência CAD básica, não plugin de elétrica nem importação IFC.
- O IFC comunitário temporário Duplex IFC2X3 foi lido via `web-ifc`. Possui amostra de elementos elétricos e propriedades, mas não representa necessariamente projeto brasileiro, circuito NBR 5410 nem o caso do usuário. Não é referência de cálculo.
- IFC e DWG do projeto piloto do usuário ainda não foram fornecidos. Não iniciar cálculos de produção até obtê-los e confirmar autorização.
