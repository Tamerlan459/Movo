# Movo

Movo is a global messaging web app prototype built with React, TypeScript, Vite and Firebase.

## Prototype features

- Responsive chat interface for desktop and mobile
- Demo conversations and local message composer
- Google sign-in integration, ready for Firebase configuration
- Planned Firebase services: Authentication, Cloud Firestore and Storage

## Run locally

```bash
npm install
npm run dev
```

## Firebase setup

1. Create a Firebase project.
2. Add a Web app and copy its config.
3. Enable Google under Authentication → Sign-in method.
4. Create a Cloud Firestore database and Storage bucket.
5. Add the six `VITE_FIREBASE_*` values as GitHub Actions repository secrets or variables and pass them to the build workflow.

Until Firebase is configured, the site runs in demo mode. Messages are local to the current browser and are not synchronized between users.

## GitHub Pages

The workflow in `.github/workflows/pages.yml` builds and deploys the site. In repository Settings → Pages, choose GitHub Actions as the build and deployment source.

Expected URL: https://tamerlan459.github.io/Movo/