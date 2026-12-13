import { useMemo, useState } from 'react'
import { signInWithPopup, signOut } from 'firebase/auth'
import {
  Search, Plus, MoreHorizontal, Phone, Video, Smile, Paperclip,
  Mic, Send, ArrowLeft, CheckCheck, Image, Settings, LogOut,
  MessageCircle, Users, Sparkles, X
} from 'lucide-react'
import { auth, googleProvider, firebaseReady } from './firebase'

type Message = { from: 'them' | 'me'; text: string; time: string }

type Chat = {
  id: number
  name: string
  message: string
  time: string
  avatar: string
  color: string
  online?: boolean
  unread?: number
}

const initialChats: Chat[] = [
  { id: 1, name: 'Alex Morgan', message: 'Отправил тебе фотки 📸', time: '12:42', avatar: 'A', color: '#d9c7ff', online: true, unread: 2 },
  { id: 2, name: 'Design Team', message: 'Mia: новый макет уже готов', time: '11:58', avatar: 'D', color: '#b9e5d7', unread: 4 },
  { id: 3, name: 'Sofia Chen', message: 'Хахаха, это реально смешно 😂', time: '10:31', avatar: 'S', color: '#ffd9b5', online: true },
  { id: 4, name: 'Jordan Lee', message: 'Увидимся завтра!', time: 'Вчера', avatar: 'J', color: '#c7dafa' },
  { id: 5, name: 'Movo Community', message: 'Добро пожаловать в Movo!', time: 'Вт', avatar: 'M', color: '#f7c5d8' },
]

const initialMessages: Record<number, { from: 'them' | 'me'; text: string; time: string }[]> = {
  1: [
    { from: 'them', text: 'Привет! Как дела?', time: '12:36' },
    { from: 'me', text: 'Всё отлично! Работаю над новым проектом 🚀', time: '12:38' },
    { from: 'them', text: 'Отправил тебе фотки 📸', time: '12:42' },
  ],
  2: [
    { from: 'them', text: 'Команда, как продвигается дизайн?', time: '11:50' },
    { from: 'me', text: 'Уже почти готово. Скоро покажу!', time: '11:54' },
    { from: 'them', text: 'Mia: новый макет уже готов', time: '11:58' },
  ],
  3: [{ from: 'them', text: 'Хахаха, это реально смешно 😂', time: '10:31' }],
  4: [{ from: 'them', text: 'Увидимся завтра!', time: 'Вчера' }],
  5: [{ from: 'them', text: 'Добро пожаловать в Movo!', time: 'Вт' }],
}

export default function App() {
  const [chats, setChats] = useState(initialChats)
  const [activeId, setActiveId] = useState(1)
  const [messages, setMessages] = useState<Record<number, Message[]>>(initialMessages)
  const [draft, setDraft] = useState('')
  const [query, setQuery] = useState('')
  const [mobileChat, setMobileChat] = useState(false)
  const [showProfile, setShowProfile] = useState(false)
  const [user, setUser] = useState(auth?.currentUser ?? null)
  const [notice, setNotice] = useState('')

  const active = chats.find(chat => chat.id === activeId) ?? chats[0]
  const visibleChats = useMemo(
    () => chats.filter(chat => chat.name.toLowerCase().includes(query.toLowerCase())),
    [chats, query]
  )
  const activeMessages = messages[activeId] ?? []

  async function login() {
    if (!auth) {
      setNotice('Вход появится после подключения Firebase. Сейчас это демонстрационный режим.')
      return
    }
    try {
      const result = await signInWithPopup(auth, googleProvider)
      setUser(result.user)
      setNotice('')
    } catch {
      setNotice('Не удалось войти через Google. Проверь настройки Firebase.')
    }
  }

  async function logout() {
    if (auth) await signOut(auth)
    setUser(null)
    setShowProfile(false)
  }

  function sendMessage() {
    const text = draft.trim()
    if (!text) return
    setMessages(prev => ({
      ...prev,
      [activeId]: [...(prev[activeId] ?? []), { from: 'me', text, time: new Date().toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' }) }],
    }))
    setChats(prev => prev.map(chat => chat.id === activeId ? { ...chat, message: text, time: 'Сейчас' } : chat))
    setDraft('')
  }

  function newChat() {
    const name = window.prompt('Имя нового чата')
    if (!name?.trim()) return
    const id = Date.now()
    const chat = { id, name: name.trim(), message: 'Новый чат', time: 'Сейчас', avatar: name.trim()[0].toUpperCase(), color: '#d7d2fa', online: true }
    setChats(prev => [chat, ...prev])
    setMessages(prev => ({ ...prev, [id]: [] }))
    setActiveId(id)
    setMobileChat(true)
  }

  return (
    <main className="app-shell">
      <aside className={`sidebar ${mobileChat ? 'hide-mobile' : ''}`}>
        <div className="brand-row">
          <div className="brand-mark"><MessageCircle size={22} fill="currentColor" /></div>
          <span className="brand-name">movo</span>
          <span className="brand-beta">BETA</span>
          <button className="icon-button sidebar-more" aria-label="Дополнительно"><MoreHorizontal /></button>
        </div>
        <div className="search-box">
          <Search size={18} />
          <input value={query} onChange={e => setQuery(e.target.value)} placeholder="Поиск" />
          <kbd>⌘ K</kbd>
        </div>
        <div className="section-heading">
          <span>СООБЩЕНИЯ</span>
          <button className="icon-button small" onClick={newChat} aria-label="Новый чат"><Plus size={18} /></button>
        </div>
        <div className="chat-list">
          {visibleChats.map(chat => (
            <button key={chat.id} className={`chat-row ${activeId === chat.id ? 'selected' : ''}`} onClick={() => { setActiveId(chat.id); setMobileChat(true) }}>
              <div className="avatar-wrap">
                <div className="avatar" style={{ background: chat.color }}>{chat.avatar}</div>
                {chat.online && <span className="online-dot" />}
              </div>
              <div className="chat-copy">
                <div className="chat-top"><strong>{chat.name}</strong><time>{chat.time}</time></div>
                <div className="chat-bottom"><span>{chat.message}</span>{chat.unread && <b className="unread">{chat.unread}</b>}</div>
              </div>
            </button>
          ))}
          {visibleChats.length === 0 && <div className="empty-search">Ничего не найдено</div>}
        </div>
        <div className="sidebar-footer">
          <button className="profile-button" onClick={() => setShowProfile(!showProfile)}>
            <div className="avatar self-avatar">{user?.displayName?.[0] ?? 'T'}</div>
            <div className="profile-copy"><strong>{user?.displayName ?? 'Гость Movo'}</strong><span>{user?.email ?? 'Демонстрационный режим'}</span></div>
            <MoreHorizontal size={19} />
          </button>
          {showProfile && <div className="profile-menu">
            {user ? <button onClick={logout}><LogOut size={16} /> Выйти</button> : <button onClick={login}><Sparkles size={16} /> Войти через Google</button>}
            <button onClick={() => setNotice('Настройки аккаунта появятся после подключения Firebase.')}><Settings size={16} /> Настройки</button>
          </div>}
        </div>
      </aside>

      <section className={`conversation ${mobileChat ? 'show-mobile' : ''}`}>
        <header className="conversation-header">
          <button className="icon-button back-button" onClick={() => setMobileChat(false)} aria-label="Назад"><ArrowLeft /></button>
          <div className="avatar header-avatar" style={{ background: active.color }}>{active.avatar}</div>
          <div className="header-person"><strong>{active.name}</strong><span>{active.online ? 'в сети' : 'был(а) недавно'}</span></div>
          <div className="header-actions">
            <button className="icon-button" aria-label="Аудиозвонок" onClick={() => setNotice('Звонки подключим на следующем этапе.')}><Phone /></button>
            <button className="icon-button" aria-label="Видеозвонок" onClick={() => setNotice('Видеозвонки подключим на следующем этапе.')}><Video /></button>
            <button className="icon-button" aria-label="Ещё"><MoreHorizontal /></button>
          </div>
        </header>

        <div className="message-area">
          <div className="date-divider"><span>Сегодня</span></div>
          {activeMessages.map((message, index) => (
            <div key={index} className={`message-line ${message.from === 'me' ? 'mine' : ''}`}>
              <div className={`bubble ${message.from === 'me' ? 'my-bubble' : ''}`}>
                <p>{message.text}</p>
                <div className="bubble-meta"><time>{message.time}</time>{message.from === 'me' && <CheckCheck size={15} />}</div>
              </div>
            </div>
          ))}
          <div className="encryption-note"><Sparkles size={14} /> Это демонстрация интерфейса Movo</div>
        </div>

        <div className="composer-wrap">
          <div className="composer">
            <button className="icon-button attach-button" aria-label="Прикрепить файл" onClick={() => setNotice('Отправка файлов появится после подключения хранилища.')}><Paperclip /></button>
            <input value={draft} onChange={e => setDraft(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') sendMessage() }} placeholder="Написать сообщение..." />
            <button className="icon-button" aria-label="Стикеры" onClick={() => setNotice('Стикеры добавим следующим этапом.')}><Smile /></button>
            <button className="icon-button" aria-label="Изображение" onClick={() => setNotice('Отправка изображений появится после подключения хранилища.')}><Image /></button>
            {draft.trim() ? <button className="send-button" onClick={sendMessage} aria-label="Отправить"><Send size={19} /></button> : <button className="icon-button mic-button" aria-label="Голосовое сообщение" onClick={() => setNotice('Голосовые сообщения добавим следующим этапом.')}><Mic /></button>}
          </div>
          <div className="composer-hint">Enter — отправить <span>·</span> Movo для общения без границ</div>
        </div>
      </section>

      <aside className="info-panel">
        <div className="info-top"><span>ПРОСТРАНСТВО</span><button className="icon-button"><MoreHorizontal /></button></div>
        <div className="hero-orb"><div className="orb-core"><MessageCircle size={42} /></div><span className="orb-star star-one">✦</span><span className="orb-star star-two">✧</span></div>
        <h2>Общение ближе.</h2>
        <p className="info-description">Твои люди. Твои разговоры. В одном месте.</p>
        <div className="feature-list">
          <div><span className="feature-icon"><MessageCircle size={18} /></span><span><strong>Сообщения</strong><small>Общайся в реальном времени</small></span></div>
          <div><span className="feature-icon"><Mic size={18} /></span><span><strong>Голосовые</strong><small>Говори, а не только печатай</small></span></div>
          <div><span className="feature-icon"><Users size={18} /></span><span><strong>Свои люди</strong><small>Группы и личные чаты</small></span></div>
        </div>
        <div className="login-card">
          <div className="login-card-icon"><Sparkles size={18} /></div>
          <strong>{user ? 'Ты в Movo' : 'Начни с Google'}</strong>
          <p>{user ? user.email : 'Войди, чтобы в будущем синхронизировать свои чаты на всех устройствах.'}</p>
          <button className="google-button" onClick={login}><span className="google-g">G</span>{user ? 'Аккаунт подключён' : 'Продолжить с Google'}</button>
          {!firebaseReady && <small className="setup-note">Требуется настройка Firebase</small>}
        </div>
        <div className="info-footer">Movo <span>•</span> Сделано для общения</div>
      </aside>

      {notice && <div className="toast" role="status">{notice}<button onClick={() => setNotice('')} aria-label="Закрыть"><X size={16} /></button></div>}
    </main>
  )
}