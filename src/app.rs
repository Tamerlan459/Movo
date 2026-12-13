use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

const API_BASE_URL: &str = match option_env!("MOVO_API_URL") {
    Some(value) => value,
    None => "",
};

async fn auth_post(path: &str, payload: serde_json::Value) -> Result<String, String> {
    if API_BASE_URL.trim().is_empty() {
        return Err("Сервер Movo ещё не подключён. Настройте MOVO_API_URL в GitHub Actions Variables.".to_string());
    }
    let url = format!("{}{}", API_BASE_URL.trim_end_matches('/'), path);
    let body = serde_json::to_string(&payload).map_err(|_| "Не удалось подготовить запрос".to_string())?;
    let response = gloo_net::http::Request::post(&url)
        .credentials_mode(web_sys::RequestCredentials::Include)
        .header("Content-Type", "application/json")
        .body(body)
        .map_err(|_| "Не удалось создать запрос".to_string())?
        .send()
        .await
        .map_err(|_| "Нет соединения с сервером Movo. Проверьте адрес API.".to_string())?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if (200..300).contains(&status) {
        Ok(text)
    } else {
        let message = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_owned))
            .unwrap_or_else(|| format!("Ошибка сервера ({status})"));
        Err(match message.as_str() {
            "invalid_credentials" => "Неверная почта или пароль".to_string(),
            "email_already_registered" => "Этот адрес уже зарегистрирован".to_string(),
            "too_many_attempts" => "Слишком много попыток. Подождите 15 минут.".to_string(),
            "invalid_or_expired_reset_token" => "Ссылка сброса недействительна или устарела".to_string(),
            "invalid_email" => "Проверьте адрес электронной почты".to_string(),
            "weak_password" => "Пароль должен содержать от 12 до 128 символов".to_string(),
            _ => message,
        })
    }
}



#[component]
fn Icon(name: &'static str, #[prop(optional)] size: Option<u32>) -> impl IntoView {
    let paths = match name {
        "forum" => view! { <><path d="M4 5.8A2.8 2.8 0 0 1 6.8 3h10.4A2.8 2.8 0 0 1 20 5.8v6.4a2.8 2.8 0 0 1-2.8 2.8H11l-4.5 3.2v-3.2h-.7A2.8 2.8 0 0 1 3 12.2V6.8a1 1 0 0 1 1-1Z"/><path d="M8 8h8M8 11h5"/></> }.into_any(),
        "edit_square" => view! { <><path d="M12 20H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h9"/><path d="m14 5 5 5M9 15l-1 4 4-1L21 9a2.1 2.1 0 0 0-3-3Z"/></> }.into_any(),
        "search" => view! { <><circle cx="10.8" cy="10.8" r="6.8"/><path d="m16 16 5 5"/></> }.into_any(),
        "chat_bubble" => view! { <><path d="M20 11.5a7.5 7.5 0 0 1-7.5 7.5H5l1.3-3.5A7.5 7.5 0 1 1 20 11.5Z"/><path d="M8 11h8M8 14h5"/></> }.into_any(),
        "group" => view! { <><circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0 1 13 0M16 5a3.5 3.5 0 0 1 0 6.8M18 14a5.5 5.5 0 0 1 3.5 5"/></> }.into_any(),
        "mood" => view! { <><circle cx="12" cy="12" r="9"/><path d="M8 14s1.3 2.5 4 2.5 4-2.5 4-2.5M9 9h.01M15 9h.01"/></> }.into_any(),
        "call" => view! { <path d="M7 3H4a1 1 0 0 0-1 1c0 9.4 7.6 17 17 17a1 1 0 0 0 1-1v-3l-5-2-2 2a14 14 0 0 1-6-6l2-2-2-5Z"/> }.into_any(),
        "videocam" => view! { <><rect x="3" y="6" width="13" height="12" rx="2"/><path d="m16 10 5-3v10l-5-3"/></> }.into_any(),
        "info" => view! { <><circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/></> }.into_any(),
        "attach_file" => view! { <path d="m8 12.5 6.8-6.8a3.2 3.2 0 0 1 4.5 4.5l-8.5 8.5a5 5 0 0 1-7.1-7.1l8.2-8.2"/> }.into_any(),
        "mic" => view! { <><rect x="9" y="2.5" width="6" height="12" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v4M9 22h6"/></> }.into_any(),
        "send" => view! { <><path d="m22 2-7 20-4-9-9-4Z"/><path d="M22 2 11 13"/></> }.into_any(),
        "encrypted" => view! { <><rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7a4 4 0 1 1 8 0v3M12 14v3"/></> }.into_any(),
        "perm_media" => view! { <><rect x="3" y="5" width="18" height="14" rx="2"/><circle cx="8.5" cy="10" r="1.5"/><path d="m21 15-5-5L7 19"/></> }.into_any(),
        "close" => view! { <path d="m6 6 12 12M18 6 6 18"/> }.into_any(),
        "more_horiz" => view! { <><circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/></> }.into_any(),
        _ => view! { <circle cx="12" cy="12" r="8"/> }.into_any(),
    };
    let dimension = size.unwrap_or(22);
    view! { <svg class="icon-svg" width=dimension height=dimension viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{paths}</svg> }
}

#[component]
pub fn App() -> impl IntoView {
    let (active_tab, set_active_tab) = signal("Сообщения");
    let (draft, set_draft) = signal(String::new());
    let (notice, set_notice) = signal("Новый движок Movo на Rust загружен".to_string());
    let (show_call, set_show_call) = signal(false);
    let (show_stickers, set_show_stickers) = signal(false);
    let (show_auth, set_show_auth) = signal(false);
    let (auth_mode, set_auth_mode) = signal("login".to_string());
    let (auth_email, set_auth_email) = signal(String::new());
    let (auth_name, set_auth_name) = signal(String::new());
    let (auth_password, set_auth_password) = signal(String::new());
    let (auth_token, set_auth_token) = signal(String::new());
    let (auth_busy, set_auth_busy) = signal(false);
    let (auth_message, set_auth_message) = signal(String::new());
    let is_login = move || auth_mode.get() == "login";
    let is_register = move || auth_mode.get() == "register";
    let is_forgot = move || auth_mode.get() == "forgot";
    let is_reset = move || auth_mode.get() == "reset";

    let send_preview = move || {
        let text = draft.get().trim().to_string();
        if !text.is_empty() {
            set_notice.set("Интерфейс готов. Отправка появится после подключения Rust-сервера.".to_string());
            set_draft.set(String::new());
        }
    };

    view! {
        <main class="app-shell">
            <header class="topbar">
                <a class="brand" href="#" aria-label="Movo home">
                    <span class="brand-mark"><Icon name="forum" size=22 /></span>
                    <span class="brand-name">"movo"</span>
                    <span class="brand-beta">"RUST ENGINE"</span>
                </a>
                <div class="top-actions">
                    <span class="secure-label"><span class="secure-dot"></span>"E2EE · проектируется"</span>
                    <button class="avatar-button" aria-label="Войти или открыть профиль" on:click=move |_| { set_auth_mode.set("login".to_string()); set_auth_message.set(String::new()); set_show_auth.set(true); }>"T"</button>
                </div>
            </header>

            <section class="workspace">
                <aside class="sidebar">
                    <div class="sidebar-heading">
                        <div>
                            <p class="eyebrow">"ТВОЁ ПРОСТРАНСТВО"</p>
                            <h1>"Общение"</h1>
                        </div>
                        <button class="icon-button" aria-label="Создать чат"><Icon name="edit_square" size=22 /></button>
                    </div>

                    <div class="search-box">
                        <Icon name="search" size=22 />
                        <input placeholder="Поиск по Movo" />
                        <kbd>"/"</kbd>
                    </div>

                    <nav class="main-nav" aria-label="Разделы Movo">
                        <button class:nav-active=move || active_tab.get() == "Сообщения" on:click=move |_| set_active_tab.set("Сообщения")>
                            <Icon name="chat_bubble" size=22 /><span>"Сообщения"</span><span class="nav-count">"3"</span>
                        </button>
                        <button class:nav-active=move || active_tab.get() == "Контакты" on:click=move |_| set_active_tab.set("Контакты")>
                            <Icon name="group" size=22 /><span>"Контакты"</span>
                        </button>
                        <button class:nav-active=move || active_tab.get() == "Стикеры" on:click=move |_| { set_active_tab.set("Стикеры"); set_show_stickers.set(true); }>
                            <Icon name="mood" size=22 /><span>"Стикеры"</span>
                        </button>
                        <button class:nav-active=move || active_tab.get() == "Звонки" on:click=move |_| { set_active_tab.set("Звонки"); set_show_call.set(true); }>
                            <Icon name="call" size=22 /><span>"Звонки"</span>
                        </button>
                    </nav>

                    <div class="list-label"><span>"НЕДАВНИЕ"</span><button class="subtle-button" aria-label="Дополнительно"><Icon name="more_horiz" size=22 /></button></div>
                    <button class="chat-preview selected">
                        <span class="chat-avatar avatar-lilac">"M"</span>
                        <span class="chat-preview-copy"><strong>"Movo команда"</strong><small>"Добро пожаловать в новый движок"</small></span>
                        <span class="chat-time">"сейчас"</span>
                    </button>
                    <button class="chat-preview">
                        <span class="chat-avatar avatar-mint">"A"</span>
                        <span class="chat-preview-copy"><strong>"Алекс"</strong><small>"Голосовое сообщение"</small></span>
                        <span class="unread-dot"></span>
                    </button>
                    <button class="chat-preview">
                        <span class="chat-avatar avatar-peach">"S"</span>
                        <span class="chat-preview-copy"><strong>"София"</strong><small>"Отправила стикер"</small></span>
                    </button>

                    <div class="sidebar-bottom">
                        <div class="profile-card">
                            <span class="chat-avatar avatar-dark">"T"</span>
                            <span class="profile-copy"><strong>"Твой профиль"</strong><small>"Локальный макет"</small></span>
                            <span class="online-indicator"></span>
                        </div>
                    </div>
                </aside>

                <section class="chat-area">
                    <header class="chat-header">
                        <div class="chat-person">
                            <span class="chat-avatar avatar-lilac large">"M"</span>
                            <div><h2>"Movo команда"</h2><p><span class="online-indicator"></span>" Новый интерфейс"</p></div>
                        </div>
                        <div class="chat-tools">
                            <button class="tool-button" title="Аудиозвонок" aria-label="Аудиозвонок" on:click=move |_| set_show_call.set(true)><Icon name="call" size=22 /></button>
                            <button class="tool-button" title="Видеозвонок" aria-label="Видеозвонок" on:click=move |_| set_show_call.set(true)><Icon name="videocam" size=22 /></button>
                            <button class="tool-button" title="Информация" aria-label="Информация"><Icon name="info" size=22 /></button>
                        </div>
                    </header>

                    <div class="message-scroll">
                        <div class="date-divider"><span>"13 декабря 2026"</span></div>
                        <div class="system-note"><Icon name="info" size=22 />" Это новый интерфейс Movo. Сервер и синхронизация ещё не подключены."</div>
                        <div class="message-row">
                            <span class="chat-avatar avatar-lilac tiny">"M"</span>
                            <div class="message-content">
                                <div class="message-author">"Movo"</div>
                                <div class="bubble incoming">"Привет! Это чистая Rust-версия сайта. Старый Firebase-клиент больше не используется."</div>
                                <span class="message-meta">"20:46 · макет"</span>
                            </div>
                        </div>
                        <div class="message-row own">
                            <div class="message-content">
                                <div class="bubble outgoing">"Новый движок. Новое начало."</div>
                                <span class="message-meta">"20:46 · локально"</span>
                            </div>
                        </div>
                    </div>

                    <div class="composer-wrap">
                        <div class="composer-tools">
                            <button class="composer-tool" title="Стикеры" aria-label="Стикеры" on:click=move |_| set_show_stickers.update(|v| *v = !*v)><Icon name="mood" size=22 /></button>
                            <button class="composer-tool" title="Прикрепить файл" aria-label="Прикрепить файл" on:click=move |_| set_notice.set("Загрузка файлов подключится через защищённое хранилище.".to_string())><Icon name="attach_file" size=22 /></button>
                            <button class="composer-tool" title="Голосовое сообщение" aria-label="Голосовое сообщение" on:click=move |_| set_notice.set("Запись голосовых появится после подключения медиамодуля.".to_string())><Icon name="mic" size=22 /></button>
                        </div>
                        <div class="composer">
                            <input
                                prop:value=move || draft.get()
                                on:input=move |ev| set_draft.set(event_target_value(&ev))
                                on:keydown=move |ev| if ev.key() == "Enter" { send_preview(); }
                                placeholder="Написать сообщение..."
                            />
                            <button class="send-button" on:click=move |_| send_preview() aria-label="Отправить"><Icon name="send" size=22 /></button>
                        </div>
                        <div class="composer-hint"><span>"Сообщения будут защищены сквозным шифрованием"</span><span>"ENTER ↵"</span></div>
                    </div>
                </section>

                <aside class="details-panel">
                    <div class="details-top"><span class="eyebrow">"M O V O"</span><button class="subtle-button">"•••"</button></div>
                    <div class="group-art"><div class="orbit orbit-one"></div><div class="orbit orbit-two"></div><div class="planet">"m"</div></div>
                    <h3>"Movo команда"</h3>
                    <p class="muted">"Тестовое пространство нового интерфейса"</p>
                    <div class="detail-stats">
                        <div><strong>"2"</strong><small>"участника"</small></div>
                        <div><strong>"E2EE"</strong><small>"защита"</small></div>
                    </div>
                    <div class="detail-section"><h4>"ВОЗМОЖНОСТИ"</h4>
                        <div class="feature-line"><Icon name="encrypted" size=22 /><div><strong>"Сквозное шифрование"</strong><small>"MLS будет подключён на серверном этапе"</small></div></div>
                        <div class="feature-line"><Icon name="videocam" size=22 /><div><strong>"Аудио и видео"</strong><small>"WebRTC модуль запланирован"</small></div></div>
                        <div class="feature-line"><Icon name="perm_media" size=22 /><div><strong>"Медиа и стикеры"</strong><small>"Защищённое хранилище запланировано"</small></div></div>
                    </div>
                    <div class="build-card"><span class="build-indicator"></span><div><strong>"Rust engine"</strong><small>"Frontend scaffold · v0.2"</small></div></div>
                </aside>
            </section>


            <nav class="mobile-nav" aria-label="Мобильная навигация">
                <button class:mobile-nav-active=move || active_tab.get() == "Сообщения" on:click=move |_| set_active_tab.set("Сообщения")><Icon name="chat_bubble" size=22 /><small>Чаты</small></button>
                <button class:mobile-nav-active=move || active_tab.get() == "Контакты" on:click=move |_| set_active_tab.set("Контакты")><Icon name="group" size=22 /><small>Контакты</small></button>
                <button class:mobile-nav-active=move || active_tab.get() == "Стикеры" on:click=move |_| { set_active_tab.set("Стикеры"); set_show_stickers.set(true); }><Icon name="mood" size=22 /><small>Стикеры</small></button>
                <button class:mobile-nav-active=move || active_tab.get() == "Звонки" on:click=move |_| { set_active_tab.set("Звонки"); set_show_call.set(true); }><Icon name="call" size=22 /><small>Звонки</small></button>
            </nav>


            {move || if show_auth.get() {
                view! { <div class="modal-backdrop auth-backdrop">
                    <section class="modal-card auth-card" role="dialog" aria-modal="true" aria-labelledby="auth-title">
                        <button class="modal-close" aria-label="Закрыть" on:click=move |_| set_show_auth.set(false)><Icon name="close" size=22 /></button>
                        <div class="auth-brand-mark">"m"</div>
                        <p class="eyebrow">"MOVO ACCOUNT"</p>
                        <h2 id="auth-title">{if is_login() { "Вход в Movo" } else if is_register() { "Создать аккаунт" } else if is_forgot() { "Сброс пароля" } else { "Новый пароль" }}</h2>
                        <p class="muted auth-description">{if is_login() { "Войдите, чтобы продолжить общение." } else if is_register() { "Создайте аккаунт по электронной почте." } else if is_forgot() { "Отправим ссылку для восстановления доступа." } else { "Введите токен из письма и придумайте новый пароль." }}</p>
                        {if is_register() {
                            view! { <label class="auth-label">"Имя"<input class="auth-input" autocomplete="name" placeholder="Как вас зовут?" prop:value=move || auth_name.get() on:input=move |ev| set_auth_name.set(event_target_value(&ev)) /></label> }.into_any()
                        } else { ().into_any() }}
                        {if !is_reset() {
                            view! { <label class="auth-label">"Электронная почта"<input class="auth-input" type="email" autocomplete="email" placeholder="name@example.com" prop:value=move || auth_email.get() on:input=move |ev| set_auth_email.set(event_target_value(&ev)) /></label> }.into_any()
                        } else { ().into_any() }}
                        {if is_reset() {
                            view! { <label class="auth-label">"Токен из письма"<input class="auth-input" autocomplete="one-time-code" placeholder="Токен сброса" prop:value=move || auth_token.get() on:input=move |ev| set_auth_token.set(event_target_value(&ev)) /></label> }.into_any()
                        } else { ().into_any() }}
                        {if is_login() || is_register() || is_reset() {
                            view! { <label class="auth-label">"Пароль"<input class="auth-input" type="password" autocomplete=if is_login() { "current-password" } else { "new-password" } placeholder=if is_login() { "Ваш пароль" } else { "Минимум 12 символов" } prop:value=move || auth_password.get() on:input=move |ev| set_auth_password.set(event_target_value(&ev)) /></label> }.into_any()
                        } else { ().into_any() }}
                        <button class="primary-button auth-submit" disabled=move || auth_busy.get() on:click=move |_| {
                            if auth_busy.get() { return; }
                            set_auth_busy.set(true);
                            set_auth_message.set(String::new());
                            let mode = auth_mode.get();
                            let email = auth_email.get();
                            let password = auth_password.get();
                            let name = auth_name.get();
                            let token = auth_token.get();
                            spawn_local(async move {
                                let result = match mode.as_str() {
                                    "login" => auth_post("/v1/auth/login", serde_json::json!({"email":email,"password":password})).await,
                                    "register" => auth_post("/v1/auth/register", serde_json::json!({"email":email,"display_name":name,"password":password})).await,
                                    "forgot" => auth_post("/v1/auth/password/forgot", serde_json::json!({"email":email})).await,
                                    "reset" => auth_post("/v1/auth/password/reset", serde_json::json!({"token":token,"new_password":password})).await,
                                    _ => Err("Неизвестное действие".to_string()),
                                };
                                match result {
                                    Ok(_) => {
                                        if mode == "forgot" {
                                            set_auth_message.set("Если аккаунт существует, письмо отправлено. Проверьте почту.".to_string());
                                        } else if mode == "reset" {
                                            set_auth_message.set("Пароль изменён. Теперь войдите с новым паролем.".to_string());
                                            set_auth_mode.set("login".to_string());
                                            set_auth_token.set(String::new());
                                            set_auth_password.set(String::new());
                                        } else {
                                            set_auth_message.set("Вход выполнен. Сессия сохранена в защищённой cookie.".to_string());
                                            set_notice.set("Вы вошли в Movo.".to_string());
                                            set_show_auth.set(false);
                                        }
                                    }
                                    Err(error) => set_auth_message.set(error),
                                }
                                set_auth_busy.set(false);
                            });
                        }}>{move || if auth_busy.get() { "Подождите..." } else if is_login() { "Войти" } else if is_register() { "Создать аккаунт" } else if is_forgot() { "Отправить ссылку" } else { "Сменить пароль" }}</button>
                        {if is_login() {
                            view! { <div class="auth-links"><button on:click=move |_| { set_auth_mode.set("forgot".to_string()); set_auth_message.set(String::new()); }>"Забыли пароль?"</button><button on:click=move |_| { set_auth_mode.set("register".to_string()); set_auth_message.set(String::new()); }>"Регистрация"</button></div> }.into_any()
                        } else if is_register() {
                            view! { <div class="auth-links"><button on:click=move |_| { set_auth_mode.set("login".to_string()); set_auth_message.set(String::new()); }>"Уже есть аккаунт? Войти"</button></div> }.into_any()
                        } else {
                            view! { <div class="auth-links"><button on:click=move |_| { set_auth_mode.set("login".to_string()); set_auth_message.set(String::new()); }>"Назад ко входу"</button></div> }.into_any()
                        }}
                        {if is_login() || is_register() {
                            view! { <><div class="auth-divider"><span>"или"</span></div><button class="google-auth-button" disabled=API_BASE_URL.is_empty() on:click=move |_| {
                                if !API_BASE_URL.is_empty() {
                                    let url = format!("{}/v1/auth/google", API_BASE_URL.trim_end_matches('/'));
                                    if let Some(window) = web_sys::window() { let _ = window.location().set_href(&url); }
                                }
                            }><span class="google-g">"G"</span>"Продолжить с Google"</button></> }.into_any()
                        } else { ().into_any() }}
                        <p class="auth-feedback" role="status">{move || auth_message.get()}</p>
                        {if API_BASE_URL.is_empty() {
                            view! { <p class="auth-config-warning">"API ещё не настроен. В GitHub Actions добавьте Variable MOVO_API_URL с HTTPS-адресом Rust API."</p> }.into_any()
                        } else { ().into_any() }}
                    </section>
                </div> }.into_any()
            } else { ().into_any() }}

            <div class="toast" role="status">{move || notice.get()}</div>

            {move || if show_call.get() {
                view! { <div class="modal-backdrop"><div class="modal-card">
                    <button class="modal-close" aria-label="Закрыть" on:click=move |_| set_show_call.set(false)><Icon name="close" size=22 /></button>
                    <div class="call-orb">"m"</div><p class="eyebrow">"MOVO CALL"</p><h2>"Звонки скоро появятся"</h2>
                    <p class="muted">"Подключим WebRTC, TURN и сквозное шифрование медиапотока. Пока это только интерфейс."</p>
                    <button class="primary-button" on:click=move |_| set_show_call.set(false)>"Понятно"</button>
                </div></div> }.into_any()
            } else { ().into_any() }}

            {move || if show_stickers.get() {
                view! { <div class="sticker-popover">
                    <div class="sticker-head"><strong>"Стикеры"</strong><button class="subtle-button" aria-label="Закрыть" on:click=move |_| set_show_stickers.set(false)><Icon name="close" size=22 /></button></div>
                    <div class="sticker-grid"><button>"🐝"</button><button>"🦊"</button><button>"🐸"</button><button>"🌙"</button><button>"🪐"</button><button>"🫧"</button></div>
                    <small>"Демо-панель. Свои наборы добавим позже."</small>
                </div> }.into_any()
            } else { ().into_any() }}
        </main>
    }
}
