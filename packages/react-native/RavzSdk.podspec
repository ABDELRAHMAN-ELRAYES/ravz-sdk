Pod::Spec.new do |s|
  s.name         = "RavzSdk"
  s.version      = "0.1.0"
  s.summary      = "Ravz SDK pure-Rust block editor C-ABI + JSI bridge for React Native"
  s.homepage     = "https://ravz-sdk.dev"
  s.license      = "Apache-2.0 OR MIT"
  s.author       = "Ravz SDK Contributors"
  s.platforms    = { :ios => "14.0" }
  s.source       = { :path => "." }

  s.source_files = [
    "cpp/**/*.{h,cpp}",
    "ios/**/*.{h,m,mm}"
  ]
  s.header_mappings_dir = "."
  s.pod_target_xcconfig = {
    "CLANG_CXX_LANGUAGE_STANDARD" => "c++17",
    "HEADER_SEARCH_PATHS" => "\"$(PODS_TARGET_SRCROOT)/cpp\" \"$(PODS_TARGET_SRCROOT)/cpp/include\"",
    "OTHER_LDFLAGS" => "$(inherited) -lravz_ffi"
  }
  s.vendored_frameworks = "prebuilt/ios/RavzFfi.xcframework"
  s.dependency "React-Core"
  s.dependency "React-jsi"
end
