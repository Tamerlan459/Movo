import { useEffect, useRef, useState } from 'react'
import { addDoc, collection, deleteDoc, doc, getDocs, onSnapshot, query, serverTimestamp, updateDoc, where, writeBatch } from 'firebase/firestore'
import { Paperclip, X, Download, Check, LoaderCircle } from 'lucide-react'
import { db } from './firebase'

type Session = { id: string; chatId: string; from: string; to: string; fileName: string; fileType: string; fileSize: number; status: string; offer: RTCSessionDescriptionInit; answer?: RTCSessionDescriptionInit; expiresAt: number }
const MAX_SIZE = 100 * 1024 * 1024
const CHUNK = 48 * 1024
const rtcConfig: RTCConfiguration = { iceServers: [{ urls: ['stun:stun.l.google.com:19302', 'stun:stun1.l.google.com:19302'] }] }
const sizeLabel = (n: number) => n < 1024 ? n + ' Б' : n < 1048576 ? (n / 1024).toFixed(1) + ' КБ' : (n / 1048576).toFixed(1) + ' МБ'

export default function P2PFileTransfer({ userId, chatId, otherId, otherName }: { userId: string; chatId: string; otherId: string; otherName: string }) {
  const picker = useRef<HTMLInputElement>(null)
  const peer = useRef<RTCPeerConnection | null>(null)
  const dataChannel = useRef<RTCDataChannel | null>(null)
  const stops = useRef<Array<() => void>>([])
  const chunks = useRef<ArrayBuffer[]>([])
  const received = useRef(0)
  const [incoming, setIncoming] = useState<Session[]>([])
  const [status, setStatus] = useState('')
  const [progress, setProgress] = useState(0)
  const [error, setError] = useState('')

  function closePeer() {
    stops.current.forEach(stop => stop())
    stops.current = []
    dataChannel.current?.close()
    peer.current?.close()
    dataChannel.current = null
    peer.current = null
  }

  useEffect(() => {
    let alive = true
    const cleanupExpired = async (sessionId: string) => {
      try {
        for (const path of ['offerCandidates', 'answerCandidates']) {
          const candidates = await getDocs(collection(db, 'p2pSessions', sessionId, path))
          await Promise.all(candidates.docs.map(item => deleteDoc(item.ref)))
        }
        await deleteDoc(doc(db, 'p2pSessions', sessionId))
      } catch { /* Session may already have been removed by the other participant. */ }
    }
    const stopIncoming = onSnapshot(query(collection(db, 'p2pSessions'), where('to', '==', userId)), snap => {
      const now = Date.now()
      const sessions = snap.docs.map(d => ({ id: d.id, ...d.data() } as Session))
      sessions.filter(s => typeof s.expiresAt === 'number' && s.expiresAt <= now).forEach(s => void cleanupExpired(s.id))
      if (alive) setIncoming(sessions.filter(s => s.expiresAt > now && s.chatId === chatId && s.from === otherId && s.status === 'offered'))
    }, () => setError('Не удалось проверить входящие передачи.'))
    const stopOutgoing = onSnapshot(query(collection(db, 'p2pSessions'), where('from', '==', userId)), snap => {
      const now = Date.now()
      snap.docs.forEach(d => { const data = d.data(); if (typeof data.expiresAt === 'number' && data.expiresAt <= now) void cleanupExpired(d.id) })
    }, () => undefined)
    return () => { alive = false; stopIncoming(); stopOutgoing() }
  }, [userId, chatId, otherId])

  useEffect(() => () => closePeer(), [])

  function listenCandidates(sessionId: string, side: 'offer' | 'answer', connection: RTCPeerConnection) {
    const path = side === 'offer' ? 'offerCandidates' : 'answerCandidates'
    const stop = onSnapshot(collection(db, 'p2pSessions', sessionId, path), snap => {
      snap.docChanges().forEach(change => {
        if (change.type === 'added') {
          void connection.addIceCandidate(new RTCIceCandidate(change.doc.data().candidate as RTCIceCandidateInit)).catch(() => undefined)
        }
      })
    })
    stops.current.push(stop)
  }

  function publishCandidates(sessionId: string, side: 'offer' | 'answer', connection: RTCPeerConnection) {
    const path = side === 'offer' ? 'offerCandidates' : 'answerCandidates'
    connection.onicecandidate = event => {
      if (!event.candidate) return
      void addDoc(collection(db, 'p2pSessions', sessionId, path), {
        candidate: event.candidate.toJSON(), createdAt: serverTimestamp(),
      }).catch(() => setError('Не удалось передать сетевые данные соединения.'))
    }
  }

  function receiveOn(channel: RTCDataChannel, fileName: string, fileType: string, fileSize: number) {
    dataChannel.current = channel
    channel.binaryType = 'arraybuffer'
    chunks.current = []
    received.current = 0
    channel.onmessage = event => {
      if (!(event.data instanceof ArrayBuffer)) return
      chunks.current.push(event.data)
      received.current += event.data.byteLength
      setProgress(Math.min(100, Math.round(received.current / fileSize * 100)))
      if (received.current >= fileSize) {
        const blob = new Blob(chunks.current, { type: fileType || 'application/octet-stream' })
        const url = URL.createObjectURL(blob)
        const link = document.createElement('a')
        link.href = url
        link.download = fileName
        document.body.appendChild(link)
        link.click()
        link.remove()
        window.setTimeout(() => URL.revokeObjectURL(url), 60000)
        setProgress(100)
        setStatus('Файл получен: ' + fileName)
        channel.close()
      }
    }
    channel.onclose = () => {
      if (received.current > 0 && received.current < fileSize) setError('Передача прервалась: ' + sizeLabel(received.current) + ' из ' + sizeLabel(fileSize) + '.')
    }
  }

  async function sendFile(file: File) {
    if (!otherId || !chatId) return
    if (!file.size) { setError('Пустой файл отправить нельзя.'); return }
    if (file.size > MAX_SIZE) { setError('Максимальный размер файла — 100 МБ.'); return }
    closePeer()
    setError('')
    setProgress(0)
    setStatus('Создаём P2P-соединение…')
    try {
      const connection = new RTCPeerConnection(rtcConfig)
      peer.current = connection
      const channel = connection.createDataChannel('movo-file', { ordered: true })
      dataChannel.current = channel
      channel.binaryType = 'arraybuffer'
      const offer = await connection.createOffer()
      const session = doc(collection(db, 'p2pSessions'))
      const rateLimit = doc(db, 'p2pRateLimits', userId)
      const batch = writeBatch(db)
      batch.set(session, {
        chatId, from: userId, to: otherId,
        fileName: file.name.slice(0, 255),
        fileType: (file.type || 'application/octet-stream').slice(0, 128),
        fileSize: file.size, status: 'offered', offer, createdAt: serverTimestamp(), expiresAt: Date.now() + 10 * 60 * 1000,
      })
      batch.set(rateLimit, {
        lastCreatedAt: serverTimestamp(),
        nextAllowedAt: Date.now() + 30000,
      })
      await batch.commit()
      publishCandidates(session.id, 'offer', connection)
      await connection.setLocalDescription(offer)
      const stop = onSnapshot(doc(db, 'p2pSessions', session.id), async snap => {
        const answer = snap.data()?.answer as RTCSessionDescriptionInit | undefined
        if (!answer || connection.remoteDescription) return
        try {
          await connection.setRemoteDescription(new RTCSessionDescription(answer))
          listenCandidates(session.id, 'answer', connection)
          setStatus('Соединение установлено. Отправляем файл…')
        } catch { setError('Не удалось установить P2P-соединение.') }
      })
      stops.current.push(stop)
      connection.onconnectionstatechange = () => {
        if (connection.connectionState === 'failed' || connection.connectionState === 'disconnected') {
          setError('Прямое соединение недоступно в этой сети. Попробуйте другую сеть.')
        }
      }
      channel.onopen = async () => {
        setStatus('Отправляем ' + file.name)
        channel.bufferedAmountLowThreshold = 256 * 1024
        let offset = 0
        try {
          while (offset < file.size && channel.readyState === 'open') {
            if (channel.bufferedAmount > 1024 * 1024) {
              await new Promise<void>(resolve => channel.addEventListener('bufferedamountlow', () => resolve(), { once: true }))
            }
            const part = await file.slice(offset, Math.min(offset + CHUNK, file.size)).arrayBuffer()
            channel.send(part)
            offset += part.byteLength
            setProgress(Math.round(offset / file.size * 100))
          }
          if (offset === file.size) setStatus('Файл отправлен: ' + file.name)
        } catch { setError('Передача прервалась. Проверьте соединение.') }
      }
      setStatus('Ожидаем, пока ' + otherName + ' примет файл…')
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Не удалось начать передачу.')
      setStatus('')
      closePeer()
    }
  }

  async function accept(session: Session) {
    closePeer()
    setError('')
    setProgress(0)
    setStatus('Подключаемся к отправителю…')
    try {
      const connection = new RTCPeerConnection(rtcConfig)
      peer.current = connection
      connection.ondatachannel = event => receiveOn(event.channel, session.fileName, session.fileType, session.fileSize)
      await connection.setRemoteDescription(new RTCSessionDescription(session.offer))
      listenCandidates(session.id, 'offer', connection)
      publishCandidates(session.id, 'answer', connection)
      const answer = await connection.createAnswer()
      await connection.setLocalDescription(answer)
      await updateDoc(doc(db, 'p2pSessions', session.id), { answer, status: 'accepted', acceptedAt: serverTimestamp() })
      setIncoming(current => current.filter(item => item.id !== session.id))
      setStatus('Ожидаем файл от ' + otherName + '…')
      connection.onconnectionstatechange = () => {
        if (connection.connectionState === 'failed' || connection.connectionState === 'disconnected') setError('P2P-соединение не установлено. Возможно, сеть блокирует прямую передачу.')
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Не удалось принять файл.')
      setStatus('')
      closePeer()
    }
  }

  return <div className="p2p-transfer">
    <input ref={picker} className="p2p-file-input" type="file" onChange={event => {
      const file = event.target.files?.[0]
      if (file) void sendFile(file)
      event.target.value = ''
    }} />
    <button className="icon-button attach-button" aria-label="Отправить файл напрямую" title="Отправить файл по P2P" disabled={!otherId} onClick={() => picker.current?.click()}><Paperclip /></button>
    {incoming.map(item => <div className="p2p-incoming" key={item.id}>
      <div className="p2p-file-icon"><Download size={17} /></div>
      <div className="p2p-file-copy"><strong>{item.fileName}</strong><span>{sizeLabel(item.fileSize)} · напрямую от собеседника</span></div>
      <button className="p2p-accept" onClick={() => void accept(item)}><Check size={15} /> Принять</button>
      <button className="p2p-dismiss" aria-label="Отклонить файл" onClick={() => void deleteDoc(doc(db, 'p2pSessions', item.id)).catch(() => setError('Не удалось отклонить передачу.'))}><X size={16} /></button>
    </div>)}
    {(status || error) && <div className={`p2p-status ${error ? 'has-error' : ''}`}>
      {status && <><LoaderCircle size={14} className="p2p-spinner" /><span>{status}</span>{progress > 0 && <strong>{progress}%</strong>}</>}
      {error && <span>{error}</span>}
      <button aria-label="Скрыть статус" onClick={() => { setStatus(''); setError(''); setProgress(0) }}><X size={14} /></button>
    </div>}
  </div>
}
