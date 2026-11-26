cmake_minimum_required(VERSION 3.18)
project(ravz_rn_jsi LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

set(RAVZ_PKG_DIR "${CMAKE_CURRENT_SOURCE_DIR}/..")
set(RAVZ_CPP_DIR "${RAVZ_PKG_DIR}/cpp")
set(RAVZ_PKG_INCLUDE "${RAVZ_CPP_DIR}/include")
get_filename_component(RAVZ_MONOREPO_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(RAVZ_MONOREPO_INCLUDE "${RAVZ_MONOREPO_ROOT}/bindings/ffi/include")

if(EXISTS "${RAVZ_PKG_INCLUDE}/ravz_ffi.h")
  set(RAVZ_FFI_INCLUDE "${RAVZ_PKG_INCLUDE}")
elseif(EXISTS "${RAVZ_MONOREPO_INCLUDE}/ravz_ffi.h")
  set(RAVZ_FFI_INCLUDE "${RAVZ_MONOREPO_INCLUDE}")
else()
  message(FATAL_ERROR "ravz_ffi.h not found in package cpp/include or monorepo bindings/ffi/include")
endif()

find_library(log-lib log)

set(RAVZ_PREBUILT_SO "${RAVZ_PKG_DIR}/prebuilt/android/${ANDROID_ABI}/libravz_ffi.so")
set(RAVZ_PREBUILT_A "${RAVZ_PKG_DIR}/prebuilt/android/${ANDROID_ABI}/libravz_ffi.a")
set(RAVZ_MONOREPO_SO "${RAVZ_MONOREPO_ROOT}/target/android/${ANDROID_ABI}/release/libravz_ffi.so")
set(RAVZ_MONOREPO_A "${RAVZ_MONOREPO_ROOT}/target/android/${ANDROID_ABI}/release/libravz_ffi.a")

if(DEFINED RAVZ_PREBUILT_LIB AND EXISTS "${RAVZ_PREBUILT_LIB}")
  if("${RAVZ_PREBUILT_LIB}" MATCHES "\\.so$")
    add_library(ravz_ffi SHARED IMPORTED)
  else()
    add_library(ravz_ffi STATIC IMPORTED)
  endif()
  set_target_properties(ravz_ffi PROPERTIES IMPORTED_LOCATION "${RAVZ_PREBUILT_LIB}")
elseif(EXISTS "${RAVZ_PREBUILT_SO}")
  add_library(ravz_ffi SHARED IMPORTED)
  set_target_properties(ravz_ffi PROPERTIES IMPORTED_LOCATION "${RAVZ_PREBUILT_SO}")
elseif(EXISTS "${RAVZ_PREBUILT_A}")
  add_library(ravz_ffi STATIC IMPORTED)
  set_target_properties(ravz_ffi PROPERTIES IMPORTED_LOCATION "${RAVZ_PREBUILT_A}")
elseif(EXISTS "${RAVZ_MONOREPO_SO}")
  add_library(ravz_ffi SHARED IMPORTED)
  set_target_properties(ravz_ffi PROPERTIES IMPORTED_LOCATION "${RAVZ_MONOREPO_SO}")
elseif(EXISTS "${RAVZ_MONOREPO_A}")
  add_library(ravz_ffi STATIC IMPORTED)
  set_target_properties(ravz_ffi PROPERTIES IMPORTED_LOCATION "${RAVZ_MONOREPO_A}")
else()
  message(FATAL_ERROR "No prebuilt libravz_ffi found for ABI ${ANDROID_ABI}")
endif()

add_library(ravz_sdk_jni SHARED
  "${RAVZ_CPP_DIR}/src/editor_host_object.cpp"
  "${RAVZ_CPP_DIR}/src/module_host_object.cpp"
  "${CMAKE_CURRENT_SOURCE_DIR}/src/main/cpp/cpp-adapter.cpp"
)

target_include_directories(ravz_sdk_jni PRIVATE
  "${RAVZ_FFI_INCLUDE}"
  "${RAVZ_CPP_DIR}"
)

target_link_libraries(ravz_sdk_jni
  ravz_ffi
  ${log-lib}
  ReactAndroid::jsi
  ReactAndroid::reactnative
  fbjni::fbjni
)
