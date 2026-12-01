# R8 / ProGuard consumer rules shipped inside ravz-core.aar (Phase 4 §14.4, ADR-B05)
# Required so JNA Structure field reflection and callback proxies survive R8 full-mode shrinking.

-keep class com.sun.jna.** { *; }
-dontwarn java.awt.**

-keep class dev.ravz.core.RavzUniffiBridge** { *; }
-keep class dev.ravz.core.internal.** { *; }
-keepclasseswithmembers class * implements com.sun.jna.Structure {
    public *;
}
-keep interface * extends com.sun.jna.Callback {
    *;
}
