#pragma once

#if __has_include(<jsi/jsi.h>)
#include <jsi/jsi.h>
#else
#include "RavzJsiCompat.h"
#endif

#include "RavzJsiHostObject.h"

namespace ravz {

/**
 * TurboModule New-Architecture C++ specification contract for
 * `@ravz/react-native`. Android JNI (`cpp-adapter.cpp`) and iOS
 * (`RavzSdkBridge.mm`) invoke `installRavzSdkJsi` synchronously during
 * TurboModule initialization on the JS thread.
 */
class RavzSdkTurboModuleSpec {
 public:
  static constexpr const char* kModuleName = "RavzSdkModule";

  static bool install(facebook::jsi::Runtime& runtime) {
    installRavzJsi(runtime);
    return true;
  }
};

}  // namespace ravz
