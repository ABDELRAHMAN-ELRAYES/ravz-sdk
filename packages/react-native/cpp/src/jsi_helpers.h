#pragma once

#include "../RavzJsiHostObject.h"

#include <string>

namespace ravz::detail {

inline std::string prop_name_to_string(facebook::jsi::Runtime& rt,
                                       const facebook::jsi::PropNameID& name) {
  return name.utf8(rt);
}

inline facebook::jsi::PropNameID make_prop_name(facebook::jsi::Runtime& rt,
                                                const char* name) {
  return facebook::jsi::PropNameID::forAscii(rt, name);
}

inline std::string val_to_utf8(facebook::jsi::Runtime& rt,
                               const facebook::jsi::Value& val) {
#if __has_include(<jsi/jsi.h>)
  return val.asString(rt).utf8(rt);
#else
  return val.asString(rt);
#endif
}

}  // namespace ravz::detail
