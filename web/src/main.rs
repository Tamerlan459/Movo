use leptos::prelude::*;

#[component]
fn App() -> impl IntoView {
    view! {
        <main class="shell">
            <section class="welcome">
                <div class="brand">"Movo"</div>
                <h1>"Общение без лишнего шума."</h1>
                <p>"Новая версия Movo на Rust. Сейчас поднимаем независимую инфраструктуру."</p>
                <button class="google-login" disabled>"Вход через Google появится после настройки OAuth"</button>
                <small>"Сообщения будут защищены сквозным шифрованием."</small>
            </section>
        </main>
    }
}

fn main() {
    mount_to_body(App);
}
