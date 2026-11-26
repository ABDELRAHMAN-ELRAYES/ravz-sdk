#define NAPI_VERSION 8
#include <node_api.h>

#include <atomic>
#include <cstdint>
#include <string>

#include "RavzRaii.h"
#include "ravz_ffi.h"

namespace {

struct NativeEditorWrapper {
  ravz::UniqueEditorHandle handle;
  std::atomic<bool> destroyed{false};

  RavzEditorHandle* live_handle(napi_env env) const {
    if (destroyed.load() || !handle) {
      napi_throw_error(
          env,
          "JSI-HANDLE-DESTROYED",
          "{\"code\":\"JSI-HANDLE-DESTROYED\",\"message\":\"RavzEditor handle already destroyed\"}");
      return nullptr;
    }
    return handle.get();
  }
};

void finalize_editor(napi_env /*env*/, void* data, void* /*hint*/) {
  delete static_cast<NativeEditorWrapper*>(data);
}

bool read_utf8_arg(napi_env env, napi_value val, std::string& out) {
  napi_valuetype t = napi_undefined;
  napi_typeof(env, val, &t);
  if (t != napi_string) {
    napi_throw_type_error(env, "FFI-INVALID-ARG", "Expected UTF-8 string argument");
    return false;
  }
  size_t len = 0;
  napi_get_value_string_utf8(env, val, nullptr, 0, &len);
  out.assign(len, '\0');
  if (len > 0) {
    size_t copied = 0;
    napi_get_value_string_utf8(env, val, out.data(), len + 1, &copied);
  }
  return true;
}

napi_value make_utf8(napi_env env, const ravz::UniqueRavzBuffer& buf) {
  napi_value out = nullptr;
  auto view = buf.as_view();
  napi_create_string_utf8(env, view.data(), view.size(), &out);
  return out;
}

napi_value throw_ffi(napi_env env, RavzStatus st, const ravz::UniqueRavzBuffer& err) {
  std::string msg = err.to_string();
  if (msg.empty()) {
    msg = "{\"code\":\"FFI-ERROR\",\"message\":\"FFI status " +
        std::to_string(static_cast<int>(st)) + "\"}";
  }
  napi_throw_error(env, "RAVZ_FFI_ERROR", msg.c_str());
  return nullptr;
}

NativeEditorWrapper* unwrap_this(napi_env env, napi_callback_info info, size_t* argc, napi_value* argv) {
  napi_value this_arg = nullptr;
  napi_get_cb_info(env, info, argc, argv, &this_arg, nullptr);
  void* ptr = nullptr;
  if (napi_unwrap(env, this_arg, &ptr) != napi_ok || ptr == nullptr) {
    napi_throw_error(env, "JSI-HANDLE-DESTROYED", "Invalid native editor object");
    return nullptr;
  }
  return static_cast<NativeEditorWrapper*>(ptr);
}

napi_value ed_destroy(napi_env env, napi_callback_info info) {
  size_t argc = 0;
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, nullptr);
  if (!w) return nullptr;
  bool expected = false;
  if (w->destroyed.compare_exchange_strong(expected, true)) {
    w->handle.reset();
  }
  napi_value undef = nullptr;
  napi_get_undefined(env, &undef);
  return undef;
}

napi_value ed_get_state_snapshot(napi_env env, napi_callback_info info) {
  size_t argc = 0;
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, nullptr);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  ravz::UniqueRavzBuffer ok_buf, err_buf;
  RavzStatus st = ravz_editor_get_state_snapshot(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  return make_utf8(env, ok_buf);
}

napi_value ed_export_serialized(napi_env env, napi_callback_info info) {
  size_t argc = 0;
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, nullptr);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  ravz::UniqueRavzBuffer ok_buf, err_buf;
  RavzStatus st = ravz_editor_export_serialized(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  return make_utf8(env, ok_buf);
}

napi_value ed_extract_slice(napi_env env, napi_callback_info info) {
  size_t argc = 0;
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, nullptr);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  ravz::UniqueRavzBuffer ok_buf, err_buf;
  RavzStatus st = ravz_editor_extract_slice(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  return make_utf8(env, ok_buf);
}

napi_value ed_undo(napi_env env, napi_callback_info info) {
  size_t argc = 0;
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, nullptr);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  ravz::UniqueRavzBuffer ok_buf, err_buf;
  RavzStatus st = ravz_editor_undo(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  return make_utf8(env, ok_buf);
}

napi_value ed_redo(napi_env env, napi_callback_info info) {
  size_t argc = 0;
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, nullptr);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  ravz::UniqueRavzBuffer ok_buf, err_buf;
  RavzStatus st = ravz_editor_redo(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  return make_utf8(env, ok_buf);
}

using StrFfiFn = RavzStatus (*)(RavzEditorHandle*, const uint8_t*, size_t, RavzOwnedBuffer*, RavzOwnedBuffer*);

napi_value call_str_mutator(napi_env env, napi_callback_info info, StrFfiFn fn) {
  size_t argc = 1;
  napi_value argv[1]{};
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, argv);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  std::string payload;
  if (argc < 1 || !read_utf8_arg(env, argv[0], payload)) return nullptr;
  ravz::UniqueRavzBuffer ok_buf, err_buf;
  RavzStatus st = fn(
      h,
      reinterpret_cast<const uint8_t*>(payload.data()),
      payload.size(),
      ok_buf.out_ptr(),
      err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  return make_utf8(env, ok_buf);
}

napi_value ed_load_serialized(napi_env env, napi_callback_info info) {
  return call_str_mutator(env, info, ravz_editor_load_serialized);
}

napi_value ed_validate_serialized(napi_env env, napi_callback_info info) {
  size_t argc = 1;
  napi_value argv[1]{};
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, argv);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  std::string payload;
  if (argc < 1 || !read_utf8_arg(env, argv[0], payload)) return nullptr;
  ravz::UniqueRavzBuffer ok_buf, err_buf;
  RavzStatus st = ravz_editor_validate_serialized(
      h,
      reinterpret_cast<const uint8_t*>(payload.data()),
      payload.size(),
      ok_buf.out_ptr(),
      err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  return make_utf8(env, ok_buf);
}

napi_value ed_set_clock_ms(napi_env env, napi_callback_info info) {
  size_t argc = 1;
  napi_value argv[1]{};
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, argv);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  int64_t ms = 0;
  if (argc < 1 || napi_get_value_int64(env, argv[0], &ms) != napi_ok || ms < 0) {
    napi_throw_type_error(env, "FFI-INVALID-ARG", "Expected non-negative ms integer");
    return nullptr;
  }
  ravz_editor_set_clock_ms(h, static_cast<uint64_t>(ms));
  napi_value undef = nullptr;
  napi_get_undefined(env, &undef);
  return undef;
}

napi_value ed_dispatch_command(napi_env env, napi_callback_info info) {
  return call_str_mutator(env, info, ravz_editor_dispatch_command);
}

napi_value ed_dispatch_intent(napi_env env, napi_callback_info info) {
  return call_str_mutator(env, info, ravz_editor_dispatch_intent);
}

napi_value ed_set_selection(napi_env env, napi_callback_info info) {
  return call_str_mutator(env, info, ravz_editor_set_selection);
}

napi_value ed_set_mode(napi_env env, napi_callback_info info) {
  size_t argc = 1;
  napi_value argv[1]{};
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, argv);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  int32_t mode = 0;
  if (argc < 1 || napi_get_value_int32(env, argv[0], &mode) != napi_ok || mode < 0 || mode > 255) {
    napi_throw_type_error(env, "FFI-INVALID-MODE", "Expected integer mode code (0 or 1)");
    return nullptr;
  }
  ravz::UniqueRavzBuffer ok_buf, err_buf;
  RavzStatus st = ravz_editor_set_mode(h, static_cast<uint8_t>(mode), ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  return make_utf8(env, ok_buf);
}

napi_value ed_can_execute(napi_env env, napi_callback_info info) {
  size_t argc = 1;
  napi_value argv[1]{};
  NativeEditorWrapper* w = unwrap_this(env, info, &argc, argv);
  if (!w) return nullptr;
  RavzEditorHandle* h = w->live_handle(env);
  if (!h) return nullptr;
  std::string payload;
  if (argc < 1 || !read_utf8_arg(env, argv[0], payload)) return nullptr;
  uint8_t flag = 0;
  ravz::UniqueRavzBuffer err_buf;
  RavzStatus st = ravz_editor_can_execute(
      h,
      reinterpret_cast<const uint8_t*>(payload.data()),
      payload.size(),
      &flag,
      err_buf.out_ptr());
  if (st != RAVZ_OK) return throw_ffi(env, st, err_buf);
  napi_value out = nullptr;
  napi_get_boolean(env, flag != 0, &out);
  return out;
}

napi_value mod_abi_version(napi_env env, napi_callback_info /*info*/) {
  napi_value out = nullptr;
  napi_create_uint32(env, ravz_abi_version(), &out);
  return out;
}

napi_value mod_extension_abi_version(napi_env env, napi_callback_info /*info*/) {
  napi_value out = nullptr;
  napi_create_uint32(env, ravz_extension_abi_version(), &out);
  return out;
}

napi_value mod_create_editor(napi_env env, napi_callback_info info) {
  size_t argc = 2;
  napi_value argv[2]{};
  napi_get_cb_info(env, info, &argc, argv, nullptr, nullptr);
  std::string cfg;
  if (argc > 0) {
    napi_valuetype t = napi_undefined;
    napi_typeof(env, argv[0], &t);
    if (t == napi_string && !read_utf8_arg(env, argv[0], cfg)) {
      return nullptr;
    }
  }
  bool has_manifest = false;
  std::string manifest;
  if (argc > 1) {
    napi_valuetype t = napi_undefined;
    napi_typeof(env, argv[1], &t);
    if (t == napi_string) {
      has_manifest = true;
      if (!read_utf8_arg(env, argv[1], manifest)) {
        return nullptr;
      }
    } else if (t != napi_undefined && t != napi_null) {
      napi_throw_type_error(env, "FFI-INVALID-ARG", "Expected string manifestJson");
      return nullptr;
    }
  }

  ravz::UniqueEditorHandle handle;
  ravz::UniqueRavzBuffer err_buf;
  RavzStatus st = has_manifest
      ? ravz_editor_create_with_extensions(
            cfg.empty() ? nullptr : reinterpret_cast<const uint8_t*>(cfg.data()),
            cfg.size(),
            manifest.empty() ? nullptr : reinterpret_cast<const uint8_t*>(manifest.data()),
            manifest.size(),
            handle.out_ptr(),
            err_buf.out_ptr())
      : ravz_editor_create(
            cfg.empty() ? nullptr : reinterpret_cast<const uint8_t*>(cfg.data()),
            cfg.size(),
            handle.out_ptr(),
            err_buf.out_ptr());
  if (st != RAVZ_OK) {
    return throw_ffi(env, st, err_buf);
  }

  napi_value obj = nullptr;
  napi_create_object(env, &obj);
  auto* wrapper = new NativeEditorWrapper{std::move(handle), false};
  napi_wrap(env, obj, wrapper, finalize_editor, nullptr, nullptr);

  napi_property_descriptor props[] = {
      {"destroy", nullptr, ed_destroy, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"getStateSnapshot", nullptr, ed_get_state_snapshot, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"loadSerialized", nullptr, ed_load_serialized, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"validateSerialized", nullptr, ed_validate_serialized, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"setClockMs", nullptr, ed_set_clock_ms, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"exportSerialized", nullptr, ed_export_serialized, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"dispatchCommand", nullptr, ed_dispatch_command, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"dispatchIntent", nullptr, ed_dispatch_intent, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"setSelection", nullptr, ed_set_selection, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"setMode", nullptr, ed_set_mode, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"undo", nullptr, ed_undo, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"redo", nullptr, ed_redo, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"canExecute", nullptr, ed_can_execute, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"extractSlice", nullptr, ed_extract_slice, nullptr, nullptr, nullptr, napi_default, nullptr},
  };
  napi_define_properties(env, obj, sizeof(props) / sizeof(props[0]), props);
  return obj;
}

napi_value init_addon(napi_env env, napi_value exports) {
  napi_property_descriptor props[] = {
      {"abiVersion", nullptr, mod_abi_version, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"extensionAbiVersion", nullptr, mod_extension_abi_version, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"createEditor", nullptr, mod_create_editor, nullptr, nullptr, nullptr, napi_default, nullptr},
  };
  napi_define_properties(env, exports, sizeof(props) / sizeof(props[0]), props);
  return exports;
}

}  // namespace

NAPI_MODULE(NODE_GYP_MODULE_NAME, init_addon)
