const express = require("express");
const app = express();
app.use(express.json());

app.post("/msg", (req, res) => {
  const ip = req.ip.replace("::ffff:", "");
  console.log(new Date().toLocaleTimeString("pt-BR"), `[${ip}] →`, req.body.frase);
  res.json({ ok: true });
});

app.listen(3000, "0.0.0.0", () => console.log("Servidor Banco Master na porta 3000"));
