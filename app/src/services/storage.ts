// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Native token storage: expo-secure-store keeps values in the iOS Keychain or
// Android Keystore-backed storage. The web version is storage.web.ts.
import * as SecureStore from 'expo-secure-store';

export const storage = {
  get: (key: string) => SecureStore.getItemAsync(key),
  set: (key: string, value: string) => SecureStore.setItemAsync(key, value),
  remove: (key: string) => SecureStore.deleteItemAsync(key),
};
