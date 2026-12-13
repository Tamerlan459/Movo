import { initializeApp } from 'firebase/app'
import { getAuth, GoogleAuthProvider } from 'firebase/auth'
import { getFirestore } from 'firebase/firestore'
import { getStorage } from 'firebase/storage'

const config = {
  apiKey: 'AIzaSyBEt20r6Vr2znaOo-Lhcjlo_rFAjMxYjNw',
  authDomain: 'movo-adf1a.firebaseapp.com',
  projectId: 'movo-adf1a',
  storageBucket: 'movo-adf1a.firebasestorage.app',
  messagingSenderId: '1028743654254',
  appId: '1:1028743654254:web:ccf9d51d987da8980d6f7f',
  measurementId: 'G-QK0908R7BJ',
}

export const firebaseReady = true
export const app = initializeApp(config)
// getAuth uses Firebase's standard browser persistence (local storage) by default.
export const auth = getAuth(app)
export const db = getFirestore(app)
export const storage = getStorage(app)
export const googleProvider = new GoogleAuthProvider()
