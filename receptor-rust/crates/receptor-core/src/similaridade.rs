//! Frases parecidas entre origens diferentes: a pista de que dois IPs são do
//! mesmo grupo (o mesmo conjunto de frases saindo de máquinas diferentes).
//!
//! Cada frase vira um vetor TF-IDF das palavras normalizadas (minúsculas, sem
//! acento, sem pontuação) e duas frases são comparadas pelo cosseno:
//!
//! - **ordem das palavras não importa:** o vetor só conta quais palavras há;
//! - **acento e caixa não importam:** "Você" e "voce" viram a mesma palavra;
//! - **palavras comuns pesam pouco:** o IDF dá peso baixo ao que aparece em
//!   muitas frases ("de", "que", "bom dia"), então dois grupos diferentes não
//!   são confundidos só por dividir essas palavras.

use std::collections::HashMap;

/// Similaridade mínima (cosseno, de 0 a 1) para duas frases contarem como a
/// mesma. Uma palavra a mais ou a menos numa frase de 8 ainda passa; frases
/// que só dividem uma ou duas palavras, não.
pub const LIMIAR: f32 = 0.8;

/// Quantas frases de cada conjunto entram na comparação. Um grupo manda de 10
/// a 20 frases; o limite protege contra uma inundação de frases diferentes.
pub const MAX_FRASES: usize = 64;

/// Palavras da frase, normalizadas: minúsculas, sem acento, sem pontuação e
/// sem as marcas de caracteres invisíveis (`\u{200b}`, `\x1b`), para que
/// "B\u{200b}anco" e "Banco" virem a mesma palavra. Palavras de uma letra
/// ("a", "o", "e") ficam de fora.
pub fn palavras(texto: &str) -> Vec<String> {
    let mut saida = Vec::new();
    let mut atual = String::new();
    let mut fechar = |atual: &mut String| {
        if atual.chars().count() > 1 {
            saida.push(std::mem::take(atual));
        } else {
            atual.clear();
        }
    };
    for c in sem_marcas(texto) {
        for minuscula in c.to_lowercase() {
            let c = sem_acento(minuscula);
            if c.is_alphanumeric() {
                atual.push(c);
            } else {
                fechar(&mut atual);
            }
        }
    }
    fechar(&mut atual);
    saida
}

/// Tira as marcas que [`crate::mensagem::neutralizar`] põe no lugar de
/// controles e invisíveis (`\x1b`, `\u{200b}`); `\n`, `\r` e `\t` viram espaço.
fn sem_marcas(texto: &str) -> Vec<char> {
    let chars: Vec<char> = texto.chars().collect();
    let mut saida = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            match chars.get(i + 1) {
                Some('n' | 'r' | 't') => {
                    saida.push(' ');
                    i += 2;
                    continue;
                }
                Some('x')
                    if chars
                        .get(i + 2..i + 4)
                        .is_some_and(|h| h.iter().all(char::is_ascii_hexdigit)) =>
                {
                    i += 4;
                    continue;
                }
                Some('u') if chars.get(i + 2) == Some(&'{') => {
                    if let Some(fim) = chars[i + 3..].iter().position(|&c| c == '}') {
                        i += 3 + fim + 1;
                        continue;
                    }
                }
                _ => {}
            }
        }
        saida.push(chars[i]);
        i += 1;
    }
    saida
}

/// A letra sem acento (só as do português e vizinhas; o resto passa igual).
fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// Um par de frases parecidas: a posição de cada uma no seu conjunto.
#[derive(Clone, Debug, PartialEq)]
pub struct Par {
    pub frase_a: usize,
    pub frase_b: usize,
    /// Cosseno entre as duas frases, de [`LIMIAR`] a 1.
    pub similaridade: f32,
}

/// Dois conjuntos (ex.: as frases de dois IPs) que têm frases parecidas.
#[derive(Clone, Debug, PartialEq)]
pub struct Semelhanca {
    /// Posição dos conjuntos na lista comparada (`a < b`).
    pub a: usize,
    pub b: usize,
    /// Cada frase de `a` com a frase mais parecida de `b`, da mais parecida
    /// para a menos. Uma frase de `b` aparece no máximo uma vez.
    pub pares: Vec<Par>,
}

/// Vetor esparso: (palavra, peso), ordenado pela palavra e com norma 1.
type Vetor = Vec<(u32, f32)>;

/// Compara vários conjuntos de frases entre si e devolve os pares de conjuntos
/// com pelo menos uma frase parecida (cosseno ≥ [`LIMIAR`]). Só as primeiras
/// [`MAX_FRASES`] frases de cada conjunto entram (ponha as mais importantes
/// primeiro). Frases do mesmo conjunto nunca são comparadas entre si.
pub fn comparar(conjuntos: &[Vec<&str>]) -> Vec<Semelhanca> {
    // Palavras de cada frase e o "documento" (palavras ordenadas, sem
    // repetição): frases iguais depois de normalizar contam uma vez no IDF.
    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut frases: Vec<Vec<Vec<u32>>> = Vec::with_capacity(conjuntos.len());
    for conjunto in conjuntos {
        let lista = conjunto
            .iter()
            .take(MAX_FRASES)
            .map(|texto| {
                palavras(texto)
                    .into_iter()
                    .map(|p| {
                        let proximo = ids.len() as u32;
                        *ids.entry(p).or_insert(proximo)
                    })
                    .collect()
            })
            .collect();
        frases.push(lista);
    }

    let mut documentos: Vec<Vec<u32>> = frases
        .iter()
        .flatten()
        .map(|f| {
            let mut d = f.clone();
            d.sort_unstable();
            d.dedup();
            d
        })
        .filter(|d| !d.is_empty())
        .collect();
    documentos.sort_unstable();
    documentos.dedup();
    let mut df = vec![0u32; ids.len()];
    for d in &documentos {
        for &p in d {
            df[p as usize] += 1;
        }
    }
    let n = documentos.len() as f32;
    let idf: Vec<f32> = df
        .iter()
        .map(|&d| ((n + 1.0) / (d as f32 + 1.0)).ln() + 1.0)
        .collect();

    let vetores: Vec<Vec<Vetor>> = frases
        .iter()
        .map(|lista| lista.iter().map(|f| vetor(f, &idf)).collect())
        .collect();

    // Cada frase ganha um número global; `dono[g]` diz de qual conjunto e
    // posição ela é.
    let mut dono: Vec<(usize, usize)> = Vec::new();
    for (c, lista) in vetores.iter().enumerate() {
        dono.extend((0..lista.len()).map(|f| (c, f)));
    }

    // Índice invertido: palavra -> (frase global, peso). Só pares que dividem
    // alguma palavra são comparados.
    let mut indice: HashMap<u32, Vec<(usize, f32)>> = HashMap::new();
    for (g, &(c, f)) in dono.iter().enumerate() {
        for &(p, peso) in &vetores[c][f] {
            indice.entry(p).or_default().push((g, peso));
        }
    }

    // Melhor frase de cada outro conjunto para cada frase de `a`. O produto
    // escalar é acumulado num vetor denso (rápido mesmo com muitas frases).
    let mut produtos = vec![0f32; dono.len()];
    let mut tocadas: Vec<usize> = Vec::new();
    let mut pares: HashMap<(usize, usize), Vec<Par>> = HashMap::new();
    for &(a, fa) in &dono {
        for &(p, peso) in &vetores[a][fa] {
            for &(gb, peso_b) in &indice[&p] {
                if dono[gb].0 > a {
                    if produtos[gb] == 0.0 {
                        tocadas.push(gb);
                    }
                    produtos[gb] += peso * peso_b;
                }
            }
        }
        let mut melhores: HashMap<usize, Par> = HashMap::new();
        for gb in tocadas.drain(..) {
            let s = std::mem::take(&mut produtos[gb]);
            if s + 1e-4 < LIMIAR {
                continue;
            }
            let (b, fb) = dono[gb];
            let par = Par {
                frase_a: fa,
                frase_b: fb,
                similaridade: s.min(1.0),
            };
            melhores
                .entry(b)
                .and_modify(|atual| {
                    if par.similaridade > atual.similaridade {
                        *atual = par.clone();
                    }
                })
                .or_insert(par);
        }
        for (b, par) in melhores {
            pares.entry((a, b)).or_default().push(par);
        }
    }

    let mut resultado: Vec<Semelhanca> = pares
        .into_iter()
        .map(|((a, b), mut lista)| {
            lista.sort_by(|x, y| {
                y.similaridade
                    .total_cmp(&x.similaridade)
                    .then(x.frase_a.cmp(&y.frase_a))
            });
            // Uma frase de `b` casa com uma de `a` só: senão uma frase genérica
            // de `b` contaria várias vezes.
            let mut usadas = std::collections::HashSet::new();
            lista.retain(|p| usadas.insert(p.frase_b));
            Semelhanca { a, b, pares: lista }
        })
        .collect();
    resultado.sort_by_key(|s| (s.a, s.b));
    resultado
}

/// Vetor TF-IDF normalizado (norma 1) das palavras de uma frase.
fn vetor(palavras: &[u32], idf: &[f32]) -> Vetor {
    let mut contagem: HashMap<u32, f32> = HashMap::new();
    for &p in palavras {
        *contagem.entry(p).or_default() += 1.0;
    }
    let mut v: Vetor = contagem
        .into_iter()
        .map(|(p, tf)| (p, tf * idf[p as usize]))
        .collect();
    let norma = v.iter().map(|(_, x)| x * x).sum::<f32>().sqrt();
    if norma > 0.0 {
        for (_, x) in &mut v {
            *x /= norma;
        }
    }
    v.sort_unstable_by_key(|&(p, _)| p);
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Frases de um grupo de "despiste" e de outros grupos, para dar ao IDF
    /// um vocabulário parecido com o do dia do desafio.
    fn outros() -> Vec<&'static str> {
        vec![
            "Bom dia a todos, que a semana seja produtiva",
            "O café da manhã de hoje estava melhor que o de ontem",
            "Alguém viu o jogo de ontem à noite?",
            "A chuva não dá trégua aqui em Teresina",
            "Reunião remarcada, confiram a agenda",
        ]
    }

    #[test]
    fn normaliza_caixa_acento_e_pontuacao() {
        assert_eq!(
            palavras("Você JÁ viu? Ação, coração!"),
            ["voce", "ja", "viu", "acao", "coracao"]
        );
        assert_eq!(palavras("a o e"), Vec::<String>::new());
    }

    #[test]
    fn marcas_de_invisiveis_e_controles_nao_quebram_palavras() {
        assert_eq!(palavras(r"B\u{200b}anco Mas\x1bter"), ["banco", "master"]);
        assert_eq!(palavras(r"linha\nnova"), ["linha", "nova"]);
    }

    #[test]
    fn mesma_frase_com_outra_ordem_acento_e_caixa_e_reconhecida() {
        let a = vec!["Aqui, cada centavo seu rende mais do que você imagina"];
        let b = vec!["MAIS DO QUE VOCE IMAGINA: aqui cada centavo seu rende"];
        let s = comparar(&[a, b, outros()]);
        assert_eq!(s.len(), 1, "{s:?}");
        assert_eq!((s[0].a, s[0].b), (0, 1));
        assert!(s[0].pares[0].similaridade > 0.99, "{s:?}");
    }

    #[test]
    fn uma_palavra_a_mais_ainda_casa() {
        let a = vec!["Guardar hoje é colher amanhã; o cofre nunca descansa"];
        let b = vec!["Guardar hoje é colher amanhã, o seu cofre nunca descansa"];
        let s = comparar(&[a, b, outros()]);
        assert_eq!(s.len(), 1, "{s:?}");
    }

    #[test]
    fn frases_que_so_dividem_palavras_comuns_nao_casam() {
        let a = vec!["Bom dia a todos, que a semana seja produtiva"];
        let b = vec!["Bom dia a todos, hoje tem prova de redes"];
        let s = comparar(&[a, b]);
        assert!(s.is_empty(), "{s:?}");
    }

    #[test]
    fn conta_cada_frase_de_b_uma_vez_e_ordena_pela_similaridade() {
        let a = vec![
            "Quem é mestre das próprias finanças dorme tranquilo",
            "Investir é plantar: a gente cuida do seu dinheiro crescer",
            "Quem é mestre das finanças dorme tranquilo",
        ];
        let b = vec![
            "quem e mestre das proprias financas dorme tranquilo",
            "investir e plantar a gente cuida do seu dinheiro crescer",
        ];
        let s = comparar(&[a, b, outros()]);
        assert_eq!(s.len(), 1);
        let pares = &s[0].pares;
        assert_eq!(pares.len(), 2, "{pares:?}");
        assert!(pares[0].similaridade >= pares[1].similaridade);
        let mut usadas: Vec<usize> = pares.iter().map(|p| p.frase_b).collect();
        usadas.sort_unstable();
        assert_eq!(usadas, [0, 1]);
    }

    #[test]
    fn frases_do_mesmo_conjunto_nao_sao_comparadas() {
        let a = vec!["frase repetida aqui", "frase repetida aqui"];
        assert!(comparar(&[a]).is_empty());
    }

    #[test]
    fn muitas_frases_e_conjuntos_sao_rapidos() {
        let textos: Vec<Vec<String>> = (0..60)
            .map(|c| {
                (0..MAX_FRASES * 2)
                    .map(|f| format!("grupo{c} frase numero {f} palavra{} extra{}", f % 7, f % 13))
                    .collect()
            })
            .collect();
        let conjuntos: Vec<Vec<&str>> = textos
            .iter()
            .map(|c| c.iter().map(String::as_str).collect())
            .collect();
        let inicio = std::time::Instant::now();
        comparar(&conjuntos);
        let tempo = inicio.elapsed();
        assert!(tempo < std::time::Duration::from_secs(2), "{tempo:?}");
    }
}
