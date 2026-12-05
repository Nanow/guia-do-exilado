//! O processo do motor do PoB2 sozinho: o mesmo laço do `guia-do-exilado --pob`, para os testes do processo e para
//! depurar à mão (`cargo run -p gde-pob --bin gde-pob-motor`, um pedido JSON por linha no stdin).

fn main() {
    std::process::exit(gde_pob::server::run_stdio());
}
