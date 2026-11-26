#pragma once

#include <functional>
#include <memory>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <utility>
#include <variant>
#include <vector>

namespace facebook {
namespace jsi {

class Runtime;
class Value;
class PropNameID;

class JSError : public std::runtime_error {
 public:
  explicit JSError(Runtime& /*rt*/, std::string message)
      : std::runtime_error(std::move(message)) {}
  explicit JSError(std::string message)
      : std::runtime_error(std::move(message)) {}
};

class PropNameID {
 public:
  PropNameID(std::string s) : name_(std::move(s)) {}
  PropNameID(const char* s) : name_(s ? s : "") {}

  static PropNameID forAscii(Runtime& /*rt*/, const char* name) {
    return PropNameID(name);
  }
  static PropNameID forUtf8(Runtime& /*rt*/, const std::string& name) {
    return PropNameID(name);
  }

  const std::string& utf8(Runtime& /*rt*/) const noexcept { return name_; }

 private:
  std::string name_;
};

class HostObject {
 public:
  virtual ~HostObject() = default;
  virtual Value get(Runtime& rt, const PropNameID& name);
  virtual void set(Runtime& /*rt*/, const PropNameID& name,
                   const Value& /*value*/);
  virtual std::vector<PropNameID> getPropertyNames(Runtime& /*rt*/) {
    return {};
  }
};

using HostFunctionType = std::function<Value(Runtime& rt, const Value& thisVal,
                                             const Value* args, size_t count)>;

class Value {
 public:
  using Variant = std::variant<std::monostate, bool, double, std::string,
                               std::shared_ptr<HostObject>, HostFunctionType>;

  Value() noexcept : data_(std::monostate{}) {}
  explicit Value(bool b) noexcept : data_(b) {}
  explicit Value(int n) noexcept : data_(static_cast<double>(n)) {}
  explicit Value(double n) noexcept : data_(n) {}
  explicit Value(std::string s) : data_(std::move(s)) {}
  static Value fromHostObject(std::shared_ptr<HostObject> obj) {
    return Value(std::move(obj));
  }
  static Value fromHostFunction(HostFunctionType fn) {
    return Value(std::move(fn));
  }
  static Value undefined() noexcept { return Value(); }

  bool isUndefined() const noexcept {
    return std::holds_alternative<std::monostate>(data_);
  }
  bool isBool() const noexcept { return std::holds_alternative<bool>(data_); }
  bool isNumber() const noexcept {
    return std::holds_alternative<double>(data_);
  }
  bool isString() const noexcept {
    return std::holds_alternative<std::string>(data_);
  }
  bool isHostObject() const noexcept {
    return std::holds_alternative<std::shared_ptr<HostObject>>(data_);
  }
  bool isHostFunction() const noexcept {
    return std::holds_alternative<HostFunctionType>(data_);
  }

  bool getBool() const { return std::get<bool>(data_); }
  double getNumber() const { return std::get<double>(data_); }
  int asInt() const { return static_cast<int>(std::get<double>(data_)); }
  const std::string& asString(Runtime& /*rt*/) const {
    if (!isString()) {
      throw JSError("Expected JSI string value");
    }
    return std::get<std::string>(data_);
  }
  std::shared_ptr<HostObject> asHostObject(Runtime& /*rt*/) const {
    if (!isHostObject()) {
      throw JSError("Expected JSI HostObject");
    }
    return std::get<std::shared_ptr<HostObject>>(data_);
  }
  const HostFunctionType& asHostFunction() const {
    if (!isHostFunction()) {
      throw JSError("Expected JSI HostFunction");
    }
    return std::get<HostFunctionType>(data_);
  }

 private:
  explicit Value(std::shared_ptr<HostObject> obj) : data_(std::move(obj)) {}
  explicit Value(HostFunctionType fn) : data_(std::move(fn)) {}
  Variant data_;
};

inline Value HostObject::get(Runtime& /*rt*/, const PropNameID& /*name*/) {
  return Value::undefined();
}

inline void HostObject::set(Runtime& rt, const PropNameID& name,
                            const Value& /*value*/) {
  throw JSError(
      rt, "Cannot set property on immutable HostObject: " + name.utf8(rt));
}

class String {
 public:
  static Value createFromUtf8(Runtime& /*rt*/, const std::string& s) {
    return Value(s);
  }
};

class Object {
 public:
  static Value createFromHostObject(Runtime& /*rt*/,
                                    std::shared_ptr<HostObject> obj) {
    return Value::fromHostObject(std::move(obj));
  }
};

class Function {
 public:
  static Value createFromHostFunction(Runtime& /*rt*/,
                                      const PropNameID& /*name*/,
                                      unsigned int /*paramCount*/,
                                      HostFunctionType fn) {
    return Value::fromHostFunction(std::move(fn));
  }
};

class Runtime {
 public:
  void setGlobalProperty(const std::string& name, Value val) {
    globals_[name] = std::move(val);
  }
  Value getGlobalProperty(const std::string& name) const {
    auto it = globals_.find(name);
    if (it == globals_.end()) {
      return Value::undefined();
    }
    return it->second;
  }

 private:
  std::unordered_map<std::string, Value> globals_;
};

}  // namespace jsi
}  // namespace facebook
