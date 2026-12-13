# Movo

**Movo** — веб-мессенджер для общения с людьми по всему миру. Проект построен на React, TypeScript, Vite и Firebase.

🌐 **Сайт:** https://tamerlan459.github.io/Movo/

## Возможности

- Вход через Google и электронную почту с паролем
- Восстановление пароля
- Профиль с уникальным никнеймом
- Поиск пользователей по никнейму и создание личных чатов
- Обмен текстовыми сообщениями в реальном времени
- Синхронизация чатов между устройствами через Cloud Firestore
- Адаптивный интерфейс для компьютеров и телефонов

## Технологии

- React + TypeScript
- Vite
- Firebase Authentication
- Cloud Firestore
- GitHub Actions + GitHub Pages

## Локальный запуск

```bash
npm install
npm run dev
```

## Настройка Firebase

Для собственного развёртывания:

1. Создай проект Firebase и добавь Web-приложение.
2. Включи Google и Email/Password в Authentication → Sign-in method.
3. Создай базу Cloud Firestore.
4. Добавь домен сайта в Authentication → Settings → Authorized domains.
5. Опубликуй правила из файла `firestore.rules` в Firestore Database → Rules.

Текущая конфигурация Firebase для проекта находится в `src/firebase.ts`. Firebase Web API key предназначен для клиентского приложения; доступ к данным должен ограничиваться правилами Firestore.

## Публикация

GitHub Actions автоматически собирает и публикует сайт через GitHub Pages при обновлении ветки `main`.

Исходный код: https://github.com/Tamerlan459/Movo
