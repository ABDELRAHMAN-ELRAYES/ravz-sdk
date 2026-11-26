import { NativeModules } from 'react-native';

export interface NativeJsiStatus {
  readonly installed: boolean;
  readonly detail: string;
}

export function ensureNativeJsiInstalled(): NativeJsiStatus {
  const g = globalThis as { __ravzNative?: unknown };
  if (g.__ravzNative) {
    return { installed: true, detail: 'JSI host already installed' };
  }
  const mod = NativeModules.RavzSdkModule as { install?: () => boolean } | undefined;
  if (!mod || typeof mod.install !== 'function') {
    return {
      installed: false,
      detail:
        'NativeModules.RavzSdkModule is unavailable. Run with an Expo Development Client (`npx expo run:android` or `npx expo run:ios`).',
    };
  }
  const ok = mod.install();
  if (!ok || !g.__ravzNative) {
    return {
      installed: false,
      detail: 'RavzSdkModule.install() returned false or did not bind globalThis.__ravzNative.',
    };
  }
  return { installed: true, detail: 'Installed via RavzSdkModule.install()' };
}
