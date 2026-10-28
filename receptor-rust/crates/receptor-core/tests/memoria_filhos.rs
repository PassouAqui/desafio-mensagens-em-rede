//! Valida a soma da memória dos processos filhos (a "janela" da GUI) nos
//! sistemas onde ela é medida, e que no macOS ela fica de fora (`None`).

use std::process::{Child, Command};
use std::time::Duration;

use receptor_core::recursos::{filhos_medidos, Monitor};

/// Um filho que fica vivo alguns segundos.
fn filho_dorminhoco() -> Child {
    if cfg!(windows) {
        Command::new("powershell")
            .args(["-NoProfile", "-Command", "Start-Sleep -Seconds 10"])
            .spawn()
            .expect("criar processo filho")
    } else {
        Command::new("sleep")
            .arg("10")
            .spawn()
            .expect("criar processo filho")
    }
}

#[test]
fn soma_a_memoria_dos_filhos_onde_o_sistema_permite() {
    let mut monitor = Monitor::com_filhos();
    let mut filho = filho_dorminhoco();
    std::thread::sleep(Duration::from_millis(1500)); // o filho termina de subir

    let uso = monitor.atualizar();
    let _ = filho.kill();
    let _ = filho.wait();

    assert!(uso.mem_processo > 0);
    if filhos_medidos() {
        let filhos = uso.mem_filhos.expect("Windows/Linux medem os filhos");
        assert!(filhos > 0, "o filho existia e deveria ter memória > 0");
    } else {
        assert!(uso.mem_filhos.is_none(), "macOS não mede os filhos");
    }

    // Sem pedir os filhos, eles não são medidos em sistema nenhum.
    assert!(Monitor::novo().atualizar().mem_filhos.is_none());
}
