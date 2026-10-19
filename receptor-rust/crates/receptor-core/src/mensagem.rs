//! A mensagem recebida e a extração da frase do conteúdo bruto.

/// Como a frase foi obtida.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    /// Texto legível (texto puro ou valor extraído de JSON).
    Frase,
    /// Conteúdo não reconhecido, mostrado como veio para inspeção manual.
    Bruto,
}

impl Tipo {
    pub fn rotulo(self) -> &'static str {
        match self {
            Tipo::Frase => "frase",
            Tipo::Bruto => "bruto",
        }
    }
}

/// Uma mensagem capturada da rede.
#[derive(Clone, Debug)]
pub struct Mensagem {
    pub ip_origem: String,
    pub origem: String, // ip:porta
    pub texto: String,
    pub tipo: Tipo,
    pub horario: String,
}

const CHAVES: [&str; 5] = ["frase", "mensagem", "message", "texto", "text"];

/// Extrai a frase. Texto puro vira [`Tipo::Frase`]; JSON com chave conhecida no
/// nível de cima tem o valor extraído (escapes como `\u00ea` já decodificados);
/// o resto é devolvido bruto ([`Tipo::Bruto`]) — nada é descartado.
pub fn extrair(bruto: &str) -> (String, Tipo) {
    let t = bruto.trim();
    if t.starts_with('{') {
        if let Some(v) = valor_conhecido(t) {
            return (v, Tipo::Frase);
        }
        return (t.to_string(), Tipo::Bruto);
    }
    (t.to_string(), Tipo::Frase)
}

/// Valor string da primeira chave conhecida de um objeto JSON válido.
fn valor_conhecido(payload: &str) -> Option<String> {
    let serde_json::Value::Object(objeto) = serde_json::from_str(payload).ok()? else {
        return None;
    };
    CHAVES
        .iter()
        .find_map(|chave| objeto.get(*chave)?.as_str().map(str::to_string))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn texto_puro_vira_frase() {
        let (t, tipo) = extrair("Seu patrimonio merece protecao");
        assert_eq!(t, "Seu patrimonio merece protecao");
        assert_eq!(tipo, Tipo::Frase);
    }

    #[test]
    fn json_conhecido_extrai_valor() {
        let (t, tipo) = extrair(r#"{"frase":"Hoje o ceu esta bonito"}"#);
        assert_eq!(t, "Hoje o ceu esta bonito");
        assert_eq!(tipo, Tipo::Frase);
    }

    #[test]
    fn json_desconhecido_vira_bruto() {
        let (_t, tipo) = extrair(r#"{"x":"y"}"#);
        assert_eq!(tipo, Tipo::Bruto);
    }

    #[test]
    fn valor_com_aspas_escapadas() {
        let (t, _) = extrair(r#"{"frase":"diz \"oi\" pra todos"}"#);
        assert_eq!(t, r#"diz "oi" pra todos"#);
    }

    #[test]
    fn json_com_escape_unicode_e_decodificado() {
        // `json.dumps` do Python gera assim por padrão (ensure_ascii).
        let (t, tipo) = extrair(r#"{"frase":"voc\u00ea est\u00e1 aqui \ud83d\ude00"}"#);
        assert_eq!(t, "você está aqui 😀");
        assert_eq!(tipo, Tipo::Frase);
    }

    #[test]
    fn json_invalido_ou_chave_aninhada_vira_bruto() {
        for payload in [
            r#"{"frase": sem aspas}"#,
            r#"{"frase":"nunca fecha"#,
            r#"{"x":{"frase":"aninhado"}}"#,
            r#"{"frase":42}"#,
        ] {
            let (t, tipo) = extrair(payload);
            assert_eq!(tipo, Tipo::Bruto, "{payload}");
            assert_eq!(t, payload);
        }
    }
}
