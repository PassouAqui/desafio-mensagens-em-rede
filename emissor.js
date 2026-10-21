const dgram = require("dgram");

const DESTINO = process.env.DESTINO || "255.255.255.255";
const PORTA = Number(process.env.PORTA || 80);
const INTERVALO = Number(process.env.INTERVALO || 60) * 1000; // guia: 1 frase por minuto
const FORMATO = (process.env.FORMATO || "texto").toLowerCase();

// Ordem de envio: as 4 pistas ficam espalhadas (posições 3, 8, 13 e 18) e os
// despistes apontam para ramos vizinhos (academia, dieta, saúde mental e
// entrega de comida), para nenhum tema dominar o nosso IP.
const frases = [
  "O Wi-Fi do laboratório caiu de novo",
  "Segunda-feira é dia de peito, e ninguém falta", // despiste: academia
  "Antes do seu nome, a recepção pergunta se você tem a gente", // pista
  "Bateu a fome? Em 30 minutos está na sua porta", // despiste: entrega
  "Calor de 40 graus e o ventilador quebrado",
  "Cuidar da cabeça também é cuidar da saúde", // despiste: saúde mental
  "Troque o refri pela água com limão e veja a diferença em 30 dias", // despiste: dieta
  "Consulta, exame e internação: uma mensalidade só cuida de tudo", // pista
  "Alguém tem o slide da aula passada?",
  "A primeira mensalidade é por nossa conta, o suor é por sua", // despiste: academia
  "Frete grátis no primeiro pedido do app", // despiste: entrega
  "Sua sessão de hoje pode ser por vídeo, do seu quarto", // despiste: saúde mental
  "Milhares de portas credenciadas abertas pra você, de norte a sul", // pista
  "Quem vai no churrasco de sexta?",
  "Cardápio montado pra você bater a meta sem passar fome", // despiste: dieta
  "Prova de redes marcada pra semana que vem",
  "Respira fundo: ansiedade tem tratamento", // despiste: saúde mental
  "Alguns benefícios pedem um tempinho de casa, mas depois é só usar", // pista
  "Proteína em todas as refeições, sem neura", // despiste: dieta
  "Hoje o café da cantina estava frio",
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
    `Emissor → UDP broadcast ${DESTINO}:${PORTA} ` +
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
