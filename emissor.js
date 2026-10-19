const dgram = require("dgram");

const DESTINO = process.env.DESTINO || "255.255.255.255";
const PORTA = Number(process.env.PORTA || 80);
const INTERVALO = Number(process.env.INTERVALO || 3) * 1000; 
const FORMATO = (process.env.FORMATO || "texto").toLowerCase();

const frases = [
  // --- 4 pistas ---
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

function payload(frase) {
  return FORMATO === "json" ? JSON.stringify({ frase }) : frase;
}

const socket = dgram.createSocket("udp4");

socket.on("error", (err) => {
  console.error("erro no socket:", err.message);
  socket.close();
  process.exit(1);
});

socket.bind(() => {
  socket.setBroadcast(true);
  console.log(
    `Emissor Banco Master → UDP broadcast ${DESTINO}:${PORTA} ` +
      `| formato=${FORMATO} | intervalo=${INTERVALO / 1000}s`
  );
  enviar();
  timer = setInterval(enviar, INTERVALO);
});

let i = 0;
let timer = null;

function enviar() {
  const frase = frases[i % frases.length];
  const buf = Buffer.from(payload(frase), "utf8");
  socket.send(buf, 0, buf.length, PORTA, DESTINO, (err) => {
    const hora = new Date().toLocaleTimeString("pt-BR");
    if (err) console.error(hora, "falha ao enviar:", err.message);
    else console.log(hora, `→ [${DESTINO}:${PORTA}]`, frase);
  });
  i++;
}

process.on("SIGINT", () => {
  if (timer) clearInterval(timer);
  socket.close();
  console.log("\nemissor encerrado.");
  process.exit(0);
});
