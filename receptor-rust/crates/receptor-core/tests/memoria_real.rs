//! Valida `memoria_real` em cada sistema contra a ferramenta do próprio sistema
//! (é o número que a pessoa vê no Monitor de Atividade / Gerenciador de
//! Tarefas / Monitor do Sistema). Roda no CI em macOS, Windows e Linux.
//!
//! Um único teste por arquivo: as alocações não se misturam com outros testes.

use std::process::Command;

use receptor_core::recursos::memoria_real;

const MIB: u64 = 1024 * 1024;

/// Aloca e escreve em `mib` MiB (escrever garante que as páginas existam de fato).
fn alocar(mib: u64) -> Vec<u8> {
    let mut v = vec![0u8; (mib * MIB) as usize];
    for i in (0..v.len()).step_by(4096) {
        v[i] = 1;
    }
    v
}

/// O mesmo número medido pela ferramenta do sistema, em bytes.
fn medida_do_sistema(pid: u32) -> Option<u64> {
    if cfg!(target_os = "macos") {
        // "phys_footprint: 41 MB" (a mesma medida do Monitor de Atividade).
        let saida = Command::new("footprint")
            .args(["-p", &pid.to_string()])
            .output()
            .ok()?;
        let texto = String::from_utf8_lossy(&saida.stdout);
        let linha = texto
            .lines()
            .find(|l| l.trim_start().starts_with("phys_footprint:"))?;
        let mut partes = linha.split_whitespace().skip(1);
        let valor: f64 = partes.next()?.parse().ok()?;
        let unidade = match partes.next()? {
            "KB" => 1024.0,
            "MB" => 1024.0 * 1024.0,
            "GB" => 1024.0 * 1024.0 * 1024.0,
            _ => 1.0,
        };
        Some((valor * unidade) as u64)
    } else if cfg!(windows) {
        let saida = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-Process -Id {pid}).PrivateMemorySize64"),
            ])
            .output()
            .ok()?;
        String::from_utf8_lossy(&saida.stdout).trim().parse().ok()
    } else {
        // Linux: a memória não compartilhada nunca passa do RSS do `ps`.
        None
    }
}

fn rss_do_ps(pid: u32) -> Option<u64> {
    let saida = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let kb: u64 = String::from_utf8_lossy(&saida.stdout).trim().parse().ok()?;
    Some(kb * 1024)
}

#[test]
fn memoria_real_bate_com_o_sistema_e_acompanha_alocacoes() {
    let pid = std::process::id();

    let antes = memoria_real(pid).expect("memoria_real do próprio processo");
    assert!(antes > 0);

    // 1. Acompanha uma alocação de 64 MiB (tolerância para o alocador).
    let bloco = alocar(64);
    let durante = memoria_real(pid).expect("memoria_real durante a alocação");
    let delta = durante.saturating_sub(antes);
    assert!(
        (48 * MIB..=96 * MIB).contains(&delta),
        "alocou 64 MiB e a medida subiu {} MiB ({antes} -> {durante})",
        delta / MIB
    );

    // 2. Bate com a ferramenta do sistema (macOS/Windows), com folga para o
    //    instante diferente da leitura e o arredondamento do `footprint`.
    if let Some(sistema) = medida_do_sistema(pid) {
        let diferenca = durante.abs_diff(sistema);
        assert!(
            diferenca <= durante / 5 + 8 * MIB,
            "memoria_real = {} MiB, sistema = {} MiB",
            durante / MIB,
            sistema / MIB
        );
    }

    // 3. Linux: memória não compartilhada fica abaixo do RSS (que conta as
    //    bibliotecas compartilhadas).
    if cfg!(target_os = "linux") {
        let rss = rss_do_ps(pid).expect("rss do ps");
        assert!(durante <= rss, "privada {durante} > RSS {rss}");
    }

    drop(bloco);
    assert!(
        memoria_real(u32::MAX).is_none(),
        "PID inexistente deve dar None"
    );
}
