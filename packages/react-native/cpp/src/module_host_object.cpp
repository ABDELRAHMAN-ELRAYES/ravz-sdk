#include "jsi_helpers.h"

namespace ravz {

namespace jsi = facebook::jsi;

jsi::Value RavzModuleHostObject::get(jsi::Runtime& rt,
                                     const jsi::PropNameID& name) {
  const std::string key = detail::prop_name_to_string(rt, name);
  if (key == "abiVersion") {
    return jsi::Function::createFromHostFunction(
        rt, name, 0,
        [](jsi::Runtime&, const jsi::Value&, const jsi::Value*,
           size_t) -> jsi::Value {
          return jsi::Value(static_cast<double>(ravz_abi_version()));
        });
  }
  if (key == "extensionAbiVersion") {
    return jsi::Function::createFromHostFunction(
        rt, name, 0,
        [](jsi::Runtime&, const jsi::Value&, const jsi::Value*,
           size_t) -> jsi::Value {
          return jsi::Value(static_cast<double>(ravz_extension_abi_version()));
        });
  }
  if (key == "createEditor") {
    return jsi::Function::createFromHostFunction(
        rt, name, 2,
        [](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args,
           size_t count) -> jsi::Value {
          std::string cfg;
          if (count > 0 && args[0].isString()) {
            cfg = detail::val_to_utf8(runtime, args[0]);
          }
          bool has_manifest = false;
          std::string manifest;
          if (count > 1 && args[1].isString()) {
            has_manifest = true;
            manifest = detail::val_to_utf8(runtime, args[1]);
          } else if (count > 1 && !args[1].isUndefined()) {
            throw jsi::JSError(
                runtime,
                "{\"code\":\"FFI-INVALID-ARG\",\"message\":\"createEditor "
                "manifestJson must be a string\"}");
          }
          UniqueEditorHandle handle;
          UniqueRavzBuffer err_buf;
          RavzStatus st =
              has_manifest
                  ? ravz_editor_create_with_extensions(
                        cfg.empty()
                            ? nullptr
                            : reinterpret_cast<const uint8_t*>(cfg.data()),
                        cfg.size(),
                        manifest.empty()
                            ? nullptr
                            : reinterpret_cast<const uint8_t*>(manifest.data()),
                        manifest.size(), handle.out_ptr(), err_buf.out_ptr())
                  : ravz_editor_create(
                        cfg.empty()
                            ? nullptr
                            : reinterpret_cast<const uint8_t*>(cfg.data()),
                        cfg.size(), handle.out_ptr(), err_buf.out_ptr());
          if (st != RAVZ_OK) {
            std::string err = err_buf.to_string();
            if (err.empty()) {
              err =
                  "{\"code\":\"FFI-CREATE-FAILED\",\"message\":\"ravz_editor_"
                  "create failed\"}";
            }
            throw jsi::JSError(runtime, err);
          }
          auto host = std::make_shared<RavzEditorHostObject>(std::move(handle));
          return jsi::Object::createFromHostObject(runtime, std::move(host));
        });
  }
  return jsi::Value::undefined();
}

std::vector<jsi::PropNameID> RavzModuleHostObject::getPropertyNames(
    jsi::Runtime& rt) {
  return {detail::make_prop_name(rt, "abiVersion"),
          detail::make_prop_name(rt, "extensionAbiVersion"),
          detail::make_prop_name(rt, "createEditor")};
}

void installRavzJsi(jsi::Runtime& rt) {
  auto mod = std::make_shared<RavzModuleHostObject>();
  jsi::Value val = jsi::Object::createFromHostObject(rt, std::move(mod));
#if __has_include(<jsi/jsi.h>)
  rt.global().setProperty(rt, "__ravzNative", std::move(val));
#else
  rt.setGlobalProperty("__ravzNative", std::move(val));
#endif
}

}  // namespace ravz
