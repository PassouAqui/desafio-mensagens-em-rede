//! Horário local a partir do relógio do sistema, sem dependências externas.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Horário ISO (ex.: `2026-10-18T14:03:07-03:00`) com o offset informado.
pub fn horario_iso(offset_horas: i64) -> String {
    formatar(agora(), offset_horas, false)
}

/// Como [`horario_iso`], mas com milissegundos (ex.: `2026-10-18T14:03:07.123-03:00`).
/// Usado em cada mensagem recebida: o intervalo entre pacotes também pode
/// carregar informação.
pub fn horario_iso_ms(offset_horas: i64) -> String {
    formatar(agora(), offset_horas, true)
}

fn agora() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn formatar(instante: Duration, offset_horas: i64, com_ms: bool) -> String {
    let secs = instante.as_secs() as i64 + offset_horas * 3600;
    let dias = secs.div_euclid(86400);
    let seg = secs.rem_euclid(86400);
    let (hh, mm, ss) = (seg / 3600, (seg % 3600) / 60, seg % 60);
    let (y, m, d) = civil(dias);
    let sinal = if offset_horas >= 0 { '+' } else { '-' };
    let ms = if com_ms {
        format!(".{:03}", instante.subsec_millis())
    } else {
        String::new()
    };
    format!(
        "{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}{ms}{sinal}{:02}:00",
        offset_horas.abs()
    )
}

/// Data civil (ano, mês, dia) a partir de dias desde 1970-01-01 (Howard Hinnant).
pub fn civil(dias: i64) -> (i64, u32, u32) {
    let z = dias + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let ano = if m <= 2 { y + 1 } else { y };
    (ano, m, d)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn datas_marco() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20370), (2025, 10, 9)); // epoch 1760000000
    }

    #[test]
    fn formata_com_e_sem_milissegundos() {
        let instante = Duration::from_millis(1_760_000_000_042);
        assert_eq!(formatar(instante, -3, false), "2025-10-09T05:53:20-03:00");
        assert_eq!(
            formatar(instante, -3, true),
            "2025-10-09T05:53:20.042-03:00"
        );
    }
}
