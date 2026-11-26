#if __has_include(<jni.h>) && __has_include(<jsi/jsi.h>)
#include <jni.h>
#include <jsi/jsi.h>
#if __has_include("TurboModuleSpec.h")
#include "TurboModuleSpec.h"
#else
#include "../../../cpp/TurboModuleSpec.h"
#endif

extern "C" JNIEXPORT jboolean JNICALL
Java_com_ravzsdk_RavzSdkModule_nativeInstallJsi(
    JNIEnv* /*env*/,
    jobject /*thiz*/,
    jlong jsiRuntimePtr) {
  if (jsiRuntimePtr == 0) {
    return JNI_FALSE;
  }
  auto* runtime = reinterpret_cast<facebook::jsi::Runtime*>(jsiRuntimePtr);
  return ravz::RavzSdkTurboModuleSpec::install(*runtime) ? JNI_TRUE : JNI_FALSE;
}
#endif
