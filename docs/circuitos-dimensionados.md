# Circuitos dimensionados

Resultados gerados pelo binário `electric-calculation` em modo release, usando os arquivos de entrada em `src/plugins/electric-calculation/examples/`.

## Dados e resultados

| Circuito | Quadro | Tipo | Sistema | Potência (W) | Tensão (V) | Comprimento (m) | Ib (A) | Seção adotada (mm²) | Iz corrigida (A) | Disjuntor (A) | Queda (V) | Queda (%) | Coordenação |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 3 | QD1 | TUG | Monofásico | 5.000 | 220 | 40 | 23,923 | 6,0 | 28,7 | 25 | 6,061 | 2,755 | Atende |
| 4 | QD1 | Iluminação | Monofásico | 3.500 | 220 | 35 | 17,292 | 4,0 | 25,6 | 20 | 5,750 | 2,614 | Atende |
| 5 | QD2 | Equipamento | Trifásico | 7.000 | 380 | 50 | 11,817 | 2,5 | 19,2 | 16 | 7,778 | 2,047 | Atende |

## Premissas comuns

- Condutor: cobre.
- Instalação: eletroduto embutido.
- Isolação: PVC.
- Método: B1.
- Temperatura ambiente: 30 °C.
- Limite de queda de tensão adotado pelo binário: 4%.
- Os fatores de agrupamento usados foram 0,70 para três circuitos (Circuito 3) e 0,80 para dois circuitos (Circuitos 4 e 5).

## Arquivos de saída

- `src/plugins/electric-calculation/examples/circuito3-tug-qd1-resultado.json`
- `src/plugins/electric-calculation/examples/circuito4-ilum-qd1-resultado.json`
- `src/plugins/electric-calculation/examples/circuito5-equip-qd2-resultado.json`

Todos os resultados possuem `coordenacao.atende = true`. Os valores de `Ib`, queda de tensão e demais campos foram preservados nos JSONs completos gerados pela execução.
