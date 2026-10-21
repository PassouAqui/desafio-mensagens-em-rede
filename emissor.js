const dgram = require("dgram");
const os = require("os");

// Escolhe a interface fisica (Wi-Fi/Ethernet), ignorando as virtuais (WSL,
// Docker, VirtualBox...), para nao mandar o broadcast pela interface errada.
function escolherInterface() {
  const todas = [];
  for (const [nome, addrs] of Object.entries(os.networkInterfaces())) {
    for (const a of addrs || []) {
      if (a.family === "IPv4" && !a.internal) todas.push({ nome, ...a });
    }
  }
  const fisicas = todas.filter(
    (c) => !/wsl|veth|docker|virtual|vbox|hyper-?v|loopback/i.test(c.nome)
  );
  const lista = fisicas.length ? fisicas : todas;
  return lista.find((c) => /wi-?fi|wlan|ethernet|eth/i.test(c.nome)) || lista[0] || null;
}

function broadcastDe(ip, mask) {
  const a = ip.split(".").map(Number);
  const m = mask.split(".").map(Number);
  return a.map((o, i) => o | (~m[i] & 255)).join(".");
}

const IFACE = escolherInterface();

const DESTINO =
  process.env.DESTINO || (IFACE ? broadcastDe(IFACE.address, IFACE.netmask) : "255.255.255.255");
const ORIGEM = process.env.ORIGEM || (IFACE ? IFACE.address : null);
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

function aoLigar() {
  socket.setBroadcast(true);
  const via = ORIGEM ? ` | via ${ORIGEM}` : "";
  console.log(
    `Emissor → UDP broadcast ${DESTINO}:${PORTA} ` +
      `| formato=${FORMATO} | intervalo=${INTERVALO / 1000}s${via}`
  );
  enviar();
  timer = setInterval(enviar, INTERVALO);
}

if (ORIGEM) {
  socket.bind(0, ORIGEM, aoLigar);
} else {
  socket.bind(aoLigar);
}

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
