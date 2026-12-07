# Instalações Elétricas BIM

Projeto aberto para apoiar modelagem, documentação e verificação de instalações elétricas prediais no Brasil. O escopo normativo e funcional será definido a partir do caso de referência e das normas/acessos legítimos disponíveis; não presumir conformidade automática nem equivalência ao QiBuilder.

## Estrutura de trabalho

- `references/originals/`: cópias de referência IFC/DWG, preservadas sem edição. Dados reais devem ser compartilhados somente com autorização.
- `references/processed/`: cópias derivadas para testes, conversões e relatórios de interoperabilidade.
- `docs/`: decisões, requisitos, matriz normativa e resultados das provas técnicas.
- `src/`: implementação, após fechar as provas de viabilidade e o modelo de dados.

## Primeiro marco

Receber o IFC e DWG de referência do **mesmo edifício/projeto**, identificar versão/schema/unidades e avaliar o que é preservado no fluxo CAD/BIM. Depois do recorte, escolher os primeiros circuitos para o MVP e os critérios normativos que podem ser implementados e testados.

## Normas e responsabilidade técnica

NBR 5410 é uma candidata central para baixa tensão, mas a lista aplicável depende do tipo de instalação, sistemas incluídos e padrão da concessionária. Só transcrever/implementar critérios a partir de fontes obtidas legitimamente; registrar edição, cláusula/referência, premissa e teste. Cálculos e saídas permanecem experimentais até revisão independente por profissional habilitado.
