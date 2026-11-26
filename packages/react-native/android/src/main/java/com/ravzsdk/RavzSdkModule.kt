package com.ravzsdk

import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod

class RavzSdkModule(reactContext: ReactApplicationContext) :
  ReactContextBaseJavaModule(reactContext) {

  override fun getName(): String = "RavzSdkModule"

  @ReactMethod(isBlockingSynchronousMethod = true)
  fun install(): Boolean {
    val holder = reactApplicationContext.javaScriptContextHolder ?: return false
    val ptr = holder.get()
    if (ptr == 0L) return false
    return nativeInstallJsi(ptr)
  }

  private external fun nativeInstallJsi(jsiRuntimePtr: Long): Boolean

  companion object {
    init {
      System.loadLibrary("ravz_sdk_jni")
    }
  }
}
