#pragma once

#include <atomic>
#include <memory>
#include <string>
#include <vector>

#if __has_include(<jsi/jsi.h>)
#include <jsi/jsi.h>
#else
#include "RavzJsiCompat.h"
#endif

#include "RavzRaii.h"

namespace ravz {

/**
 * Synchronous JSI HostObject owning a single live Rust `RavzEditorHandle`
 * (`ADR-R02`). Enforces deterministic destruction (`JSI-HANDLE-DESTROYED`) and
 * RAII buffer cleanup (`FFI-002`).
 */
class RavzEditorHostObject final : public facebook::jsi::HostObject {
 public:
  explicit RavzEditorHostObject(UniqueEditorHandle handle) noexcept;
  ~RavzEditorHostObject() override = default;

  facebook::jsi::Value get(facebook::jsi::Runtime& rt,
                           const facebook::jsi::PropNameID& name) override;

  std::vector<facebook::jsi::PropNameID> getPropertyNames(
      facebook::jsi::Runtime& rt) override;

  void destroy() noexcept;
  bool is_destroyed() const noexcept;

  std::string get_state_snapshot(facebook::jsi::Runtime& rt);
  std::string load_serialized(facebook::jsi::Runtime& rt,
                              const std::string& doc_json);
  std::string validate_serialized(facebook::jsi::Runtime& rt,
                                  const std::string& doc_json);
  void set_clock_ms(facebook::jsi::Runtime& rt, uint64_t now_ms);
  std::string export_serialized(facebook::jsi::Runtime& rt);
  std::string dispatch_command(facebook::jsi::Runtime& rt,
                               const std::string& cmd_json);
  std::string dispatch_intent(facebook::jsi::Runtime& rt,
                              const std::string& intent_json);
  std::string set_selection(facebook::jsi::Runtime& rt,
                            const std::string& sel_json);
  std::string set_mode(facebook::jsi::Runtime& rt, int mode_code);
  std::string undo(facebook::jsi::Runtime& rt);
  std::string redo(facebook::jsi::Runtime& rt);
  bool can_execute(facebook::jsi::Runtime& rt, const std::string& cmd_json);
  std::string extract_slice(facebook::jsi::Runtime& rt);

 private:
  RavzEditorHandle* require_live_handle(facebook::jsi::Runtime& rt);
  static void throw_ffi_error(facebook::jsi::Runtime& rt, RavzStatus status,
                              const UniqueRavzBuffer& err_buf);

  UniqueEditorHandle handle_;
  std::atomic<bool> destroyed_{false};
};

/** Top-level JSI module factory installed on `globalThis.__ravzNative`. */
class RavzModuleHostObject final : public facebook::jsi::HostObject {
 public:
  facebook::jsi::Value get(facebook::jsi::Runtime& rt,
                           const facebook::jsi::PropNameID& name) override;

  std::vector<facebook::jsi::PropNameID> getPropertyNames(
      facebook::jsi::Runtime& rt) override;
};

/** Installs `__ravzNative` synchronously onto the supplied JSI runtime. */
void installRavzJsi(facebook::jsi::Runtime& rt);

}  // namespace ravz
