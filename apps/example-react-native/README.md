# Ravz SDK Expo Demo (Web Live Bridge + Mobile Dev Client)

Standalone Expo app consuming the locally packed `@ravz/react-native` tarball (`target/release-pkg/ravz-react-native-0.1.0.tgz`).

## Try It Instantly in the Browser (Option B — Web FFI Bridge)

Because `@ravz/react-native` executes Rust core (`libravz_ffi`) via native C++ JSI, Expo Go does not include it. On desktop Linux/macOS, you can test the full interactive editor immediately in Chrome against the compiled host Rust library (`target/host-napi/ravz_napi.node`) via a local HTTP RPC bridge:

```bash
# First build host N-API addon from repo root if not built yet:
./tools/build/build-host.sh

# Then start both the local Rust FFI bridge (127.0.0.1:8787) and Expo Web (http://localhost:8081):
cd apps/example-react-native
npm run web:live
```

Open **http://localhost:8081** to click blocks, type, toggle formatting marks, undo/redo, switch Light/Dark themes, toggle Read-Only Preview, insert custom `tally.metric_card` / `tally.badge` extensions, and test loading 1,000 blocks.

## Features Demonstrated
- Synchronous `NativeModules.RavzSdkModule.install()` on iOS/Android Dev Client, and synchronous `installWebNativeHost()` RPC proxy in Expo Web dev mode
- Interactive `<EditorSurface />` and read-only `<DocumentView />` preview toggle
- Light / Dark custom theme (`tallyLightTheme` / `tallyDarkTheme`)
- Custom block (`tally.metric_card`), custom inline node (`tally.badge`), custom slash command, custom toolbar items, and custom keymap
- 1,000-block mixed document loader (`buildSyntheticDemoDocJson(1000)`) and multilingual RTL/Emoji content

## Running on Android / iOS Device or Emulator

From the monorepo root:

1. Cross-compile the Rust native libraries for mobile targets:
   - **Android (Linux/macOS, NDK r26+ + `rustup`):**
     ```bash
     rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
     export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/<version>"
     ./tools/build/build-android.sh
     ```
   - **iOS (macOS + Xcode 15+):**
     ```bash
     rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
     ./tools/build/build-ios.sh
     ```

2. Pack the React Native tarball and reinstall it into `apps/example-react-native`:
   ```bash
   ./tools/release/pack-react-native.sh
   cd apps/example-react-native
   npm uninstall @ravz/react-native && npm install ../../target/release-pkg/ravz-react-native-0.1.0.tgz
   ```

3. Build & launch the Expo Development Client:
   ```bash
   # Android emulator or USB device
   npx expo run:android

   # iOS Simulator or device (macOS)
   npx expo run:ios
   ```
