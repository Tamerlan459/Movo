# Movo

**Movo** — веб-мессенджер, который переходит на собственный Rust-движок.

🌐 **Сайт:** https://tamerlan459.github.io/Movo/

## Новый стек

- Rust + Leptos (WebAssembly) — frontend
- Trunk — сборка сайта
- GitHub Actions + GitHub Pages — публикация
- Axum + PostgreSQL — планируемый backend
- Google OAuth — единственная планируемая интеграция Google, только для входа
- MLS / E2EE — проектируемое сквозное шифрование
- WebRTC — будущие аудио- и видеозвонки
- S3-compatible object storage — будущие медиафайлы и голосовые сообщения

## Текущий статус

Сейчас опубликован каркас нового Rust-интерфейса. Он не подключён к серверу: авторизация, реальные чаты, синхронизация, шифрование, звонки и загрузка файлов пока не работают. Демонстрационные элементы интерфейса не отправляют данные.

Старый Firebase/React-клиент и Firebase Rules удалены из исходников этого репозитория. Это **не удаляет** сам Firebase-проект или данные в облаке.

## Локальная сборка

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

## Публикация

GitHub Actions собирает Rust/WASM-сайт и публикует его в GitHub Pages при push в `main`.

Исходный код: https://github.com/Tamerlan459/Movo
