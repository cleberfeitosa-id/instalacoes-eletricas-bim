# Instalações Elétricas BIM

**[English](README.md)** · Português

Projeto aberto para apoiar modelagem, documentação e verificação de instalações elétricas prediais no Brasil. O escopo funcional alvo está consolidado neste repositório; o escopo normativo e a alegação de conformidade dependem do caso, das normas/acessos legítimos disponíveis e de revisão independente. O fluxo de trabalho mira o patamar das suítes comerciais brasileiras, sem vínculo ou alegação de compatibilidade.

## Estrutura de trabalho

- `references/originals/`: cópias de referência IFC/DWG, preservadas sem edição. Dados reais devem ser compartilhados somente com autorização.
- `references/processed/`: cópias derivadas para testes, conversões e relatórios de interoperabilidade.
- `docs/`: decisões, requisitos, matriz normativa e resultados das provas técnicas.
- `src/`: implementação, após fechar as provas de viabilidade e o modelo de dados.

## Escopo funcional alvo

O objetivo é apoiar o projeto elétrico de ponta a ponta: cadastro de pontos e cargas, associação a circuitos e comandos, roteamento de condutores/eletrodutos, dimensionamento e verificação de quadros/proteções, atualização após alterações e geração de diagramas e quantitativos. O escopo funcional consolidado, suas dependências e critérios de aceitação estão em [`docs/escopo-funcional-plugin-eletrico.md`](docs/escopo-funcional-plugin-eletrico.md). Esse é o alvo do produto, não uma afirmação de que as funções já estejam implementadas.

## Plugin OpenCAD (runtime)

O plugin nativo de projeto elétrico está em [`src/plugins/opencad-plugin/`](src/plugins/opencad-plugin/README.md). Ele já carrega no OpenCAD Studio 2026.49 com painel dockável, circuitos/pontos persistidos no DWG (XRecord + XDATA), quadros com hierarquia, DPS e balanceamento de fases, DR e comutação declarados, trechos de eletroduto compartilhados, cálculo por circuito com seção mínima por tipo, verificação estruturada por regras, etiquetas/unifilar/multifilar gerados do modelo, exportação CSV/Markdown com quantitativos e 16 ferramentas de automação (API v25) que permitem montar o projeto inteiro sem GUI, por IA/MCP/CI. A prova de runtime, os números verificados e a limitação de leitura de painel do host estão em [`docs/runtime-plugin-opencad.md`](docs/runtime-plugin-opencad.md). A instalação no perfil do usuário está feita; a primeira carga exige aprovação no Plugin Manager.

## Primeiro marco

Usar o IFC e DWG de referência do **mesmo edifício/projeto** para validar a ligação entre dados elétricos e entidades CAD/BIM, incluindo versão/schema/unidades e o que sobrevive ao fluxo de importação/exportação. A prova começa pelo modelo de dados e por um circuito-piloto; a arquitetura deve, porém, evoluir para cobrir o escopo completo sem confundir o atual núcleo experimental de cálculo com o plugin integrado final.

O levantamento do IFC/DWG, do código atual e da integração com OpenCAD está em [`docs/levantamento-tecnico-plugin.md`](docs/levantamento-tecnico-plugin.md). O benchmark de fluxo do ARGOPOWER está em [`docs/benchmark-argopower.md`](docs/benchmark-argopower.md); ele distingue recursos anunciados pelo fornecedor de evidências testadas por nós.

NBR 5410 é uma candidata central para baixa tensão, mas a lista aplicável depende do tipo de instalação, sistemas incluídos e padrão da concessionária. Só transcrever/implementar critérios a partir de fontes obtidas legitimamente; registrar edição, cláusula/referência, premissa e teste. Cálculos e saídas permanecem experimentais até revisão independente por profissional habilitado.
