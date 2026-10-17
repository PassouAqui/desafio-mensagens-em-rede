const frases = [
  // --- 4 pistas (serviço: Banco Master) ---
  "Aqui, cada centavo seu rende mais do que você imagina",
  "Quem é mestre das próprias finanças dorme tranquilo",
  "Guardar hoje é colher amanhã; o cofre nunca descansa",
  "Investir é plantar: a gente cuida do seu dinheiro crescer",
  // --- 11 frases neutras (despiste) ---
  "Bom dia a todos, que a semana seja produtiva",
  "O café da manhã de hoje estava melhor que o de ontem",
  "Alguém viu o jogo de ontem à noite?",
  "A chuva não dá trégua aqui em Teresina",
  "Reunião remarcada, confiram a agenda",
  "Playlist nova no repeat o dia inteiro",
  "Trânsito pesado na Avenida Frei Serafim",
  "Faltam poucos dias pro fim do semestre",
  "Quem trouxe bolo pra sala hoje?",
  "O ar-condicionado da sala está congelando",
  "Já é sexta na cabeça, mas ainda é quarta",
];

const SERVIDOR = process.env.SERVIDOR || "http://192.168.0.15:3000/msg";

let i = 0;
async function enviar() {
  const frase = frases[i % frases.length];
  try {
    await fetch(SERVIDOR, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ frase }),
    });
    console.log("enviei:", frase);
  } catch (e) {
    console.error("falha ao enviar:", e.message);
  }
  i++;
}

enviar();                    
setInterval(enviar, 60_000); 
