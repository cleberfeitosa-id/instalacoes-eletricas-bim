# Benchmark de fluxo — ARGOPOWER

**Objetivo:** usar um produto público como referência de workflow para o plugin elétrico OpenCAD. Isto é análise funcional, não avaliação técnica nem recomendação de adoção do ARGOPOWER.

## Limite da evidência

As páginas do fornecedor descrevem os recursos abaixo; não os testei diretamente. O próprio site identifica o produto como Beta/em desenvolvimento e diz que os cálculos/dimensionamentos automáticos são sugestões que exigem supervisão de engenheiro.[1][2] Portanto, recursos anunciados, cifras de desempenho, desequilíbrio e quantidade de testes não são fatos verificados por esta análise.

## Fluxo que vale estudar

O workflow mostrado nas páginas públicas é vertical: distribuir pontos e luminárias; vincular interruptores/comandos; criar quadros e circuitos e atribuir pontos; traçar condutos; processar dimensionamento e fiação; gerar unifilar/multifilar, vista de quadro, quadro de cargas e prancha.[1] O changelog dá mais detalhe: a descrição pública menciona interruptor intermediário, dois circuitos por ponto com potência por circuito, verificações para comandos paralelos, cálculo de queda de tensão, dimensionamento de condutor de proteção, aviso quando a entrada mudou após o último processamento e atualizações para fatores de correção.[2]

A página BIM descreve importar IFC da arquitetura, lançar a instalação sobre ela, visualizar o conjunto em 3D e exportar o projeto elétrico em IFC; o fornecedor diz que os circuitos são exportados como sistemas IFC.[3] Isso é pertinente ao nosso caso, mas ainda precisamos testar como os Psets do exportador e os GlobalIds do nosso IFC/DWG se mapeiam para o modelo elétrico canônico.

## Padrões a adaptar, não copiar

| Padrão | Adaptação para OpenCAD | Critério de qualidade nosso |
|---|---|---|
| Gerenciador de circuitos com atribuição de pontos | Painel de circuitos/quadros vinculado à seleção e aos objetos do desenho | Relações são editáveis e auditáveis; uma mudança revela tudo que depende dela |
| Comandos de iluminação vinculados a luminárias | Modelo explícito de interruptores, terminais, retornos e viajantes, incluindo intermediários | Mostrar o caminho elétrico; não tratar letras/rótulos como conexão suficiente |
| Condutos conectados e fiação calculada | Grafo persistente de nós e trechos; fiação derivada da topologia | Cada trecho informa os condutores/circuitos considerados; conflito ou desconexão vira aviso localizado |
| Processar e verificar após mudanças | Pipeline com revisão das pendências e estado `desatualizado` | Nenhum quadro/diagrama é apresentado como atual com dependências pendentes |
| Diagrama, quadro de cargas, vista de quadro e prancha gerados do projeto | Geradores diferentes consumidores do mesmo modelo/cálculo | Os documentos reconciliam e apontam de volta aos objetos de origem |
| Importação/exportação IFC | Adapter que mantém ids externos/proveniência e reporta propriedades não mapeadas | Round-trip verificável; geometria, metadados e topologia permanecem conceitos separados |
| Changelog/testes de regressão | Fixtures versionadas de IFC, comandos, rotas e alterações | Bug reproduzível vira caso de regressão; quantidade de testes só é divulgada após execução |

A comparação pública menciona Steiner Tree para fiação automática.[1] Não adotaremos um algoritmo por causa dessa alegação: primeiro especificaremos obstáculos, caixas/derivações, custos, restrições de circuitos, condutores compartilhados e critérios de desempate; depois compararemos alternativas com desenhos-piloto.

## Cuidados

- “133 comandos”, “0,7% de desequilíbrio”, “+1.500 testes”, velocidade e conformidade são declarações do fornecedor, não resultados independentes nossos.[1]
- Mais comandos não significa automaticamente melhor uso. Devemos priorizar operações de alto valor com previews, undo, mensagens claras e verificações contextualizadas.
- A divulgação de Beta e supervisão profissional reforça o princípio do projeto: cálculo sugerido não vira aprovação normativa; registrar fonte/edição, premissas e revisão independente.[1][2]
- Não copiar implementação, nomes, interface visual, textos, símbolos proprietários ou material protegido. Reutilizar apenas princípios de fluxo e critérios de engenharia concebidos independentemente.

## Como isso informa o primeiro slice

O primeiro incremento deve fazer um ciclo vertical pequeno, não tentar “133 comandos”: plugin nativo carrega no OpenCAD; identifica a entidade selecionada; associa um UUID do domínio; grava e lê um XDATA versionado após salvar/reabrir uma cópia do DWG. Em seguida, um fluxo-piloto associa alguns pontos/cargas a um circuito e registra a proveniência da importação. Só depois entram rota por trecho, cálculo de condutores e documentos derivados.

## Sources

[1] https://argopower.com.br
[2] https://argopower.com.br/changelog
[3] https://argopower.com.br/projeto-eletrico-bim
