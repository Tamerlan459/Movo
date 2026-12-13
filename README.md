# Movo

**Movo** — веб-мессенджер на Rust с отдельным API и PostgreSQL.

🌐 **Сайт:** https://tamerlan459.github.io/Movo/

## Стек

- Rust + Leptos (WebAssembly) — frontend
- Trunk — сборка сайта
- GitHub Actions + GitHub Pages — публикация
- Axum + PostgreSQL — backend API
- Argon2id — хеширование паролей
- Google OAuth — вход через Google
- WebSocket/WebRTC — дальнейшая реализация realtime и звонков
- MLS / E2EE — протокол и клиентское управление ключами ещё не реализованы
- S3-compatible object storage — дальнейшая реализация медиафайлов

## Текущий статус

Frontend пока содержит новый Rust-интерфейс и формы авторизации. Backend API уже содержит регистрацию, вход, выход, восстановление пароля, Google OAuth flow, сессии и базовые маршруты диалогов/зашифрованных сообщений.

**Сайт пока не подключён к развёрнутому API.** Пока API URL и серверные секреты не настроены, авторизация на опубликованном сайте не заработает. SMTP не настроен, поэтому письма сброса пароля не отправляются.

Маршруты сообщений принимают ciphertext как непрозрачные данные. Это само по себе не является готовым E2EE: клиентское шифрование, обмен и проверка ключей, защита от подмены ключей и MLS ещё требуют реализации. Аудио/видеозвонки, полноценная доставка в реальном времени и медиа-хранилище также пока не готовы.

Старый Firebase/React-клиент и Firebase Rules удалены из исходников этого репозитория. Это **не удаляет** сам Firebase-проект или данные в облаке.

## Развёртывание API

В репозитории есть `server/Dockerfile` и Blueprint `render.yaml`.

1. Создай PostgreSQL проект в Neon и скопируй pooled connection string с параметром TLS (`sslmode=require`). Бесплатный план Neon на данный момент включает 1 GB хранилища на проект и автоматически приостанавливает compute после 5 минут простоя; данные при этом сохраняются.
2. В Render выбери **New → Blueprint**, подключи этот репозиторий и подтверди создание сервиса `movo-api` из `render.yaml`.
3. В секретных переменных Render укажи `DATABASE_URL` из Neon. Не публикуй эту строку и не добавляй её в Git.
4. После успешного деплоя проверь `https://<адрес-сервиса>/healthz` и `/readyz`.
5. В GitHub Repository Variables добавь `MOVO_API_URL` со значением HTTPS URL API без завершающего слеша. Затем повторно запусти workflow сайта, чтобы URL попал во frontend build.

Blueprint использует бесплатный Render Web Service в регионе Frankfurt. Бесплатный сервис засыпает после 15 минут без входящего трафика и может просыпаться около минуты. Это режим тестирования, не надёжный production-хостинг. Бесплатная база Render здесь намеренно не используется: она истекает через 30 дней. Для постоянной работы потребуются подходящие платные ресурсы и взрослый владелец платёжного аккаунта; не добавляй банковские данные или секреты в чат.

Для Google Sign-In дополнительно настрой в Render `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` и точный `GOOGLE_REDIRECT_URI` вида `https://<адрес-сервиса>/v1/auth/google/callback`, а callback зарегистрируй в Google Cloud Console. Для писем восстановления настрой все пять SMTP-переменных. Секреты хранятся только в Render.

## Локальная сборка frontend

Установи Rust, target WebAssembly и Trunk:

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
trunk serve
```

Для production:

```bash
trunk build --release --public-url "/Movo/"
```

## Backend checks

Из корня репозитория:

```bash
cargo fmt --manifest-path server/Cargo.toml -- --check
cargo check --manifest-path server/Cargo.toml
cargo test --manifest-path server/Cargo.toml
```

GitHub Actions выполняет проверки backend, сборку Docker-образа и публикацию frontend в GitHub Pages.

Исходный код: https://github.com/Tamerlan459/Movo
