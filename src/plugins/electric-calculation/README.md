# Plugin Rust — cálculo elétrico

MVP de núcleo de cálculo para circuito de iluminação, preparado para ser chamado pelo OpenCAD Studio por JSON. O núcleo (`src/lib.rs`) não depende do Studio; a camada de integração pode converter a mensagem do SDK para `CalculationInput` e serializar `CalculationReport`.

## Build e testes

```sh
cd src/plugins/electric-calculation
cargo build
cargo test
```

## CLI

```sh
cargo run --release -- entrada.json
# ou
cat entrada.json | cargo run --release
```

Exemplo (Circuito 2):

```json
{
  "potencia_w": 1152,
  "fp": 0.92,
  "tensao_v": 220,
  "comprimento_m": 30,
  "condutor_material": "cobre",
  "instalacao_tipo": "eletroduto_embutido",
  "n_condutores_carregados": 2,
  "temperatura_ambiente_c": 30,
  "sistema": "monofasico"
}
```

Para esse caso, o relatório produz `Ib` aproximadamente 5,69 A, seção 1,5 mm², `Iz` 17,5 A, disjuntor de 10 A e queda aproximadamente 1,97% em 30 m. O campo `coordenacao.atende` verifica `Ib ≤ In ≤ Iz`.

## Limites do MVP

A capacidade de condução implementada é a condição de referência fornecida: cobre, isolação PVC, eletroduto embutido, 2 ou 3 condutores carregados e 30 °C, com os valores de seção 1,5 a 25 mm² informados no requisito. Combinações com alumínio, ao ar, bandeja ou outra temperatura são rejeitadas até que as tabelas e fatores de correção correspondentes sejam validados e codificados. A seção mínima de iluminação é 1,5 mm².

O comprimento é tratado como percurso de ida. A queda usa `ρ = 0,019 Ω·mm²/m` a 50 °C e limite de 4% conforme o critério solicitado. Para trifásico, a entrada pode usar `"sistema": "trifasico"`; a queda usa `√3·L·Ib·ρ/(S·V)`, enquanto a corrente usa `P/(√3·V·fp)`.

## Referências e responsabilidade

- ABNT NBR 5410:2004, Seção 6.2.7 (queda de tensão) e Seções 6.2.5/6.2.6 (seleção de condutores e capacidade de condução); tabela 36 para a condição de referência do MVP.
- Enel Ceará, ET nº 124, v2/2019, critérios de fornecimento em 220/380 V, 60 Hz e seção mínima de iluminação.

As fontes locais são `/Users/xuxi/Downloads/NBR-5410.pdf` e `/Users/xuxi/Downloads/CNC-OMBR-MAT-18-0124-EDCE.pdf`. Este software é experimental e não substitui verificação por profissional habilitado nem a confirmação da edição vigente e dos fatores de instalação aplicáveis.

