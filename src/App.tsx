import { useEffect, useMemo, useState } from 'react'
import { onAuthStateChanged, signInWithPopup, signInWithEmailAndPassword, createUserWithEmailAndPassword, sendPasswordResetEmail, verifyPasswordResetCode, confirmPasswordReset, signOut, type User } from 'firebase/auth'
import {
  arrayUnion, collection, deleteField, doc, getDoc, getDocs, onSnapshot, query,
  serverTimestamp, setDoc, updateDoc, where, writeBatch, type Timestamp
} from 'firebase/firestore'
import {
  Search, Plus, MoreHorizontal, Phone, Video, Smile,
  Mic, Send, ArrowLeft, Check, CheckCheck, Image, Settings, LogOut,
  MessageCircle, Users, Sparkles, X
} from 'lucide-react'
import { auth, db, googleProvider } from './firebase'
import { decryptForUser, encryptForMembers, getDeviceIdentity } from './e2ee'
import P2PFileTransfer from './P2PFileTransfer'

type Message = { id: string; senderId: string; text: string; ciphertext?: string; iv?: string; wrappedKeys?: Record<string, { iv: string; ciphertext: string }>; senderPublicKey?: string; readBy?: string[]; createdAt?: Timestamp }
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
  const [activeNews, setActiveNews] = useState(false)
  const [newsPosts, setNewsPosts] = useState<Array<{ id: string; text: string; createdAt?: Timestamp }>>([])
  const [newsDraft, setNewsDraft] = useState('')
  const [publishingNews, setPublishingNews] = useState(false)
  const [e2eeDeviceMatchesProfile, setE2eeDeviceMatchesProfile] = useState(true)
  const [activeId, setActiveId] = useState('')
  const [messages, setMessages] = useState<Message[]>([])
  const [activeOnline, setActiveOnline] = useState(false)
  const [activeOnlineUntil, setActiveOnlineUntil] = useState(0)
  const [draft, setDraft] = useState('')
  const [queryText, setQueryText] = useState('')
  const [mobileChat, setMobileChat] = useState(false)
  const [showProfile, setShowProfile] = useState(false)
  const [notice, setNotice] = useState('')
  const [dialog, setDialog] = useState<'new-chat' | 'nickname' | null>(null)
  const [dialogValue, setDialogValue] = useState('')
  const [profileNickname, setProfileNickname] = useState('')
  const [savingDialog, setSavingDialog] = useState(false)
  const [authMode, setAuthMode] = useState<'login' | 'register'>('login')
  const [authEmail, setAuthEmail] = useState('')
  const [authPassword, setAuthPassword] = useState('')
  const [authBusy, setAuthBusy] = useState(false)
  const [resetCode, setResetCode] = useState('')
  const [resetPasswordValue, setResetPasswordValue] = useState('')
  const [resetPasswordAgain, setResetPasswordAgain] = useState('')
  const [resetChecking, setResetChecking] = useState(false)
  const [resetReady, setResetReady] = useState(false)

  useEffect(() => {
    const params = new URLSearchParams(window.location.search)
    const code = params.get('oobCode')
    if (params.get('mode') !== 'resetPassword' || !code) return
    setResetCode(code)
    setResetChecking(true)
    verifyPasswordResetCode(auth, code).then(() => setResetReady(true)).catch(() => setNotice('Ссылка сброса недействительна или уже использована. Запроси новое письмо.')).finally(() => setResetChecking(false))
  }, [])

  useEffect(() => onAuthStateChanged(auth, async current => {
    setUser(current)
    if (current) {
      const identity = await getDeviceIdentity()
      const profileRef = doc(db, 'profiles', current.uid)
      const existing = await getDoc(profileRef)
      const existingPublicKey = existing.exists() ? existing.data().e2eePublicKey : undefined
      const savedPublicKey = typeof existingPublicKey === 'string' ? existingPublicKey : identity.publicKey
      const deviceKeyMatchesProfile = savedPublicKey === identity.publicKey
      setE2eeDeviceMatchesProfile(deviceKeyMatchesProfile)
      if (!deviceKeyMatchesProfile) {
        setNotice('Ключ этого устройства не совпадает с ключом аккаунта. Старые сообщения защищены, но отправка временно отключена. Открой Movo на устройстве, где переписка расшифровывается.')
      }
      const savedNickname = existing.exists() ? (existing.data().username ?? current.displayName ?? 'Movo user') : (current.displayName ?? 'Movo user')
      setProfileNickname(savedNickname)
      await setDoc(profileRef, {
        uid: current.uid,
        email: deleteField(),
        onlineUntil: deleteField(),
        lastSeenAt: deleteField(),
        username: savedNickname,
        usernameLower: savedNickname.trim().toLowerCase(),
        e2eePublicKey: savedPublicKey,
        displayName: current.displayName ?? 'Movo user',
        photoURL: current.photoURL ?? '',
        updatedAt: serverTimestamp(),
      }, { merge: true })
    } else {
      setProfileNickname('')
      setChats([])
      setMessages([])
      setActiveId('')
    }
  }), [])

  useEffect(() => {
    if (!user) { setNewsPosts([]); return }
    return onSnapshot(collection(db, 'officialNews'), snapshot => {
      const posts = snapshot.docs.map(item => ({ id: item.id, text: String(item.data().text ?? ''), createdAt: item.data().createdAt as Timestamp | undefined }))
      posts.sort((a, b) => (b.createdAt?.toMillis() ?? 0) - (a.createdAt?.toMillis() ?? 0))
      setNewsPosts(posts)
    }, error => setNotice('Ошибка загрузки новостей: ' + error.message))
  }, [user])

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
    const q = query(collection(db, 'chats', activeId, 'messages'))
    let alive = true
    let newestSnapshot = 0
    const unsubscribe = onSnapshot(q, async snapshot => {
      const snapshotVersion = ++newestSnapshot
      try {
        const identity = await getDeviceIdentity()
        const decrypted = await Promise.all(snapshot.docs.map(async item => {
          const data = item.data() as Omit<Message, 'id'>
          if (data.ciphertext && data.iv && data.wrappedKeys && data.senderPublicKey) {
            try {
              const text = await decryptForUser(data as Required<Pick<Message, 'ciphertext' | 'iv' | 'wrappedKeys' | 'senderPublicKey'>>, user.uid, identity.privateKey)
              return { id: item.id, ...data, text } as Message
            } catch {
              return { id: item.id, ...data, text: '🔒 Не удалось расшифровать на этом устройстве' } as Message
            }
          }
          return { id: item.id, ...data, text: data.text ?? 'Старое незашифрованное сообщение' } as Message
        }))
        decrypted.sort((a, b) => (a.createdAt?.toMillis() ?? 0) - (b.createdAt?.toMillis() ?? 0))
        // Расшифровка может завершиться не по порядку. Не даём старому
        // snapshot перезаписать более свежий список сообщений.
        if (alive && snapshotVersion === newestSnapshot) setMessages(decrypted)
        if (!alive || snapshotVersion !== newestSnapshot) return
        const unread = snapshot.docs.filter(item => {
          const data = item.data()
          return data.senderId !== user.uid && !(Array.isArray(data.readBy) && data.readBy.includes(user.uid))
        })
        await Promise.all(unread.map(item => updateDoc(item.ref, { readBy: arrayUnion(user.uid) }).catch(() => undefined)))
      } catch (error) {
        if (alive) setNotice('Ошибка ключа шифрования: ' + (error instanceof Error ? error.message : 'неизвестная ошибка'))
      }
    }, error => setNotice('Ошибка загрузки сообщений: ' + error.message))
    return () => { alive = false; unsubscribe() }
  }, [user, activeId])

  const active = chats.find(chat => chat.id === activeId)
  const otherMemberId = active?.members.find(id => id !== user?.uid)
  useEffect(() => {
    if (!user) return
    const publishPresence = () => void setDoc(doc(db, 'presence', user.uid), {
      onlineUntil: Date.now() + 65000,
      lastSeenAt: serverTimestamp(),
    }, { merge: true })
    publishPresence()
    const timer = window.setInterval(publishPresence, 20000)
    return () => {
      window.clearInterval(timer)
      void setDoc(doc(db, 'profiles', user.uid), { onlineUntil: Date.now(), lastSeenAt: serverTimestamp() }, { merge: true })
    }
  }, [user])

  useEffect(() => {
    if (!user || !otherMemberId) {
      setActiveOnline(false)
      setActiveOnlineUntil(0)
      return
    }
    return onSnapshot(doc(db, 'presence', otherMemberId), snapshot => {
      const data = snapshot.data()
      const until = typeof data?.onlineUntil === 'number' ? data.onlineUntil : 0
      setActiveOnlineUntil(until)
      setActiveOnline(until > Date.now())
    }, () => { setActiveOnline(false); setActiveOnlineUntil(0) })
  }, [user, otherMemberId])

  useEffect(() => {
    const refreshPresence = () => setActiveOnline(activeOnlineUntil > Date.now())
    refreshPresence()
    const timer = window.setInterval(refreshPresence, 5000)
    return () => window.clearInterval(timer)
  }, [activeOnlineUntil])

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

  async function emailLogin(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (authBusy) return
    setAuthBusy(true)
    try {
      if (authMode === 'register') await createUserWithEmailAndPassword(auth, authEmail.trim(), authPassword)
      else await signInWithEmailAndPassword(auth, authEmail.trim(), authPassword)
      setNotice('')
    } catch (error) {
      const code = (error as { code?: string }).code
      const messages: Record<string, string> = {
        'auth/invalid-email': 'Проверь адрес электронной почты.',
        'auth/user-not-found': 'Аккаунт не найден. Зарегистрируйся.',
        'auth/wrong-password': 'Неверный пароль.',
        'auth/email-already-in-use': 'Не удалось создать аккаунт. Если адрес уже зарегистрирован, попробуй войти.',
        'auth/weak-password': 'Пароль должен содержать минимум 6 символов.',
        'auth/invalid-credential': 'Неверная почта или пароль.',
        'auth/operation-not-allowed': 'В Firebase ещё не включён вход по почте и паролю.',
      }
      setNotice(messages[code ?? ''] ?? (error instanceof Error ? error.message : 'Ошибка входа'))
    } finally { setAuthBusy(false) }
  }

  async function saveNewPassword(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (resetPasswordValue.length < 6) { setNotice('Пароль должен содержать минимум 6 символов.'); return }
    if (resetPasswordValue !== resetPasswordAgain) { setNotice('Пароли не совпадают.'); return }
    if (authBusy || !resetCode) return
    setAuthBusy(true)
    try {
      await confirmPasswordReset(auth, resetCode, resetPasswordValue)
      window.history.replaceState({}, '', window.location.pathname)
      setResetCode('')
      setResetReady(false)
      setResetPasswordValue('')
      setResetPasswordAgain('')
      setAuthMode('login')
      setNotice('Пароль успешно изменён. Теперь войди с новым паролем.')
    } catch (error) {
      const code = (error as { code?: string }).code
      setNotice(code === 'auth/weak-password' ? 'Пароль слишком простой. Используй минимум 6 символов.' : 'Не удалось изменить пароль. Запроси новую ссылку сброса.')
    } finally { setAuthBusy(false) }
  }

  async function resetPassword() {
    const email = authEmail.trim()
    if (!email) {
      setNotice('Сначала введи свою почту.')
      return
    }
    if (authBusy) return
    setAuthBusy(true)
    try {
      await sendPasswordResetEmail(auth, email)
      setNotice('Если аккаунт с таким адресом существует, письмо для сброса отправлено. Проверь входящие и папку «Спам».')
    } catch (error) {
      const code = (error as { code?: string }).code
      const messages: Record<string, string> = {
        'auth/invalid-email': 'Проверь адрес электронной почты.',
        'auth/user-not-found': 'Если аккаунт с таким адресом существует, письмо для сброса отправлено. Проверь входящие и папку «Спам».',
        'auth/too-many-requests': 'Слишком много попыток. Попробуй позже.',
        'auth/operation-not-allowed': 'В Firebase не включён вход по почте и паролю.',
      }
      setNotice(messages[code ?? ''] ?? (error instanceof Error ? error.message : 'Не удалось отправить письмо'))
    } finally { setAuthBusy(false) }
  }

  async function logout() {
    await signOut(auth)
    setShowProfile(false)
  }

  async function publishNews() {
    const text = newsDraft.trim()
    if (!text || !user || publishingNews || user.uid !== '2TygVIVLwAO38ENxWSz5nnNHLdT2') return
    setPublishingNews(true)
    try {
      // Post and cooldown are committed atomically. Firestore rules enforce
      // the cooldown, so bypassing this UI cannot flood the official channel.
      const batch = writeBatch(db)
      const postRef = doc(collection(db, 'officialNews'))
      const rateLimitRef = doc(db, 'newsRateLimits', user.uid)
      batch.set(postRef, {
        authorId: user.uid,
        authorName: 'Movo',
        text,
        createdAt: serverTimestamp(),
      })
      batch.set(rateLimitRef, {
        lastPublishedAt: serverTimestamp(),
        nextAllowedAt: Date.now() + 60000,
      })
      await batch.commit()
      setNewsDraft('')
      setNotice('Официальная новость опубликована.')
    } catch (error) {
      setNotice('Не удалось опубликовать новость: ' + (error instanceof Error ? error.message : 'ошибка базы'))
    } finally {
      setPublishingNews(false)
    }
  }

  async function sendMessage() {
    const text = draft.trim()
    if (!text || !user || !activeId || !active) return
    if (!e2eeDeviceMatchesProfile) {
      setNotice('Отправка отключена: восстанови исходное устройство с ключом шифрования аккаунта.')
      return
    }
    try {
      const identity = await getDeviceIdentity()
      const publicKeys: Record<string, string> = {}
      for (const uid of active.members) {
        const profile = await getDoc(doc(db, 'profiles', uid))
        const key = profile.exists() ? profile.data().e2eePublicKey : undefined
        if (typeof key !== 'string' || !key) {
          throw new Error('Участнику чата нужно открыть Movo, чтобы создать ключ шифрования.')
        }
        publicKeys[uid] = key
      }
      const encrypted = await encryptForMembers(text, active.members, publicKeys, user.uid, identity.privateKey)
      const batch = writeBatch(db)
      const messageRef = doc(collection(db, 'chats', activeId, 'messages'))
      batch.set(messageRef, {
        senderId: user.uid,
        readBy: [user.uid],
        ...encrypted,
        createdAt: serverTimestamp(),
      })
      batch.update(doc(db, 'chats', activeId), {
        lastMessage: '🔒 Зашифрованное сообщение',
        updatedAt: serverTimestamp(),
      })
      batch.set(doc(db, 'messageRateLimits', user.uid), {
        lastSentAt: serverTimestamp(),
        nextAllowedAt: Date.now() + 1000,
      })
      await batch.commit()
      // Очищаем только отправленный текст; новый ввод пользователя не трогаем.
      setDraft(current => current === text ? '' : current)
    } catch (error) {
      const code = (error as { code?: string }).code
      const detail = code === 'permission-denied'
        ? 'Подожди секунду перед следующим сообщением или проверь доступ к чату.'
        : error instanceof Error ? error.message : 'ошибка базы'
      setNotice('Не удалось отправить: ' + detail)
    }
  }

  function openNewChat() {
    if (!user) {
      setNotice('Сначала войди через Google.')
      return
    }
    setDialogValue('')
    setDialog('new-chat')
  }

  async function submitDialog() {
    const value = dialogValue.trim()
    if (!value || !user || savingDialog) return
    setSavingDialog(true)
    try {
      const normalized = value.toLowerCase()
      if (dialog === 'nickname') {
        if (value.length < 3 || value.length > 24) {
          setNotice('Ник должен содержать от 3 до 24 символов.')
          return
        }
        const matches = await getDocs(query(collection(db, 'profiles'), where('usernameLower', '==', normalized)))
        if (matches.docs.some(item => item.id !== user.uid)) {
          setNotice('Этот ник уже занят. Выбери другой.')
          return
        }
        await setDoc(doc(db, 'profiles', user.uid), { username: value, usernameLower: normalized, updatedAt: serverTimestamp() }, { merge: true })
        setProfileNickname(value)
        setDialog(null)
        setNotice('Никнейм обновлён.')
      } else {
        if (normalized === profileNickname.toLowerCase()) {
          setNotice('Это твой собственный ник.')
          return
        }
        const result = await getDocs(query(collection(db, 'profiles'), where('usernameLower', '==', normalized)))
        if (result.empty) {
          setNotice('Такого пользователя нет. Проверь никнейм.')
          return
        }
        const other = result.docs[0].data()
        const members = [user.uid, other.uid].sort()
        const id = members.join('_')
        const chatRef = doc(db, 'chats', id)
        const existingChat = await getDoc(chatRef)
        if (!existingChat.exists()) {
          await setDoc(chatRef, {
            members,
            memberNames: {
              [user.uid]: profileNickname || user.displayName || 'Я',
              [other.uid]: other.username || other.displayName || 'Movo user',
            },
            lastMessage: 'Чат создан. Напиши привет!',
            updatedAt: serverTimestamp(),
            createdAt: serverTimestamp(),
          })
        }
        setActiveId(id)
        setMobileChat(true)
        setDialog(null)
        setNotice('')
      }
    } catch (error) {
      setNotice('Не удалось выполнить действие: ' + (error instanceof Error ? error.message : 'ошибка базы'))
    } finally {
      setSavingDialog(false)
    }
  }

  if (resetCode) {
    return (
      <main className="auth-wall">
        <section className="auth-wall-card reset-card">
          <div className="auth-wall-logo"><MessageCircle size={27} fill="currentColor" /></div>
          <span className="auth-wall-brand">movo <small>BETA</small></span>
          <div className="auth-wall-orb"><Sparkles size={30} /></div>
          <h1>Новый пароль</h1>
          <p>Придумай пароль для своего аккаунта Movo.</p>
          {resetChecking ? <div className="reset-status">Проверяем ссылку…</div> : resetReady ? <form className="email-auth-form reset-form" onSubmit={saveNewPassword}>
            <input type="password" required minLength={6} autoComplete="new-password" value={resetPasswordValue} onChange={e => setResetPasswordValue(e.target.value)} placeholder="Новый пароль" />
            <input type="password" required minLength={6} autoComplete="new-password" value={resetPasswordAgain} onChange={e => setResetPasswordAgain(e.target.value)} placeholder="Повтори новый пароль" />
            <button className="email-auth-submit" type="submit" disabled={authBusy}>{authBusy ? 'Сохраняем…' : 'Сохранить пароль'}</button>
          </form> : <div className="reset-status reset-invalid">Ссылка недействительна или устарела. Вернись ко входу и запроси новое письмо.</div>}
          {notice && <div className="auth-error">{notice}</div>}
          {!resetChecking && <button className="auth-mode-switch" onClick={() => { window.history.replaceState({}, '', window.location.pathname); setResetCode(''); setResetReady(false); setNotice('') }}>Вернуться ко входу</button>}
          <small className="auth-wall-foot">Безопасное восстановление аккаунта</small>
        </section>
      </main>
    )
  }

  if (!user) {
    return (
      <main className="auth-wall">
        <div className="auth-wall-card">
          <div className="auth-wall-logo"><MessageCircle size={27} fill="currentColor" /></div>
          <span className="auth-wall-brand">movo <small>BETA</small></span>
          <div className="auth-wall-orb"><Sparkles size={30} /></div>
          <h1>Общение ближе.</h1>
          <p>Войди через Google или почту. Гостевого доступа нет.</p>
          <button className="auth-wall-button" onClick={() => void login()}><span>G</span> Продолжить с Google</button>
          <div className="auth-divider"><span>или по почте</span></div>
          <form className="email-auth-form" onSubmit={emailLogin}>
            <input type="email" required autoComplete="email" value={authEmail} onChange={e => setAuthEmail(e.target.value)} placeholder="Электронная почта" />
            <input type="password" required minLength={6} autoComplete={authMode === 'register' ? 'new-password' : 'current-password'} value={authPassword} onChange={e => setAuthPassword(e.target.value)} placeholder="Пароль (минимум 6 символов)" />
            <button className="email-auth-submit" type="submit" disabled={authBusy}>{authBusy ? 'Подождите…' : authMode === 'register' ? 'Создать аккаунт' : 'Войти по почте'}</button>
          </form>
          {authMode === 'login' && <button type="button" className="forgot-password" onClick={() => void resetPassword()} disabled={authBusy}>Забыли пароль?</button>}
          <button className="auth-mode-switch" onClick={() => setAuthMode(authMode === 'login' ? 'register' : 'login')}>{authMode === 'login' ? 'Нет аккаунта? Зарегистрироваться' : 'Уже есть аккаунт? Войти'}</button>
          {notice && <div className="auth-error">{notice}</div>}
          <small className="auth-wall-foot">Защищённый вход · Без гостевых аккаунтов</small>
        </div>
      </main>
    )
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
        <button className={`news-channel-row ${activeNews ? 'selected' : ''}`} onClick={() => { setActiveNews(true); setActiveId(''); setMobileChat(true) }}>
          <span className="news-channel-avatar"><MessageCircle size={20} /><Check size={12} className="news-verified-check" /></span>
          <span className="news-channel-copy"><strong>Новости <Check size={13} /></strong><small>Официальный канал Movo</small></span>
        </button>
        <div className="section-heading"><span>СООБЩЕНИЯ</span><button className="icon-button small" onClick={openNewChat} aria-label="Новый чат"><Plus size={18} /></button></div>
        <div className="chat-list">
          {visibleChats.map(chat => (
            <button key={chat.id} className={`chat-row ${activeId === chat.id ? 'selected' : ''}`} onClick={() => { setActiveNews(false); setActiveId(chat.id); setMobileChat(true) }}>
              <div className="avatar-wrap"><div className="avatar" style={{ background: chat.color }}>{chat.avatar}</div></div>
              <div className="chat-copy"><div className="chat-top"><strong>{chat.name}</strong><time>{chat.time}</time></div><div className="chat-bottom"><span>{chat.message}</span></div></div>
            </button>
          ))}
          {visibleChats.length === 0 && <div className="empty-search">{user ? 'Пока нет чатов. Нажми +, чтобы начать.' : 'Войди, чтобы увидеть чаты.'}</div>}
        </div>
        <div className="sidebar-footer">
          <button className="profile-button" onClick={() => setShowProfile(!showProfile)}>
            <div className="avatar self-avatar">{user.displayName?.[0] ?? profileNickname?.[0] ?? 'M'}</div>
            <div className="profile-copy"><strong>{user.displayName ?? profileNickname}</strong><span>{'@' + (profileNickname || user.displayName || 'movo-user')}</span></div><MoreHorizontal size={19} />
          </button>
          {showProfile && <div className="profile-menu"><button onClick={logout}><LogOut size={16} /> Выйти</button><button onClick={() => { setDialogValue(profileNickname || user?.displayName || ''); setDialog('nickname'); setShowProfile(false) }}><Settings size={16} /> Настройки</button></div>}
        </div>
      </aside>

      <section className={`conversation ${mobileChat ? 'show-mobile' : ''}`}>
        <header className="conversation-header">
          <button className="icon-button back-button" onClick={() => setMobileChat(false)} aria-label="Назад"><ArrowLeft /></button>
          {activeNews ? <><div className="news-channel-avatar news-header-avatar"><MessageCircle size={20} /><Check size={12} className="news-verified-check" /></div><div className="header-person"><strong>Новости <span className="verified-inline"><Check size={13} /></span></strong><span className="news-subtitle">Официальный канал Movo</span></div></> : active && <><div className="avatar header-avatar" style={{ background: active.color }}>{active.avatar}</div><div className="header-person"><strong>{active.name}</strong><span className={activeOnline ? 'presence-online' : 'presence-offline'}><i />{activeOnline ? 'В сети' : 'Не в сети'}</span></div></>}
          <div className="header-actions"><button className="icon-button" aria-label="Аудиозвонок" onClick={() => setNotice('Звонки подключим позже.')}><Phone /></button><button className="icon-button" aria-label="Видеозвонок" onClick={() => setNotice('Видеозвонки подключим позже.')}><Video /></button><button className="icon-button" aria-label="Ещё"><MoreHorizontal /></button></div>
        </header>
        <div className="message-area">
          {!user ? <div className="empty-search">Войди через Google, чтобы пользоваться Movo.</div> : activeNews ? <div className="news-feed">
            <div className="news-welcome"><span className="news-channel-avatar"><MessageCircle size={23} /><Check size={13} className="news-verified-check" /></span><strong>Новости Movo</strong><span className="verified-pill"><Check size={12} /> Официально</span><p>Объявления и обновления от менеджера Movo.</p></div>
            {newsPosts.map(post => <article className="news-post" key={post.id}><div className="news-post-author"><span className="news-mini-avatar"><MessageCircle size={14} /></span><strong>Movo <span className="verified-inline"><Check size={12} /></span></strong><small>{timeLabel(post.createdAt)}</small></div><p>{post.text}</p></article>)}
            {newsPosts.length === 0 && <div className="empty-search">Пока новостей нет. Здесь появятся официальные объявления.</div>}
          </div> : !active ? <div className="empty-search">У тебя пока нет чатов. Нажми + и введи ник собеседника.</div> : <>
            <div className="date-divider"><span>Сообщения</span></div>
            {messages.map(message => <div key={message.id} className={`message-line ${message.senderId === user.uid ? 'mine' : ''}`}><div className={`bubble ${message.senderId === user.uid ? 'my-bubble' : ''}`}><p>{message.text}</p><div className="bubble-meta"><time>{timeLabel(message.createdAt)}</time>{message.senderId === user.uid && <span className={`read-status ${message.readBy?.some(id => id !== user.uid) ? 'is-read' : 'is-sent'}`} title={message.readBy?.some(id => id !== user.uid) ? 'Прочитано' : 'Не прочитано'}>{message.readBy?.some(id => id !== user.uid) ? <CheckCheck size={17} /> : <Check size={17} />}</span>}</div></div></div>)}
            {messages.length === 0 && <div className="empty-search">Начни разговор первым сообщением.</div>}
            <div className="encryption-note"><Sparkles size={14} /> Сквозное шифрование AES-256-GCM · ECDH P-256</div>
          </>}
        </div>
        {activeNews && user?.uid === '2TygVIVLwAO38ENxWSz5nnNHLdT2' ? <div className="news-composer-wrap"><textarea value={newsDraft} onChange={e => setNewsDraft(e.target.value)} placeholder="Написать официальную новость…" maxLength={4000} /><button className="send-button" disabled={!newsDraft.trim() || publishingNews} onClick={() => void publishNews()} aria-label="Опубликовать новость">{publishingNews ? '…' : <Send size={18} />}</button></div> : !activeNews && <div className="composer-wrap"><div className="composer">
          {user && <P2PFileTransfer userId={user.uid} chatId={active?.id ?? ''} otherId={otherMemberId ?? ''} otherName={active?.name ?? 'собеседник'} />}
          <input value={draft} onChange={e => setDraft(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') void sendMessage() }} placeholder={user && active ? 'Написать сообщение...' : 'Сначала войди и открой чат'} disabled={!user || !active} />
          <button className="icon-button" aria-label="Стикеры" onClick={() => setNotice('Стикеры добавим следующим этапом.')}><Smile /></button>
          <button className="icon-button" aria-label="Изображение" onClick={() => setNotice('Отправка изображений будет следующим этапом.')}><Image /></button>
          {draft.trim() ? <button className="send-button" onClick={() => void sendMessage()} aria-label="Отправить"><Send size={19} /></button> : <button className="icon-button mic-button" aria-label="Голосовое сообщение" onClick={() => setNotice('Голосовые сообщения добавим следующим этапом.')}><Mic /></button>}
        </div><div className="composer-hint">Enter — отправить <span>·</span> Movo для общения без границ</div></div>}
      </section>

      <aside className="info-panel">
        <div className="info-top"><span>ПРОСТРАНСТВО</span><button className="icon-button"><MoreHorizontal /></button></div>
        <div className="hero-orb"><div className="orb-core"><MessageCircle size={42} /></div><span className="orb-star star-one">✦</span><span className="orb-star star-two">✧</span></div>
        <h2>Общение ближе.</h2><p className="info-description">Твои люди. Твои разговоры. В одном месте.</p>
        <div className="feature-list">
          <div><span className="feature-icon"><MessageCircle size={18} /></span><span><strong>Сообщения</strong><small>Общайся в реальном времени</small></span></div>
          <div><span className="feature-icon"><Mic size={18} /></span><span><strong>Голосовые</strong><small>Говори, а не только печатай</small></span></div>
          <div><span className="feature-icon"><Users size={18} /></span><span><strong>Свои люди</strong><small>Находи людей по никнейму</small></span></div>
        </div>
        <div className="login-card"><div className="login-card-icon"><Sparkles size={18} /></div><strong>{user ? 'Ты в Movo' : 'Начни с Google'}</strong><p>{user ? 'Твой профиль виден по никнейму, почта скрыта.' : 'Войди, чтобы синхронизировать чаты на всех устройствах.'}</p><button className="google-button" onClick={() => void login()}><span className="google-g">G</span>{user ? 'Аккаунт подключён' : 'Продолжить с Google'}</button></div>
        <div className="info-footer">Movo <span>•</span> Сделано для общения</div>
      </aside>
      {dialog && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) setDialog(null) }}>
        <form className="movo-modal" onSubmit={e => { e.preventDefault(); void submitDialog() }}>
          <button type="button" className="modal-close" onClick={() => setDialog(null)} aria-label="Закрыть"><X size={18} /></button>
          <div className="modal-icon">{dialog === 'new-chat' ? <MessageCircle size={23} /> : <Sparkles size={23} />}</div>
          <span className="modal-eyebrow">{dialog === 'new-chat' ? 'НОВОЕ ОБЩЕНИЕ' : 'ТВОЙ ПРОФИЛЬ'}</span>
          <h2>{dialog === 'new-chat' ? 'Найти человека' : 'Твой никнейм'}</h2>
          <p>{dialog === 'new-chat' ? 'Введи уникальный ник собеседника. Почта останется скрытой.' : 'Так тебя будут находить в Movo. Почта другим пользователям не показывается.'}</p>
          <label htmlFor="movo-nickname">{dialog === 'new-chat' ? 'Ник собеседника' : 'Твой ник'}</label>
          <div className="nickname-input"><span>@</span><input id="movo-nickname" autoFocus value={dialogValue} onChange={e => setDialogValue(e.target.value)} placeholder="например, tamerlan" maxLength={24} /></div>
          <div className="modal-actions"><button type="button" className="modal-cancel" onClick={() => setDialog(null)}>Отмена</button><button type="submit" className="modal-submit" disabled={!dialogValue.trim() || savingDialog}>{savingDialog ? 'Сохраняю…' : dialog === 'new-chat' ? 'Найти' : 'Сохранить'}</button></div>
        </form>
      </div>}
      {notice && <div className="toast" role="status">{notice}<button onClick={() => setNotice('')} aria-label="Закрыть"><X size={16} /></button></div>}
    </main>
  )
}
