# Changelog

## [1.3.0](https://github.com/PassouAqui/desafio-mensagens-em-rede/compare/receptor-v1.2.0...receptor-v1.3.0) (2026-10-28)


### Features

* **gui:** quadros redimensionáveis com divisórias arrastáveis ([#39](https://github.com/PassouAqui/desafio-mensagens-em-rede/issues/39)) ([3bdd55e](https://github.com/PassouAqui/desafio-mensagens-em-rede/commit/3bdd55e3aeda885bcd24382ada80e9b2a0fe1c17))


### Bug Fixes

* **gui:** mensagens longas quebram de linha em vez de serem cortadas ([#38](https://github.com/PassouAqui/desafio-mensagens-em-rede/issues/38)) ([a6f0323](https://github.com/PassouAqui/desafio-mensagens-em-rede/commit/a6f03238695305377f8e2dbab6ac7bd66cba0907))

## [1.2.0](https://github.com/PassouAqui/desafio-mensagens-em-rede/compare/receptor-v1.1.1...receptor-v1.2.0) (2026-10-28)


### Features

* grupos com vários IPs, hostname e sugestão de mesmo grupo ([#35](https://github.com/PassouAqui/desafio-mensagens-em-rede/issues/35)) ([2b9d6fd](https://github.com/PassouAqui/desafio-mensagens-em-rede/commit/2b9d6fd42dd6eef5bb7fac91af5e6e4fed5ace33))


### Bug Fixes

* memória real do processo e da janela no painel de recursos ([#34](https://github.com/PassouAqui/desafio-mensagens-em-rede/issues/34)) ([7e2cf4c](https://github.com/PassouAqui/desafio-mensagens-em-rede/commit/7e2cf4cc1c6cb94b80a98062c3477ef7d4b5a520))

## [1.1.1](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v1.1.0...receptor-v1.1.1) (2026-10-20)


### Bug Fixes

* **gui:** mantém porta, caminhos e relógio ao recarregar a janela ([#26](https://github.com/Jpdsf/desafio-mensagens-em-rede/issues/26)) ([7a467bf](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/7a467bf7efd62a8ec6f0da75aaf892d3bd2b7c06))

## [1.1.0](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v1.0.0...receptor-v1.1.0) (2026-10-20)


### Features

* interface gráfica do receptor em Tauri ([#21](https://github.com/Jpdsf/desafio-mensagens-em-rede/pull/21)) ([d65faa8](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/d65faa8425d22f7b2c68a73fddf528a443be48c3))

## [1.0.0](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v0.9.0...receptor-v1.0.0) (2026-10-19)


### Features

* descricao dos alertas, hexdump e JSON formatado no core ([c0d17d8](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/c0d17d832f1e86d3837e273d4fb4a79ddd4424bf))
* modo avancado da TUI, cores e versao no rodape ([2739e76](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/2739e76119365aeb8c6a55e90bc453d0b0d3ef01))
* modo avançado da TUI, cores e versão no rodapé (1.0.0) ([e59ab08](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/e59ab08078b60f24741fd94f67e32700f6fb466b))

## [0.9.0](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v0.8.1...receptor-v0.9.0) (2026-10-19)


### Features

* CSV guarda tamanho, alertas e o payload exato em hexadecimal ([c88cd25](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/c88cd25e5de918158e48f616c788b33e9ea1cf87))
* guarda o payload original e sinaliza informação escondida no receptor ([855d8c3](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/855d8c36c58f2b7bf913bda619b4cbc86a779cb7))
* guarda o payload original e sinaliza o que pode estar escondido ([68dd8a2](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/68dd8a205473750b19e610c022e0a2c62562a359))
* horario com milissegundos para as mensagens recebidas ([a8b5cf5](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/a8b5cf51f0a635dbc13adbf0442f6dee80a53ac5))
* painel e dossie mostram alertas e agrupam pelo payload exato ([403081d](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/403081d1ae84aa7e7df3efeafa43489685c34aa1))


### Performance Improvements

* agrupa mensagens por indice em HashMap em vez de busca linear ([c270186](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/c270186891de2a5b2f778c1de694604bfed2769d))

## [0.8.1](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v0.8.0...receptor-v0.8.1) (2026-10-19)


### Bug Fixes

* decodifica escapes unicode no JSON das mensagens ([a608a88](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/a608a886530bd5bb6106bf00d64466b8a5233bc8))
* neutraliza caracteres de controle nas mensagens recebidas ([481e54c](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/481e54cca750bf93ff80bf6450459efbe49f373b))
* printpdf 0.12, escapes unicode e caracteres de controle no receptor ([7a43c9d](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/7a43c9dcf7a8fe83a78bcb594c19b78f550e7443))

## [0.8.0](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v0.7.0...receptor-v0.8.0) (2026-10-18)


### Features

* gera dossie em PDF da captura (tecla d) ([db1d601](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/db1d6013b0df3b653cd35676076d8a0eb45bb75e))


### Bug Fixes

* icones por SO sem Nerd Font, intervalo de captura e extensao .csv ([b0528af](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/b0528af833ed5ecb723e35bf8df66c8150f6dda5))

## [0.7.0](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v0.6.0...receptor-v0.7.0) (2026-10-18)


### Features

* permite frases personalizadas no emissor de teste ([37a86e1](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/37a86e17c205133c67c193a7ffc3a0f172480662))

## [0.6.0](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v0.5.0...receptor-v0.6.0) (2026-10-18)


### Features

* unifica receptor e emissor de teste numa TUI so ([96b4071](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/96b40711e30903af5c06815ba5f175ca484e22fc))

## [0.5.0](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v0.4.0...receptor-v0.5.0) (2026-10-18)


### Features

* emissor de teste, caminho do CSV na tela e versao no nome dos binarios ([16c65f6](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/16c65f62950b36cd96c88722015d2739f811c358))
* publica emissor-teste nas releases e adiciona testes de integracao ([72d1afb](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/72d1afb65a9bd41d949f18c280011d29ded2f3f5))

## [0.4.0](https://github.com/Jpdsf/desafio-mensagens-em-rede/compare/receptor-v0.3.0...receptor-v0.4.0) (2026-10-18)


### Features

* adiciona painel de CPU e memoria na TUI ([fb1fad1](https://github.com/Jpdsf/desafio-mensagens-em-rede/commit/fb1fad12595cd2522b020d79d9561bb0e201bf5d))
