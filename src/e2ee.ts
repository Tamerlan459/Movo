const DB_NAME = 'movo-e2ee'
const STORE = 'identity'
const KEY_ID = 'device-keypair'

function toBase64(bytes: ArrayBuffer | Uint8Array) {
  const array = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)
  let binary = ''
  for (const byte of array) binary += String.fromCharCode(byte)
  return btoa(binary)
}

function fromBase64(value: string) {
  return Uint8Array.from(atob(value), char => char.charCodeAt(0))
}

function openKeyDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, 1)
    request.onupgradeneeded = () => request.result.createObjectStore(STORE)
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

async function readKeyPair(): Promise<CryptoKeyPair | undefined> {
  const db = await openKeyDb()
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE, 'readonly')
    const request = tx.objectStore(STORE).get(KEY_ID)
    request.onsuccess = () => { db.close(); resolve(request.result as CryptoKeyPair | undefined) }
    request.onerror = () => { db.close(); reject(request.error) }
  })
}

async function saveKeyPair(pair: CryptoKeyPair) {
  const db = await openKeyDb()
  return new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE, 'readwrite')
    tx.objectStore(STORE).put(pair, KEY_ID)
    tx.oncomplete = () => { db.close(); resolve() }
    tx.onerror = () => { db.close(); reject(tx.error) }
  })
}

type DeviceIdentity = { privateKey: CryptoKey; publicKey: string }

// One shared initialization prevents simultaneous callers from generating
// different keypairs and overwriting the device identity during app startup.
let identityPromise: Promise<DeviceIdentity> | null = null

export function getDeviceIdentity(): Promise<DeviceIdentity> {
  if (!globalThis.crypto?.subtle || !globalThis.indexedDB) {
    return Promise.reject(new Error('Этот браузер не поддерживает безопасное хранение ключей. Открой Movo по HTTPS в современном браузере.'))
  }
  if (!identityPromise) {
    identityPromise = (async () => {
      let pair = await readKeyPair()
      if (!pair) {
        pair = await crypto.subtle.generateKey({ name: 'ECDH', namedCurve: 'P-256' }, false, ['deriveKey']) as CryptoKeyPair
        await saveKeyPair(pair)
      }
      const publicBytes = await crypto.subtle.exportKey('raw', pair.publicKey)
      return { privateKey: pair.privateKey, publicKey: toBase64(publicBytes) }
    })().catch(error => {
      identityPromise = null
      throw error
    })
  }
  return identityPromise
}

async function deriveWrappingKey(privateKey: CryptoKey, publicKey: string) {
  const imported = await crypto.subtle.importKey('raw', fromBase64(publicKey), { name: 'ECDH', namedCurve: 'P-256' }, false, [])
  return crypto.subtle.deriveKey(
    { name: 'ECDH', public: imported },
    privateKey,
    { name: 'AES-GCM', length: 256 },
    false,
    ['encrypt', 'decrypt'],
  )
}

export async function encryptForMembers(
  text: string,
  members: string[],
  publicKeys: Record<string, string>,
  ownUid: string,
  privateKey: CryptoKey,
) {
  const contentKey = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, true, ['encrypt', 'decrypt'])
  const contentIv = crypto.getRandomValues(new Uint8Array(12))
  const ciphertext = await crypto.subtle.encrypt(
    { name: 'AES-GCM', iv: contentIv },
    contentKey,
    new TextEncoder().encode(text),
  )
  const rawContentKey = await crypto.subtle.exportKey('raw', contentKey)
  const wrappedKeys: Record<string, { iv: string; ciphertext: string }> = {}
  for (const uid of members) {
    const publicKey = publicKeys[uid]
    if (!publicKey) throw new Error('У собеседника ещё не создан ключ шифрования. Пусть он войдёт в Movo заново.')
    const wrappingKey = await deriveWrappingKey(privateKey, publicKey)
    const wrapIv = crypto.getRandomValues(new Uint8Array(12))
    const wrapped = await crypto.subtle.encrypt({ name: 'AES-GCM', iv: wrapIv }, wrappingKey, rawContentKey)
    wrappedKeys[uid] = { iv: toBase64(wrapIv), ciphertext: toBase64(wrapped) }
  }
  return {
    ciphertext: toBase64(ciphertext),
    iv: toBase64(contentIv),
    wrappedKeys,
    senderPublicKey: publicKeys[ownUid],
    encryption: 'ECDH-P256+A256GCM',
  }
}

export async function decryptForUser(
  message: { ciphertext: string; iv: string; wrappedKeys: Record<string, { iv: string; ciphertext: string }>; senderPublicKey: string },
  uid: string,
  privateKey: CryptoKey,
) {
  const wrapped = message.wrappedKeys?.[uid]
  if (!wrapped) throw new Error('Нет ключа для этого устройства')
  const wrappingKey = await deriveWrappingKey(privateKey, message.senderPublicKey)
  const rawContentKey = await crypto.subtle.decrypt(
    { name: 'AES-GCM', iv: fromBase64(wrapped.iv) },
    wrappingKey,
    fromBase64(wrapped.ciphertext),
  )
  const contentKey = await crypto.subtle.importKey('raw', rawContentKey, { name: 'AES-GCM' }, false, ['decrypt'])
  const plaintext = await crypto.subtle.decrypt(
    { name: 'AES-GCM', iv: fromBase64(message.iv) },
    contentKey,
    fromBase64(message.ciphertext),
  )
  return new TextDecoder().decode(plaintext)
}
