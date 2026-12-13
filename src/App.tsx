import { useEffect, useMemo, useState } from 'react'
import { onAuthStateChanged, signInWithPopup, signOut, type User } from 'firebase/auth'
import {
  addDoc, collection, doc, getDocs, onSnapshot, orderBy, query,
  serverTimestamp, setDoc, updateDoc, where, type Timestamp
} from 'firebase/firestore'
import {
  Search, Plus, MoreHorizontal, Phone, Video, Smile, Paperclip,
  Mic, Send, ArrowLeft, CheckCheck, Image, Settings, LogOut,
  MessageCircle, Users, Sparkles, X
} from 'lucide-react'
import { auth, db, googleProvider } from './firebase'

type Message = { id: string; senderId: string; text: string; createdAt?: Timestamp }
type Chat = {
  id: string
  name: string
  message: string
  time: string
  avatar: string
  color: string
  online?: boolean
  members: string[]
  updatedAt?: Timestamp
}

const colors = ['#d9c7ff', '#b9e5d7', '#ffd9b5', '#c7dafa', '#f7c5d8']
const timeLabel = (value?: Timestamp) => value?.toDate().toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' }) ?? 'Сейчас'

export default function App() {
  const [user, setUser] = useState<User | null>(auth.currentUser)
  const [chats, setChats] = useState<Chat[]>([])
  const [activeId, setActiveId] = useState('')
  const [messages, setMessages] = useState<Message[]>([])
  const [draft, setDraft] = useState('')
  const [queryText, setQueryText] = useState('')
  const [mobileChat, setMobileChat] = useState(false)
  const [showProfile, setShowProfile] = useState(false)
  const [notice, setNotice] = useState('')

  useEffect(() => onAuthStateChanged(auth, async current => {
    setUser(current)
    if (current) {
      await setDoc(doc(db, 'profiles', current.uid), {
        uid: current.uid,
        email: current.email?.toLowerCase() ?? '',
        displayName: current.displayName ?? 'Movo user',
        photoURL: current.photoURL ?? '',
        updatedAt: serverTimestamp(),
      }, { merge: true })
    } else {
      setChats([])
      setMessages([])
      setActiveId('')
    }
  }), [])

  useEffect(() => {
    if (!user) return
    const q = query(collection(db, 'chats'), where('members', 'array-contains', user.uid))
    return onSnapshot(q, snapshot => {
      const next = snapshot.docs.map(item => {
        const data = item.data()
        const otherUid = (data.members as string[]).find(id => id !== user.uid) ?? user.uid
        const name = data.memberNames?.[otherUid] ?? 'Новый собеседник'
        return {
          id: item.id,
          name,
          message: data.lastMessage ?? 'Начните общение',
          time: timeLabel(data.updatedAt),
          avatar: name[0]?.toUpperCase() ?? 'M',
          color: colors[Math.abs(item.id.length) % colors.length],
          members: data.members as string[],
          updatedAt: data.updatedAt as Timestamp | undefined,
        }
      }).sort((a, b) => (b.updatedAt?.toMillis() ?? 0) - (a.updatedAt?.toMillis() ?? 0))
      setChats(next)
      setActiveId(current => current && next.some(chat => chat.id === current) ? current : next[0]?.id ?? '')
    }, error => setNotice('Ошибка загрузки чатов: ' + error.message))
  }, [user])

  useEffect(() => {
    if (!user || !activeId) {
      setMessages([])
      return
    }
    const q = query(collection(db, 'chats', activeId, 'messages'), orderBy('createdAt', 'asc'))
    return onSnapshot(q, snapshot => {
      setMessages(snapshot.docs.map(item => ({ id: item.id, ...item.data() } as Message)))
    }, error => setNotice('Ошибка загрузки сообщений: ' + error.message))
  }, [user, activeId])

  const active = chats.find(chat => chat.id === activeId)
  const visibleChats = useMemo(
    () => chats.filter(chat => chat.name.toLowerCase().includes(queryText.toLowerCase())),
    [chats, queryText]
  )

  async function login() {
    try {
      await signInWithPopup(auth, googleProvider)
      setNotice('')
    } catch (error) {
      setNotice('Не удалось войти: ' + (error instanceof Error ? error.message : 'ошибка Google'))
    }
  }

  async function logout() {
    await signOut(auth)
    setShowProfile(false)
  }

  async function sendMessage() {
    const text = draft.trim()
    if (!text || !user || !activeId) return
    setDraft('')
    try {
      await addDoc(collection(db, 'chats', activeId, 'messages'), {
        senderId: user.uid,
        text,
        createdAt: serverTimestamp(),
      })
      await updateDoc(doc(db, 'chats', activeId), {
        lastMessage: text,
        updatedAt: serverTimestamp(),
      })
    } catch (error) {
      setDraft(text)
      setNotice('Не удалось отправить сообщение: ' + (error instanceof Error ? error.message : 'ошибка базы'))
    }
  }

  async function newChat() {
    if (!user) {
      setNotice('Сначала войди через Google.')
      return
    }
    const email = window.prompt('Введи Google-почту собеседника')
    if (!email?.trim()) return
    const normalizedEmail = email.trim().toLowerCase()
    if (normalizedEmail === user.email?.toLowerCase()) {
      setNotice('Это твой собственный аккаунт.')
      return
    }
    try {
      const result = await getDocs(query(collection(db, 'profiles'), where('email', '==', normalizedEmail)))
      if (result.empty) {
        setNotice('Пользователь пока не входил в Movo. Попроси его сначала войти через Google.')
        return
      }
      const other = result.docs[0].data()
      const members = [user.uid, other.uid].sort()
      const id = members.join('_')
      const names = {
        [user.uid]: user.displayName ?? user.email ?? 'Я',
        [other.uid]: other.displayName ?? normalizedEmail,
      }
      await setDoc(doc(db, 'chats', id), {
        members,
        memberNames: names,
        lastMessage: 'Чат создан. Напиши привет!',
        updatedAt: serverTimestamp(),
        createdAt: serverTimestamp(),
      }, { merge: true })
      setActiveId(id)
      setMobileChat(true)
      setNotice('')
    } catch (error) {
      setNotice('Не удалось создать чат: ' + (error instanceof Error ? error.message : 'ошибка базы'))
    }
  }

  return (
    <main className="app-shell">
      <aside className={`sidebar ${mobileChat ? 'hide-mobile' : ''}`}>
        <div className="brand-row">
          <div className="brand-mark"><MessageCircle size={22} fill="currentColor" /></div>
          <span className="brand-name">movo</span><span className="brand-beta">BETA</span>
          <button className="icon-button sidebar-more" aria-label="Дополнительно"><MoreHorizontal /></button>
        </div>
        <div className="search-box"><Search size={18} /><input value={queryText} onChange={e => setQueryText(e.target.value)} placeholder="Поиск чатов" /><kbd>⌘ K</kbd></div>
        <div className="section-heading"><span>СООБЩЕНИЯ</span><button className="icon-button small" onClick={newChat} aria-label="Новый чат"><Plus size={18} /></button></div>
        <div className="chat-list">
          {visibleChats.map(chat => (
            <button key={chat.id} className={`chat-row ${activeId === chat.id ? 'selected' : ''}`} onClick={() => { setActiveId(chat.id); setMobileChat(true) }}>
              <div className="avatar-wrap"><div className="avatar" style={{ background: chat.color }}>{chat.avatar}</div></div>
              <div className="chat-copy"><div className="chat-top"><strong>{chat.name}</strong><time>{chat.time}</time></div><div className="chat-bottom"><span>{chat.message}</span></div></div>
            </button>
          ))}
          {visibleChats.length === 0 && <div className="empty-search">{user ? 'Пока нет чатов. Нажми +, чтобы начать.' : 'Войди, чтобы увидеть чаты.'}</div>}
        </div>
        <div className="sidebar-footer">
          <button className="profile-button" onClick={() => setShowProfile(!showProfile)}>
            <div className="avatar self-avatar">{user?.displayName?.[0] ?? 'M'}</div>
            <div className="profile-copy"><strong>{user?.displayName ?? 'Гость Movo'}</strong><span>{user?.email ?? 'Не выполнен вход'}</span></div><MoreHorizontal size={19} />
          </button>
          {showProfile && <div className="profile-menu">{user ? <button onClick={logout}><LogOut size={16} /> Выйти</button> : <button onClick={login}><Sparkles size={16} /> Войти через Google</button>}<button onClick={() => setNotice('Настройки аккаунта скоро появятся.')}><Settings size={16} /> Настройки</button></div>}
        </div>
      </aside>

      <section className={`conversation ${mobileChat ? 'show-mobile' : ''}`}>
        <header className="conversation-header">
          <button className="icon-button back-button" onClick={() => setMobileChat(false)} aria-label="Назад"><ArrowLeft /></button>
          {active && <><div className="avatar header-avatar" style={{ background: active.color }}>{active.avatar}</div><div className="header-person"><strong>{active.name}</strong><span>Чат Movo</span></div></>}
          <div className="header-actions"><button className="icon-button" aria-label="Аудиозвонок" onClick={() => setNotice('Звонки подключим позже.')}><Phone /></button><button className="icon-button" aria-label="Видеозвонок" onClick={() => setNotice('Видеозвонки подключим позже.')}><Video /></button><button className="icon-button" aria-label="Ещё"><MoreHorizontal /></button></div>
        </header>
        <div className="message-area">
          {!user ? <div className="empty-search">Войди через Google, чтобы пользоваться Movo.</div> : !active ? <div className="empty-search">У тебя пока нет чатов. Нажми + и введи почту собеседника.</div> : <>
            <div className="date-divider"><span>Сообщения</span></div>
            {messages.map(message => <div key={message.id} className={`message-line ${message.senderId === user.uid ? 'mine' : ''}`}><div className={`bubble ${message.senderId === user.uid ? 'my-bubble' : ''}`}><p>{message.text}</p><div className="bubble-meta"><time>{timeLabel(message.createdAt)}</time>{message.senderId === user.uid && <CheckCheck size={15} />}</div></div></div>)}
            {messages.length === 0 && <div className="empty-search">Начни разговор первым сообщением.</div>}
            <div className="encryption-note"><Sparkles size={14} /> Сообщения синхронизируются через Firebase</div>
          </>}
        </div>
        <div className="composer-wrap"><div className="composer">
          <button className="icon-button attach-button" aria-label="Прикрепить файл" onClick={() => setNotice('Загрузка файлов будет следующим этапом.')}><Paperclip /></button>
          <input value={draft} onChange={e => setDraft(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') void sendMessage() }} placeholder={user && active ? 'Написать сообщение...' : 'Сначала войди и открой чат'} disabled={!user || !active} />
          <button className="icon-button" aria-label="Стикеры" onClick={() => setNotice('Стикеры добавим следующим этапом.')}><Smile /></button>
          <button className="icon-button" aria-label="Изображение" onClick={() => setNotice('Отправка изображений будет следующим этапом.')}><Image /></button>
          {draft.trim() ? <button className="send-button" onClick={() => void sendMessage()} aria-label="Отправить"><Send size={19} /></button> : <button className="icon-button mic-button" aria-label="Голосовое сообщение" onClick={() => setNotice('Голосовые сообщения добавим следующим этапом.')}><Mic /></button>}
        </div><div className="composer-hint">Enter — отправить <span>·</span> Movo для общения без границ</div></div>
      </section>

      <aside className="info-panel">
        <div className="info-top"><span>ПРОСТРАНСТВО</span><button className="icon-button"><MoreHorizontal /></button></div>
        <div className="hero-orb"><div className="orb-core"><MessageCircle size={42} /></div><span className="orb-star star-one">✦</span><span className="orb-star star-two">✧</span></div>
        <h2>Общение ближе.</h2><p className="info-description">Твои люди. Твои разговоры. В одном месте.</p>
        <div className="feature-list">
          <div><span className="feature-icon"><MessageCircle size={18} /></span><span><strong>Сообщения</strong><small>Общайся в реальном времени</small></span></div>
          <div><span className="feature-icon"><Mic size={18} /></span><span><strong>Голосовые</strong><small>Говори, а не только печатай</small></span></div>
          <div><span className="feature-icon"><Users size={18} /></span><span><strong>Свои люди</strong><small>Личные чаты по почте</small></span></div>
        </div>
        <div className="login-card"><div className="login-card-icon"><Sparkles size={18} /></div><strong>{user ? 'Ты в Movo' : 'Начни с Google'}</strong><p>{user ? user.email : 'Войди, чтобы синхронизировать чаты на всех устройствах.'}</p><button className="google-button" onClick={() => void login()}><span className="google-g">G</span>{user ? 'Аккаунт подключён' : 'Продолжить с Google'}</button></div>
        <div className="info-footer">Movo <span>•</span> Сделано для общения</div>
      </aside>
      {notice && <div className="toast" role="status">{notice}<button onClick={() => setNotice('')} aria-label="Закрыть"><X size={16} /></button></div>}
    </main>
  )
}
