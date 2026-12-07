# electric-opencad-plugin

Esqueleto do plugin OpenCAD Studio para o cálculo elétrico. Como o SDK
`ocs_api` ainda não está publicado como crate externa, a integração inicial é
disponibilizada como uma CLI que recebe e devolve JSON.

## Build e testes

```sh
cd src/plugins/opencad-plugin
cargo build
cargo test
```

## Uso

Com um arquivo de entrada:

```sh
electric-opencad-plugin --input circuito.json
```

Ou via stdin:

```sh
cat circuito.json | electric-opencad-plugin
```

Também é possível executar pelo Cargo:

```sh
cargo run -- --input circuito.json
cat circuito.json | cargo run
```

O JSON é desserializado como `electric_calculation::CalculationInput`,
processado por `electric_calculation::calculate` e impresso como um
`CalculationReport` formatado. Um exemplo de entrada está em
`../electric-calculation/examples/circuito3-tug-qd1.json`.

O módulo `opencad_plugin` contém o trait `Plugin` mínimo (`name`, `version` e
`commands`) e uma implementação inicial `OpenCadPlugin`. Ele poderá ser
substituído ou adaptado quando o SDK oficial estiver disponível.
