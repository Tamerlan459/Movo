use leptos::prelude::*;

#[component]
pub fn App() -> impl IntoView {
    let (active_tab, set_active_tab) = signal("Сообщения");
    let (draft, set_draft) = signal(String::new());
    let (notice, set_notice) = signal("Новый движок Movo на Rust загружен".to_string());
    let (show_call, set_show_call) = signal(false);
    let (show_stickers, set_show_stickers) = signal(false);

    let send_preview = move |_| {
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
                    <span class="brand-mark">"m"</span>
                    <span class="brand-name">"movo"</span>
                    <span class="brand-beta">"RUST ENGINE"</span>
                </a>
                <div class="top-actions">
                    <span class="secure-label"><span class="secure-dot"></span>"E2EE · проектируется"</span>
                    <button class="avatar-button" aria-label="Профиль">"T"</button>
                </div>
            </header>

            <section class="workspace">
                <aside class="sidebar">
                    <div class="sidebar-heading">
                        <div>
                            <p class="eyebrow">"ТВОЁ ПРОСТРАНСТВО"</p>
                            <h1>"Общение"</h1>
                        </div>
                        <button class="icon-button" aria-label="Создать чат">"+" </button>
                    </div>

                    <div class="search-box">
                        <span>"⌕"</span>
                        <input placeholder="Поиск по Movo" />
                        <kbd>"/"</kbd>
                    </div>

                    <nav class="main-nav" aria-label="Разделы Movo">
                        <button class:nav-active=move || active_tab.get() == "Сообщения" on:click=move |_| set_active_tab.set("Сообщения")>
                            <span class="nav-icon">"▤"</span><span>"Сообщения"</span><span class="nav-count">"3"</span>
                        </button>
                        <button class:nav-active=move || active_tab.get() == "Контакты" on:click=move |_| set_active_tab.set("Контакты")>
                            <span class="nav-icon">"♧"</span><span>"Контакты"</span>
                        </button>
                        <button class:nav-active=move || active_tab.get() == "Стикеры" on:click=move |_| { set_active_tab.set("Стикеры"); set_show_stickers.set(true); }>
                            <span class="nav-icon">"✳"</span><span>"Стикеры"</span>
                        </button>
                        <button class:nav-active=move || active_tab.get() == "Звонки" on:click=move |_| { set_active_tab.set("Звонки"); set_show_call.set(true); }>
                            <span class="nav-icon">"◉"</span><span>"Звонки"</span>
                        </button>
                    </nav>

                    <div class="list-label"><span>"НЕДАВНИЕ"</span><button class="subtle-button">"•••"</button></div>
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
                            <button class="tool-button" title="Аудиозвонок" on:click=move |_| set_show_call.set(true)>"☎"</button>
                            <button class="tool-button" title="Видеозвонок" on:click=move |_| set_show_call.set(true)>"▣"</button>
                            <button class="tool-button" title="Информация">"ⓘ"</button>
                        </div>
                    </header>

                    <div class="message-scroll">
                        <div class="date-divider"><span>"13 декабря 2026"</span></div>
                        <div class="system-note"><span class="lock-symbol">"⌑"</span>" Это новый интерфейс Movo. Сервер и синхронизация ещё не подключены."</div>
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
                            <button class="composer-tool" title="Стикеры" on:click=move |_| set_show_stickers.update(|v| *v = !*v)>"✳"</button>
                            <button class="composer-tool" title="Прикрепить файл" on:click=move |_| set_notice.set("Загрузка файлов подключится через защищённое хранилище.".to_string())>"＋"</button>
                            <button class="composer-tool" title="Голосовое сообщение" on:click=move |_| set_notice.set("Запись голосовых появится после подключения медиамодуля.".to_string())>"♩"</button>
                        </div>
                        <div class="composer">
                            <input
                                prop:value=move || draft.get()
                                on:input=move |ev| set_draft.set(event_target_value(&ev))
                                on:keydown=move |ev| if ev.key() == "Enter" { send_preview(); }
                                placeholder="Написать сообщение..."
                            />
                            <button class="send-button" on:click=move |_| send_preview() aria-label="Отправить">"↑"</button>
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
                        <div class="feature-line"><span>"⌁"</span><div><strong>"Сквозное шифрование"</strong><small>"MLS будет подключён на серверном этапе"</small></div></div>
                        <div class="feature-line"><span>"◉"</span><div><strong>"Аудио и видео"</strong><small>"WebRTC модуль запланирован"</small></div></div>
                        <div class="feature-line"><span>"▧"</span><div><strong>"Медиа и стикеры"</strong><small>"Защищённое хранилище запланировано"</small></div></div>
                    </div>
                    <div class="build-card"><span class="build-indicator"></span><div><strong>"Rust engine"</strong><small>"Frontend scaffold · v0.2"</small></div></div>
                </aside>
            </section>

            <div class="toast" role="status">{move || notice.get()}</div>

            {move || if show_call.get() {
                view! { <div class="modal-backdrop"><div class="modal-card">
                    <button class="modal-close" on:click=move |_| set_show_call.set(false)>"×"</button>
                    <div class="call-orb">"m"</div><p class="eyebrow">"MOVO CALL"</p><h2>"Звонки скоро появятся"</h2>
                    <p class="muted">"Подключим WebRTC, TURN и сквозное шифрование медиапотока. Пока это только интерфейс."</p>
                    <button class="primary-button" on:click=move |_| set_show_call.set(false)>"Понятно"</button>
                </div></div> }.into_any()
            } else { ().into_any() }}

            {move || if show_stickers.get() {
                view! { <div class="sticker-popover">
                    <div class="sticker-head"><strong>"Стикеры"</strong><button class="subtle-button" on:click=move |_| set_show_stickers.set(false)>"×"</button></div>
                    <div class="sticker-grid"><button>"🐝"</button><button>"🦊"</button><button>"🐸"</button><button>"🌙"</button><button>"🪐"</button><button>"🫧"</button></div>
                    <small>"Демо-панель. Свои наборы добавим позже."</small>
                </div> }.into_any()
            } else { ().into_any() }}
        </main>
    }
}
