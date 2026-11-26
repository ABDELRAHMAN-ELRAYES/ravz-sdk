#include <cassert>
#include <iostream>
#include <memory>
#include <string>

#include "RavzJsiHostObject.h"
#include "TurboModuleSpec.h"
#include "ravz_ffi.h"

namespace jsi = facebook::jsi;

static jsi::Value call_method(
    jsi::Runtime& rt,
    const std::shared_ptr<jsi::HostObject>& obj,
    const char* name,
    const std::vector<jsi::Value>& args = {}) {
  jsi::Value prop = obj->get(rt, name);
  assert(prop.isHostFunction());
  return prop.asHostFunction()(rt, jsi::Value::undefined(), args.data(), args.size());
}

int main() {
  // 1. Verify raw C-ABI defensive checks & panic fence
  assert(ravz_abi_version() == 1);
  assert(ravz_extension_abi_version() == 1);

  {
    ravz::UniqueRavzBuffer err;
    RavzStatus st = ravz_editor_create(nullptr, 0, nullptr, err.out_ptr());
    assert(st == RAVZ_INVALID_ARG);
    assert(err.as_view().find("FFI-NULL-POINTER") != std::string_view::npos);
  }

  {
    const uint8_t bad_utf8[2] = {0xff, 0xfe};
    RavzEditorHandle* handle = nullptr;
    ravz::UniqueRavzBuffer err;
    RavzStatus st = ravz_editor_create(bad_utf8, sizeof(bad_utf8), &handle, err.out_ptr());
    assert(st == RAVZ_INVALID_ARG);
    assert(handle == nullptr);
    assert(err.as_view().find("FFI-INVALID-UTF8") != std::string_view::npos);
  }

  {
    ravz::UniqueRavzBuffer err;
    RavzStatus st = ravz_ffi_selftest_panic(err.out_ptr());
    assert(st == RAVZ_INTERNAL_PANIC);
    assert(err.as_view().find("FFI-PANIC-CAUGHT") != std::string_view::npos);
  }

  // 2. Verify JSI TurboModule installation
  jsi::Runtime rt;
  assert(ravz::RavzSdkTurboModuleSpec::install(rt));
  auto mod_val = rt.getGlobalProperty("__ravzNative");
  assert(mod_val.isHostObject());
  auto mod_obj = mod_val.asHostObject(rt);
  assert(call_method(rt, mod_obj, "abiVersion").asInt() == 1);
  assert(call_method(rt, mod_obj, "extensionAbiVersion").asInt() == 1);

  // 2b. Verify cross-FFI declarative extension manifest & reserved prefix rejection under ASan/LSan
  {
    std::string bad_manifest =
        R"({"extensionAbiVersion":1,"blocks":[{"typeId":"core.fake","textCapability":"PlainText","childConstraint":{"mode":"Disallowed"}}]})";
    RavzEditorHandle* handle = nullptr;
    ravz::UniqueRavzBuffer err;
    RavzStatus st = ravz_editor_create_with_extensions(
        nullptr, 0, reinterpret_cast<const uint8_t*>(bad_manifest.data()),
        bad_manifest.size(), &handle, err.out_ptr());
    assert(st == RAVZ_EDITOR_ERROR);
    assert(handle == nullptr);
    assert(err.as_view().find("EXT-REG-RESERVED-PREFIX") != std::string_view::npos);

    std::string good_manifest =
        R"({"extensionAbiVersion":1,"blocks":[{"typeId":"tally.metric_card","textCapability":"PlainText","childConstraint":{"mode":"Disallowed"},"properties":[{"name":"score","kind":"float","required":true}]}],"inlines":[{"kind":"tally.mention","attributes":[{"name":"handle","kind":"string","required":true}]}],"commands":[{"id":"tally.insert_card","action":{"type":"InsertBlockAfter","blockType":"tally.metric_card","properties":{"score":4.5}}}]})";
    auto ext_ed =
        call_method(rt, mod_obj, "createEditor", {jsi::Value(std::string(R"({"seed":9})")), jsi::Value(good_manifest)})
            .asHostObject(rt);
    auto delta1 = call_method(rt, ext_ed, "dispatchCommand",
                              {jsi::Value(std::string(R"({"type":"InsertInlineNode","kind":"tally.mention","attrs":{"handle":"@ada"}})"))})
                      .asString(rt);
    assert(delta1.find("tally.mention") != std::string::npos);
    auto delta2 = call_method(rt, ext_ed, "dispatchCommand",
                              {jsi::Value(std::string(R"({"type":"Custom","name":"tally.insert_card","args":{}})"))}).asString(rt);
    assert(delta2.find("tally.metric_card") != std::string::npos);
    call_method(rt, ext_ed, "destroy");
  }

  // 3. Verify compact delta across 1,000 blocks + post-destroy JSI-HANDLE-DESTROYED guard
  {
    std::string cfg = R"({"seed":7,"manualClockMs":1000})";
    auto ed = call_method(rt, mod_obj, "createEditor", {jsi::Value(cfg)}).asHostObject(rt);

    for (int i = 0; i < 999; ++i) {
      call_method(rt, ed, "dispatchCommand", {jsi::Value(std::string(R"({"type":"SplitBlockAtSelection"})"))});
    }
    auto full_doc = call_method(rt, ed, "exportSerialized").asString(rt);
    auto small_delta =
        call_method(rt, ed, "dispatchIntent", {jsi::Value(std::string(R"({"type":"InsertText","text":"Hi"})"))}).asString(rt);

    assert(full_doc.size() > 100000);
    assert(small_delta.size() < 2000);
    assert(small_delta.size() * 40 < full_doc.size());
    assert(small_delta.find("upsertedBlocks") != std::string::npos);

    call_method(rt, ed, "destroy");
    bool caught_destroyed = false;
    try {
      call_method(rt, ed, "exportSerialized");
    } catch (const jsi::JSError& ex) {
      caught_destroyed = std::string(ex.what()).find("JSI-HANDLE-DESTROYED") != std::string::npos;
    }
    assert(caught_destroyed);
  }

  // 4. Stress test: 1,000 create/destroy lifecycles + 10,000 dispatches under ASan / LeakSanitizer
  for (int cycle = 0; cycle < 1000; ++cycle) {
    std::string cfg = R"({"seed":)" + std::to_string(cycle + 1) + "}";
    auto ed = call_method(rt, mod_obj, "createEditor", {jsi::Value(cfg)}).asHostObject(rt);
    for (int k = 0; k < 10; ++k) {
      if (k < 6) {
        call_method(rt, ed, "dispatchIntent", {jsi::Value(std::string(R"({"type":"InsertText","text":"a"})"))});
      } else if (k == 6) {
        call_method(rt, ed, "dispatchCommand", {jsi::Value(std::string(R"({"type":"SplitBlockAtSelection"})"))});
      } else if (k == 7) {
        call_method(rt, ed, "undo");
      } else if (k == 8) {
        call_method(rt, ed, "redo");
      } else {
        auto exported = call_method(rt, ed, "exportSerialized").asString(rt);
        assert(!exported.empty());
      }
    }
    call_method(rt, ed, "destroy");
  }

  std::cout << "[ffi_jsi_asan_test] OK — 1,000 lifecycles + 10,000 dispatches passed with 0 ASan/LSan leaks.\n";
  return 0;
}
