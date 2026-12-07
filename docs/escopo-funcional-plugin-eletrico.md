# Escopo funcional alvo — plugin de instalações elétricas

**Status:** definição de produto e roteiro; não representa funcionalidades já entregues nem declaração de conformidade normativa.

## Objetivo

Permitir projetar e revisar uma instalação elétrica predial dentro do fluxo CAD/BIM, mantendo vínculos consistentes entre elementos desenhados, cargas, comandos, circuitos, condutores, eletrodutos, quadros e proteções. O plugin deve automatizar cálculos, rastrear alterações, apontar pendências no desenho e gerar documentação e quantitativos reproduzíveis.

O plugin não deve exigir que o projetista replique manualmente a mesma informação em vários lugares. O modelo elétrico associado ao desenho será a fonte dos dados; tabelas, verificações, diagramas e relatórios serão derivados desse modelo.

## Entidades que precisam existir no modelo

- **Projeto:** tensão(s), frequência, fases, sistema de aterramento, padrão de cores, premissas, edição normativa e concessionária aplicável.
- **Ponto/carga:** identificador e vínculo com a entidade CAD/BIM; tipo; potência/corrente, tensão, fator de potência e demais dados necessários; ambiente; circuito; fase(s); e estado da informação (informada, importada, calculada ou pendente).
- **Comando:** interruptores, luminárias/cargas comandadas e relações de acionamento, incluindo paralelo (three-way), intermediário (four-way) e combinações com múltiplos pontos de comando.
- **Circuito:** quadro de origem, tensão/sistema, fases, cargas associadas, condutores por função e seção, percurso, método de instalação, fatores aplicáveis e proteção.
- **Trecho de infraestrutura:** segmento de eletroduto ou outro caminho, geometria/comprimento, diâmetro ou dimensão útil e lista explícita dos condutores/circuitos que o percorrem.
- **Quadro:** hierarquia pai/filho, alimentação, barramentos, circuitos de saída, fases, proteções e dados de montagem.
- **Proteção e conexão:** disjuntores/fusíveis, DR, DPS, aterramento e respectivas relações elétricas, critérios e parâmetros de verificação.

Cada elemento importado ou criado deve manter identificador persistente e vínculo com o objeto de origem. Valores calculados devem registrar as entradas, premissas e referência de critério utilizadas, para que uma alteração ou revisão possa invalidá-los e recalculá-los.

## Capacidades funcionais necessárias

### 1. Lançamento e conectividade

- Definir tensão e sistema elétrico do projeto e permitir tensões compatíveis por quadro/circuito/ponto.
- Inserir e editar pontos com potência e demais dados elétricos; associá-los a circuitos e quadros.
- Associar interruptores a lâmpadas e outras cargas, representando corretamente interruptores simples, paralelos (three-way) e intermediários (four-way), retornos e viajantes.
- Representar conexões, caixas, derivações e continuidade elétrica, sem deduzir conectividade apenas por proximidade gráfica.
- Importar, criar, selecionar e revisar esses dados com vínculo estável aos elementos CAD/BIM.

### 2. Circuitos, condutores e infraestrutura

- Definir combinações de condutores por circuito e por trecho: fase(s), neutro, proteção/terra, retorno(s) e viajantes, com seções e tipos adequados.
- Permitir que eletrodutos compartilhados carreguem diferentes circuitos e que a combinação de condutores varie trecho a trecho.
- Rastrear os condutores necessários ao longo dos percursos a partir da topologia e dos comandos.
- Verificar ocupação de cada trecho de eletroduto pelos condutores efetivamente presentes, além de fatores de agrupamento e outros critérios aplicáveis.
- Levantar comprimentos e quantidades de condutores por função, seção, circuito e trecho, distinguindo comprimento geométrico medido de reservas/perdas adicionadas como critério de orçamento.
- Sinalizar percurso desconectado, condutor ausente, informação insuficiente, incompatibilidade ou trecho excedido; não completar silenciosamente dados desconhecidos.

### 3. Quadros, fases e proteções

- Modelar hierarquia de alimentação, quadro geral e quadros subordinados, incluindo circuitos alimentadores.
- Identificar fases e permitir atribuição automática sugerida e ajuste manual; apresentar cargas e desequilíbrio por fase com as premissas adotadas.
- Dimensionar e verificar condutores e proteções com critérios rastreáveis, incluindo os dados necessários de corrente, capacidade, queda de tensão e condições de falha.
- Apoiar seleção e coordenação de disjuntores/fusíveis, DR e DPS de acordo com o escopo normativo validado e os dados disponíveis do sistema.
- Dimensionar barramentos de fase, neutro e proteção conforme corrente, configuração do quadro e critérios aplicáveis; não usar apenas a soma nominal das saídas como regra implícita.
- Aplicar cores de condutores como convenção explícita e configurável conforme norma/padrão aprovado para o projeto, sem confundir cor gráfica com função elétrica.

### 4. Atualização e documentação

- Propagar alterações de potência, tensão, circuito, percurso, condutores ou quadro para os resultados dependentes.
- Marcar cálculos e pranchas como desatualizados até a recomputação; mostrar o que mudou e quais verificações foram afetadas.
- Gerar e atualizar diagramas unifilares, quadros de cargas, identificação de circuitos, listas de materiais e relatórios de verificações a partir do mesmo modelo.
- Permitir rastrear cada resultado até os elementos do desenho, entradas, premissas, versão do cálculo e referência normativa.

## Roteiro de entrega e dependências

1. **Fundação do modelo:** esquema de dados, identificadores persistentes, unidades, relações, estados de validade e adaptador para o CAD/BIM. Validar importação/edição/exportação com o caso IFC/DWG de referência.
2. **Pontos, cargas e comandos:** inserir e editar pontos; potência/tensão; circuitos e quadros; associações de comandos simples, paralelos e intermediários. O modelo deve permitir validar conectividade sem depender de rótulos desenhados.
3. **Topologia de circuitos e condutores:** percursos por segmentos, listas de condutores em cada trecho, geração de retornos/viajantes e quantitativos por função. Inclui verificação de continuidade e dados faltantes.
4. **Dimensionamento de circuitos e eletrodutos:** cálculo de condutores e proteções de circuitos; fatores de agrupamento por trecho; ocupação e dimensionamento de eletrodutos; queda de tensão; relatório com entradas e critérios rastreáveis.
5. **Quadros e distribuição:** hierarquia de quadros/alimentadores, fases, balanceamento, proteções incluindo DR/DPS e dimensionamento de barramentos. Cada sugestão automática deve admitir revisão e registrar decisões manuais.
6. **Documentação e atualização:** unifilares, quadros e listas; propagação de alterações e invalidação/recalculo dos resultados dependentes; revisão visual no desenho.
7. **Validação para uso real:** comparar com projetos e cálculos de referência revisados independentemente; cobrir casos-limite e regressão; revisar fontes, edição e licença das normas; só então definir o nível de uso profissional permitido.

As etapas podem ser entregues incrementalmente, mas nenhuma deve tornar descartável o modelo de dados anterior. O primeiro circuito-piloto é uma prova vertical da arquitetura, não um limite definitivo do produto.

## Critérios de aceitação transversais

- Alterar um dado de origem invalida todos os resultados dependentes e não altera silenciosamente resultados não relacionados.
- O projetista consegue navegar do aviso/resultado até o elemento e trecho correspondentes no desenho.
- Cada trecho de eletroduto mostra quais condutores e circuitos foram considerados na ocupação e no agrupamento.
- Quantitativos podem ser reconciliados com os percursos e identificam claramente o que é medido e o que é acréscimo estimado.
- Regras não implementadas, dados ausentes ou fontes normativas não verificadas aparecem como pendências; não são apresentados como aprovação.
- Cálculos possuem testes automatizados com casos de referência e revisão independente antes de serem tratados como aptos para projeto executivo.
- A interface CAD é um adaptador sobre um núcleo de modelo/cálculo testável; indisponibilidade ou mudança do SDK não deve misturar regras elétricas à camada de desenho.

## Estado atual conhecido

O núcleo `electric-calculation` recebe dados de **um circuito** e produz cálculo experimental de corrente, seção, queda de tensão e uma recomendação básica de disjuntor dentro das limitações declaradas no próprio módulo. O `opencad-plugin` ainda é um esqueleto/CLI JSON; não está conectado à interação do OpenCAD Studio. Pontos e circuitos inventariados nos arquivos IFC/DWG são evidência dos arquivos de referência, não prova de que as funções acima estejam disponíveis no plugin.

O `ocs_plugin_api` do OpenCAD está identificado e o template oficial compila na versão instalada 2026.47.0; a integração em runtime do plugin elétrico ainda precisa ser carregada e validada no host. Preservar o núcleo elétrico independente do CAD e testar o modelo por fixtures/importações reproduzíveis.

## Governança técnica e normativa

Cada critério implementado precisa registrar fonte legítima, edição, seção/tabela de referência, premissas, limites de aplicação e casos de teste. A matriz normativa do projeto continua sendo a referência para confirmar os documentos aplicáveis e suas versões. Não declarar conformidade automática com a NBR 5410, com padrão de concessionária ou com qualquer outra norma sem revisão técnica e validação independente.
