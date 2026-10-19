//! Formas de exibir o payload original, usadas por qualquer interface.

use crate::mensagem::neutralizar;

/// Hexdump clássico: deslocamento, bytes em hex e a coluna ASCII (bytes fora
/// do ASCII imprimível viram `.`). `por_linha` é quantos bytes cada linha mostra.
///
/// ```
/// let linhas = receptor_core::formato::hexdump(b"oi\n", 8);
/// assert_eq!(linhas, ["0000  6f 69 0a                 oi."]);
/// ```
pub fn hexdump(bytes: &[u8], por_linha: usize) -> Vec<String> {
    let por_linha = por_linha.max(1);
    bytes
        .chunks(por_linha)
        .enumerate()
        .map(|(i, pedaco)| {
            let hex: Vec<String> = pedaco.iter().map(|b| format!("{b:02x}")).collect();
            let ascii: String = pedaco
                .iter()
                .map(|&b| {
                    if b.is_ascii_graphic() || b == b' ' {
                        b as char
                    } else {
                        '.'
                    }
                })
                .collect();
            format!(
                "{:04x}  {:<largura$}  {ascii}",
                i * por_linha,
                hex.join(" "),
                largura = por_linha * 3 - 1
            )
        })
        .collect()
}

/// O payload como JSON indentado, se for JSON válido. Cada linha sai
/// neutralizada (controles e invisíveis à vista), como no resto da interface.
pub fn json_formatado(payload: &[u8]) -> Option<Vec<String>> {
    let valor: serde_json::Value = serde_json::from_slice(payload).ok()?;
    let texto = serde_json::to_string_pretty(&valor).ok()?;
    Some(texto.lines().map(neutralizar).collect())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn hexdump_quebra_linhas_e_alinha_a_coluna_ascii() {
        let linhas = hexdump(b"0123456789", 8);
        assert_eq!(
            linhas,
            [
                "0000  30 31 32 33 34 35 36 37  01234567",
                "0008  38 39                    89",
            ]
        );
    }

    #[test]
    fn hexdump_mostra_ponto_para_bytes_nao_imprimiveis() {
        assert_eq!(hexdump(&[0x1b, 0xff, b'A'], 4), ["0000  1b ff 41     ..A"]);
        assert!(hexdump(b"", 16).is_empty());
    }

    #[test]
    fn json_formatado_indenta_e_neutraliza() {
        let linhas = json_formatado(br#"{"frase":"oi\u200b","n":1}"#).expect("é JSON");
        assert_eq!(
            linhas,
            ["{", r#"  "frase": "oi\u{200b}","#, r#"  "n": 1"#, "}"]
        );
        assert!(json_formatado(b"texto puro").is_none());
    }
}
