#include "jsi_helpers.h"

#include <cstring>

namespace ravz {

namespace jsi = facebook::jsi;

RavzEditorHostObject::RavzEditorHostObject(UniqueEditorHandle handle) noexcept
    : handle_(std::move(handle)), destroyed_(handle_.get() == nullptr) {}

void RavzEditorHostObject::destroy() noexcept {
  bool expected = false;
  if (destroyed_.compare_exchange_strong(expected, true)) {
    handle_.reset();
  }
}

bool RavzEditorHostObject::is_destroyed() const noexcept {
  return destroyed_.load() || !static_cast<bool>(handle_);
}

RavzEditorHandle* RavzEditorHostObject::require_live_handle(jsi::Runtime& rt) {
  if (is_destroyed()) {
    throw jsi::JSError(rt,
                       "{\"code\":\"JSI-HANDLE-DESTROYED\",\"message\":"
                       "\"RavzEditor handle has already been destroyed\"}");
  }
  return handle_.get();
}

void RavzEditorHostObject::throw_ffi_error(jsi::Runtime& rt, RavzStatus status,
                                           const UniqueRavzBuffer& err_buf) {
  std::string payload = err_buf.to_string();
  if (payload.empty()) {
    payload = std::string(
                  "{\"code\":\"FFI-UNKNOWN\",\"message\":\"FFI call failed "
                  "with status ") +
              std::to_string(static_cast<int>(status)) + "\"}";
  }
  throw jsi::JSError(rt, payload);
}

std::string RavzEditorHostObject::get_state_snapshot(jsi::Runtime& rt) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st =
      ravz_editor_get_state_snapshot(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

std::string RavzEditorHostObject::load_serialized(jsi::Runtime& rt,
                                                  const std::string& doc_json) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st = ravz_editor_load_serialized(
      h, reinterpret_cast<const uint8_t*>(doc_json.data()), doc_json.size(),
      ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

std::string RavzEditorHostObject::validate_serialized(
    jsi::Runtime& rt, const std::string& doc_json) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st = ravz_editor_validate_serialized(
      h, reinterpret_cast<const uint8_t*>(doc_json.data()), doc_json.size(),
      ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

void RavzEditorHostObject::set_clock_ms(jsi::Runtime& rt, uint64_t now_ms) {
  RavzEditorHandle* h = require_live_handle(rt);
  ravz_editor_set_clock_ms(h, now_ms);
}

std::string RavzEditorHostObject::export_serialized(jsi::Runtime& rt) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st =
      ravz_editor_export_serialized(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

std::string RavzEditorHostObject::dispatch_command(
    jsi::Runtime& rt, const std::string& cmd_json) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st = ravz_editor_dispatch_command(
      h, reinterpret_cast<const uint8_t*>(cmd_json.data()), cmd_json.size(),
      ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

std::string RavzEditorHostObject::dispatch_intent(
    jsi::Runtime& rt, const std::string& intent_json) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st = ravz_editor_dispatch_intent(
      h, reinterpret_cast<const uint8_t*>(intent_json.data()),
      intent_json.size(), ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

std::string RavzEditorHostObject::set_selection(jsi::Runtime& rt,
                                                const std::string& sel_json) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st = ravz_editor_set_selection(
      h, reinterpret_cast<const uint8_t*>(sel_json.data()), sel_json.size(),
      ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

std::string RavzEditorHostObject::set_mode(jsi::Runtime& rt, int mode_code) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  if (mode_code < 0 || mode_code > 255) {
    throw jsi::JSError(rt,
                       "{\"code\":\"FFI-INVALID-MODE\",\"message\":\"mode code "
                       "out of u8 range\"}");
  }
  RavzStatus st = ravz_editor_set_mode(h, static_cast<uint8_t>(mode_code),
                                       ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

std::string RavzEditorHostObject::undo(jsi::Runtime& rt) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st = ravz_editor_undo(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

std::string RavzEditorHostObject::redo(jsi::Runtime& rt) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st = ravz_editor_redo(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

bool RavzEditorHostObject::can_execute(jsi::Runtime& rt,
                                       const std::string& cmd_json) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer err_buf;
  uint8_t flag = 0;
  RavzStatus st = ravz_editor_can_execute(
      h, reinterpret_cast<const uint8_t*>(cmd_json.data()), cmd_json.size(),
      &flag, err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return flag != 0;
}

std::string RavzEditorHostObject::extract_slice(jsi::Runtime& rt) {
  RavzEditorHandle* h = require_live_handle(rt);
  UniqueRavzBuffer ok_buf;
  UniqueRavzBuffer err_buf;
  RavzStatus st =
      ravz_editor_extract_slice(h, ok_buf.out_ptr(), err_buf.out_ptr());
  if (st != RAVZ_OK) {
    throw_ffi_error(rt, st, err_buf);
  }
  return ok_buf.to_string();
}

jsi::Value RavzEditorHostObject::get(jsi::Runtime& rt,
                                     const jsi::PropNameID& name) {
  const std::string key = detail::prop_name_to_string(rt, name);
  if (key == "destroy") {
    return jsi::Function::createFromHostFunction(
        rt, name, 0,
        [this](jsi::Runtime&, const jsi::Value&, const jsi::Value*,
               size_t) -> jsi::Value {
          destroy();
          return jsi::Value::undefined();
        });
  }
  if (key == "getStateSnapshot") {
    return jsi::Function::createFromHostFunction(
        rt, name, 0,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value*,
               size_t) -> jsi::Value {
          return jsi::String::createFromUtf8(runtime,
                                             get_state_snapshot(runtime));
        });
  }
  if (key == "loadSerialized") {
    return jsi::Function::createFromHostFunction(
        rt, name, 1,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
               size_t count) -> jsi::Value {
          if (count < 1 || !args[0].isString()) {
            throw jsi::JSError(runtime, "loadSerialized expects a JSON string");
          }
          std::string out =
              load_serialized(runtime, detail::val_to_utf8(runtime, args[0]));
          return jsi::String::createFromUtf8(runtime, out);
        });
  }
  if (key == "validateSerialized") {
    return jsi::Function::createFromHostFunction(
        rt, name, 1,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
               size_t count) -> jsi::Value {
          if (count < 1 || !args[0].isString()) {
            throw jsi::JSError(runtime,
                               "validateSerialized expects a JSON string");
          }
          std::string out = validate_serialized(
              runtime, detail::val_to_utf8(runtime, args[0]));
          return jsi::String::createFromUtf8(runtime, out);
        });
  }
  if (key == "setClockMs") {
    return jsi::Function::createFromHostFunction(
        rt, name, 1,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
               size_t count) -> jsi::Value {
          if (count < 1 || !args[0].isNumber()) {
            throw jsi::JSError(runtime, "setClockMs expects a number");
          }
#if __has_include(<jsi/jsi.h>)
          double raw = args[0].asNumber();
          uint64_t ms = raw > 0.0 ? static_cast<uint64_t>(raw) : 0ULL;
#else
          int raw = args[0].asInt();
          uint64_t ms = raw > 0 ? static_cast<uint64_t>(raw) : 0ULL;
#endif
          set_clock_ms(runtime, ms);
          return jsi::Value::undefined();
        });
  }
  if (key == "exportSerialized") {
    return jsi::Function::createFromHostFunction(
        rt, name, 0,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value*,
               size_t) -> jsi::Value {
          return jsi::String::createFromUtf8(runtime,
                                             export_serialized(runtime));
        });
  }
  if (key == "dispatchCommand") {
    return jsi::Function::createFromHostFunction(
        rt, name, 1,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
               size_t count) -> jsi::Value {
          if (count < 1 || !args[0].isString()) {
            throw jsi::JSError(runtime,
                               "dispatchCommand expects a JSON string");
          }
          return jsi::String::createFromUtf8(
              runtime,
              dispatch_command(runtime, detail::val_to_utf8(runtime, args[0])));
        });
  }
  if (key == "dispatchIntent") {
    return jsi::Function::createFromHostFunction(
        rt, name, 1,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
               size_t count) -> jsi::Value {
          if (count < 1 || !args[0].isString()) {
            throw jsi::JSError(runtime, "dispatchIntent expects a JSON string");
          }
          return jsi::String::createFromUtf8(
              runtime,
              dispatch_intent(runtime, detail::val_to_utf8(runtime, args[0])));
        });
  }
  if (key == "setSelection") {
    return jsi::Function::createFromHostFunction(
        rt, name, 1,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
               size_t count) -> jsi::Value {
          if (count < 1 || !args[0].isString()) {
            throw jsi::JSError(runtime, "setSelection expects a JSON string");
          }
          return jsi::String::createFromUtf8(
              runtime,
              set_selection(runtime, detail::val_to_utf8(runtime, args[0])));
        });
  }
  if (key == "setMode") {
    return jsi::Function::createFromHostFunction(
        rt, name, 1,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
               size_t count) -> jsi::Value {
          if (count < 1 || !args[0].isNumber()) {
            throw jsi::JSError(runtime,
                               "setMode expects integer mode code (0 or 1)");
          }
#if __has_include(<jsi/jsi.h>)
          int mode = static_cast<int>(args[0].asNumber());
#else
          int mode = args[0].asInt();
#endif
          return jsi::String::createFromUtf8(runtime, set_mode(runtime, mode));
        });
  }
  if (key == "undo") {
    return jsi::Function::createFromHostFunction(
        rt, name, 0,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value*,
               size_t) -> jsi::Value {
          return jsi::String::createFromUtf8(runtime, undo(runtime));
        });
  }
  if (key == "redo") {
    return jsi::Function::createFromHostFunction(
        rt, name, 0,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value*,
               size_t) -> jsi::Value {
          return jsi::String::createFromUtf8(runtime, redo(runtime));
        });
  }
  if (key == "canExecute") {
    return jsi::Function::createFromHostFunction(
        rt, name, 1,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
               size_t count) -> jsi::Value {
          if (count < 1 || !args[0].isString()) {
            throw jsi::JSError(runtime, "canExecute expects a JSON string");
          }
          return jsi::Value(
              can_execute(runtime, detail::val_to_utf8(runtime, args[0])));
        });
  }
  if (key == "extractSlice") {
    return jsi::Function::createFromHostFunction(
        rt, name, 0,
        [this](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value*,
               size_t) -> jsi::Value {
          return jsi::String::createFromUtf8(runtime, extract_slice(runtime));
        });
  }
  return jsi::Value::undefined();
}

std::vector<jsi::PropNameID> RavzEditorHostObject::getPropertyNames(
    jsi::Runtime& rt) {
  static const char* kProps[] = {
      "destroy",
      "getStateSnapshot",
      "loadSerialized",
      "validateSerialized",
      "setClockMs",
      "exportSerialized",
      "dispatchCommand",
      "dispatchIntent",
      "setSelection",
      "setMode",
      "undo",
      "redo",
      "canExecute",
      "extractSlice",
  };
  std::vector<jsi::PropNameID> out;
  out.reserve(sizeof(kProps) / sizeof(kProps[0]));
  for (const char* p : kProps) {
    out.push_back(detail::make_prop_name(rt, p));
  }
  return out;
}

}  // namespace ravz
