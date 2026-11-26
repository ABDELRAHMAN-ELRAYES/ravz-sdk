#pragma once

#include <cstddef>
#include <string>
#include <string_view>
#include <utility>

#if __has_include("ravz_ffi.h")
#include "ravz_ffi.h"
#else
#include "../../../bindings/ffi/include/ravz_ffi.h"
#endif

namespace ravz {

/**
 * RAII wrapper around Rust-allocated RavzOwnedBuffer (`FFI-002`).
 * Guarantees deterministic release via `ravz_buffer_free` across all return and
 * exception paths.
 */
class UniqueRavzBuffer {
 public:
  UniqueRavzBuffer() = default;
  explicit UniqueRavzBuffer(RavzOwnedBuffer raw) noexcept : buf_(raw) {}

  UniqueRavzBuffer(const UniqueRavzBuffer&) = delete;
  UniqueRavzBuffer& operator=(const UniqueRavzBuffer&) = delete;

  UniqueRavzBuffer(UniqueRavzBuffer&& other) noexcept : buf_(other.buf_) {
    other.buf_.ptr = nullptr;
    other.buf_.len = 0;
    other.buf_.cap = 0;
  }

  UniqueRavzBuffer& operator=(UniqueRavzBuffer&& other) noexcept {
    if (this != &other) {
      reset();
      buf_ = other.buf_;
      other.buf_.ptr = nullptr;
      other.buf_.len = 0;
      other.buf_.cap = 0;
    }
    return *this;
  }

  ~UniqueRavzBuffer() { reset(); }

  void reset() noexcept {
    if (buf_.ptr != nullptr || buf_.cap > 0) {
      ravz_buffer_free(buf_);
      buf_.ptr = nullptr;
      buf_.len = 0;
      buf_.cap = 0;
    }
  }

  RavzOwnedBuffer* out_ptr() noexcept {
    reset();
    return &buf_;
  }

  std::string_view as_view() const noexcept {
    if (buf_.ptr == nullptr || buf_.len == 0) {
      return std::string_view{};
    }
    return std::string_view(reinterpret_cast<const char*>(buf_.ptr), buf_.len);
  }

  std::string to_string() const { return std::string(as_view()); }

 private:
  RavzOwnedBuffer buf_{nullptr, 0, 0};
};

/**
 * RAII owner around `RavzEditorHandle*` guaranteeing `ravz_editor_destroy` once
 * and only once.
 */
class UniqueEditorHandle {
 public:
  UniqueEditorHandle() = default;
  explicit UniqueEditorHandle(RavzEditorHandle* handle) noexcept
      : handle_(handle) {}

  UniqueEditorHandle(const UniqueEditorHandle&) = delete;
  UniqueEditorHandle& operator=(const UniqueEditorHandle&) = delete;

  UniqueEditorHandle(UniqueEditorHandle&& other) noexcept
      : handle_(other.handle_) {
    other.handle_ = nullptr;
  }

  UniqueEditorHandle& operator=(UniqueEditorHandle&& other) noexcept {
    if (this != &other) {
      reset();
      handle_ = other.handle_;
      other.handle_ = nullptr;
    }
    return *this;
  }

  ~UniqueEditorHandle() { reset(); }

  void reset(RavzEditorHandle* next = nullptr) noexcept {
    if (handle_ != nullptr) {
      ravz_editor_destroy(handle_);
    }
    handle_ = next;
  }

  RavzEditorHandle* get() const noexcept { return handle_; }
  RavzEditorHandle** out_ptr() noexcept {
    reset();
    return &handle_;
  }

  explicit operator bool() const noexcept { return handle_ != nullptr; }

 private:
  RavzEditorHandle* handle_{nullptr};
};

}  // namespace ravz
