// Live Native C-ABI / UniFFI-carrier Extension Conformance & Memory-Safety Harness
// (`Phase 5 §10.2, §15.2, §15.3, §17, §18.2`, `EXT-001`..`EXT-022`).
//
// Compiled on Linux x86_64 with `g++ -std=c++17 -O2 -Wall -Wextra -Werror -fsanitize=address,undefined`
// against `libravz_uniffi.so` with `ASAN_OPTIONS=detect_leaks=1`.
//
// Verifies:
// 1. Cross-binding conformance (`§15.3`, `§17`): executes all 25 `area == "ext"` vectors through
//    `ravz_uniffi_*` + C-ABI `StandardTestHandlerPack` callbacks and asserts byte-identical
//    canonical outputs vs Rust-native `emit_ext_report`.
// 2. Live C-ABI `T2` re-entrancy (`EXT-016`) & C++ exception containment (`EXT-014`).
// 3. 10,000-cycle extension handler registration, activation, `T2` invocation, and disposal
//    under AddressSanitizer / LeakSanitizer (`0` leaked bytes, deterministic `on_drop` count).

#include <algorithm>
#include <atomic>
#include <cassert>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

#include "../../../bindings/uniffi/include/ravz_uniffi.h"

namespace fs = std::filesystem;

namespace {

struct JVal {
  enum Kind { Null, Bool, Int, Str, Arr, Obj } kind = Null;
  bool b = false;
  long long i = 0;
  std::string s;
  std::vector<JVal> arr;
  std::map<std::string, JVal> obj;

  static JVal make_str(std::string v) {
    JVal j;
    j.kind = Str;
    j.s = std::move(v);
    return j;
  }
  static JVal make_bool(bool v) {
    JVal j;
    j.kind = Bool;
    j.b = v;
    return j;
  }
  static JVal make_arr(std::vector<JVal> v = {}) {
    JVal j;
    j.kind = Arr;
    j.arr = std::move(v);
    return j;
  }
  static JVal make_obj(std::map<std::string, JVal> v = {}) {
    JVal j;
    j.kind = Obj;
    j.obj = std::move(v);
    return j;
  }

  const JVal& at(const std::string& k) const {
    auto it = obj.find(k);
    if (it == obj.end()) throw std::runtime_error("missing key: " + k);
    return it->second;
  }
  bool has(const std::string& k) const { return obj.find(k) != obj.end(); }
};

std::string json_escape(const std::string& in) {
  std::string out = "\"";
  static const char hex[] = "0123456789abcdef";
  for (unsigned char c : in) {
    switch (c) {
      case '"':
        out += "\\\"";
        break;
      case '\\':
        out += "\\\\";
        break;
      case '\b':
        out += "\\b";
        break;
      case '\f':
        out += "\\f";
        break;
      case '\n':
        out += "\\n";
        break;
      case '\r':
        out += "\\r";
        break;
      case '\t':
        out += "\\t";
        break;
      default:
        if (c < 0x20) {
          out += "\\u00";
          out += hex[(c >> 4) & 0xF];
          out += hex[c & 0xF];
        } else {
          out += static_cast<char>(c);
        }
    }
  }
  out += '"';
  return out;
}

std::string json_dump(const JVal& v) {
  switch (v.kind) {
    case JVal::Null:
      return "null";
    case JVal::Bool:
      return v.b ? "true" : "false";
    case JVal::Int:
      return std::to_string(v.i);
    case JVal::Str:
      return json_escape(v.s);
    case JVal::Arr: {
      std::string o = "[";
      for (size_t idx = 0; idx < v.arr.size(); ++idx) {
        if (idx) o += ',';
        o += json_dump(v.arr[idx]);
      }
      return o + "]";
    }
    case JVal::Obj: {
      std::string o = "{";
      bool first = true;
      for (const auto& kv : v.obj) {
        if (!first) o += ',';
        first = false;
        o += json_escape(kv.first) + ":" + json_dump(kv.second);
      }
      return o + "}";
    }
  }
  return "null";
}

struct JParser {
  const std::string& src;
  size_t p = 0;

  void ws() {
    while (p < src.size() && (src[p] == ' ' || src[p] == '\n' ||
                              src[p] == '\r' || src[p] == '\t'))
      ++p;
  }

  static void append_utf8(std::string& out, uint32_t cp) {
    if (cp <= 0x7F)
      out.push_back(static_cast<char>(cp));
    else if (cp <= 0x7FF) {
      out.push_back(static_cast<char>(0xC0 | (cp >> 6)));
      out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    } else if (cp <= 0xFFFF) {
      out.push_back(static_cast<char>(0xE0 | (cp >> 12)));
      out.push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
      out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    } else {
      out.push_back(static_cast<char>(0xF0 | (cp >> 18)));
      out.push_back(static_cast<char>(0x80 | ((cp >> 12) & 0x3F)));
      out.push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
      out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    }
  }

  uint16_t hex4() {
    uint16_t v = 0;
    for (int k = 0; k < 4; ++k) {
      char c = src.at(p++);
      v <<= 4;
      if (c >= '0' && c <= '9')
        v |= (c - '0');
      else if (c >= 'a' && c <= 'f')
        v |= (c - 'a' + 10);
      else if (c >= 'A' && c <= 'F')
        v |= (c - 'A' + 10);
      else
        throw std::runtime_error("bad hex");
    }
    return v;
  }

  std::string parse_str() {
    if (src.at(p++) != '"') throw std::runtime_error("expected quote");
    std::string out;
    while (p < src.size()) {
      char c = src[p++];
      if (c == '"') return out;
      if (c == '\\') {
        char e = src.at(p++);
        switch (e) {
          case '"':
            out.push_back('"');
            break;
          case '\\':
            out.push_back('\\');
            break;
          case '/':
            out.push_back('/');
            break;
          case 'b':
            out.push_back('\b');
            break;
          case 'f':
            out.push_back('\f');
            break;
          case 'n':
            out.push_back('\n');
            break;
          case 'r':
            out.push_back('\r');
            break;
          case 't':
            out.push_back('\t');
            break;
          case 'u': {
            uint16_t u1 = hex4();
            if (u1 >= 0xD800 && u1 <= 0xDBFF && p + 2 <= src.size() &&
                src[p] == '\\' && src[p + 1] == 'u') {
              p += 2;
              uint16_t u2 = hex4();
              uint32_t cp = 0x10000 + (((u1 - 0xD800) << 10) | (u2 - 0xDC00));
              append_utf8(out, cp);
            } else {
              append_utf8(out, u1);
            }
            break;
          }
          default:
            throw std::runtime_error("bad escape");
        }
      } else {
        out.push_back(c);
      }
    }
    throw std::runtime_error("unterminated string");
  }

  JVal val() {
    ws();
    char c = src.at(p);
    if (c == '"') return JVal::make_str(parse_str());
    if (c == 't') {
      p += 4;
      return JVal::make_bool(true);
    }
    if (c == 'f') {
      p += 5;
      return JVal::make_bool(false);
    }
    if (c == 'n') {
      p += 4;
      return JVal{};
    }
    if (c == '[') {
      ++p;
      JVal j = JVal::make_arr();
      ws();
      if (src.at(p) == ']') {
        ++p;
        return j;
      }
      while (true) {
        j.arr.push_back(val());
        ws();
        char sep = src.at(p++);
        if (sep == ']') break;
        if (sep != ',') throw std::runtime_error("expected , or ]");
      }
      return j;
    }
    if (c == '{') {
      ++p;
      JVal j = JVal::make_obj();
      ws();
      if (src.at(p) == '}') {
        ++p;
        return j;
      }
      while (true) {
        ws();
        std::string k = parse_str();
        ws();
        if (src.at(p++) != ':') throw std::runtime_error("expected :");
        j.obj[k] = val();
        ws();
        char sep = src.at(p++);
        if (sep == '}') break;
        if (sep != ',') throw std::runtime_error("expected , or }");
      }
      return j;
    }
    size_t start = p;
    if (c == '-') ++p;
    while (p < src.size() && std::isdigit(static_cast<unsigned char>(src[p])))
      ++p;
    JVal j;
    j.kind = JVal::Int;
    j.i = std::stoll(src.substr(start, p - start));
    return j;
  }
};

JVal parse_json(const std::string& raw) {
  JParser parser{raw, 0};
  return parser.val();
}

std::string read_file(const fs::path& p) {
  std::ifstream ifs(p, std::ios::binary);
  if (!ifs) throw std::runtime_error("cannot open " + p.string());
  std::ostringstream ss;
  ss << ifs.rdbuf();
  return ss.str();
}

std::vector<fs::path> walk_json(const fs::path& dir) {
  std::vector<fs::path> out;
  for (const auto& entry : fs::recursive_directory_iterator(dir)) {
    if (entry.is_regular_file() && entry.path().extension() == ".json") {
      out.push_back(entry.path());
    }
  }
  std::sort(out.begin(), out.end());
  return out;
}

RavzRustBuffer to_buf(const std::string& s) {
  RavzRustCallStatus st{};
  return ravz_uniffi_rustbuffer_from_bytes(
      reinterpret_cast<const uint8_t*>(s.data()), s.size(), &st);
}

std::string take_buf(RavzRustBuffer b) {
  std::string out;
  if (b.data && b.len > 0) {
    out.assign(reinterpret_cast<const char*>(b.data),
               static_cast<size_t>(b.len));
  }
  RavzRustCallStatus st{};
  ravz_uniffi_rustbuffer_free(b, &st);
  return out;
}

std::string c_call(uint64_t handle, const std::string& batch_json) {
  RavzRustCallStatus st{};
  RavzRustBuffer out = ravz_uniffi_call(handle, to_buf(batch_json), &st);
  if (st.code != 0) {
    (void)take_buf(out);
    throw std::runtime_error("ravz_uniffi_call error: " + take_buf(st.error_buf));
  }
  return take_buf(out);
}

void c_dispose(uint64_t handle) {
  RavzRustCallStatus st{};
  ravz_uniffi_dispose(handle, &st);
  if (st.code != 0) {
    (void)take_buf(st.error_buf);
  }
}

struct ExtPackCtx {
  std::string identity = "standard-test-handler-pack-v1";
  uint64_t live_handle_for_reentry = 0;
  bool observed_live_reentrant_code = false;
  std::atomic<uint64_t> drop_count{0};
};

int32_t write_str_out(const std::string& s, uint8_t* out_ptr, size_t out_cap) {
  if (s.size() > out_cap) return -1;
  if (!s.empty()) std::memcpy(out_ptr, s.data(), s.size());
  return static_cast<int32_t>(s.size());
}

extern "C" int32_t pack_on_ext_identity(void* user_data,
                                        const uint8_t* /*ext_ptr*/,
                                        size_t /*ext_len*/, uint8_t* out_ptr,
                                        size_t out_cap) {
  auto* ctx = static_cast<ExtPackCtx*>(user_data);
  return write_str_out(ctx->identity, out_ptr, out_cap);
}

extern "C" int32_t pack_on_ext_handler(void* user_data, const uint8_t* req_ptr,
                                       size_t req_len, uint8_t* resp_ptr,
                                       size_t resp_cap) {
  auto* ctx = static_cast<ExtPackCtx*>(user_data);
  try {
    std::string req_str(reinterpret_cast<const char*>(req_ptr), req_len);
    JVal req = parse_json(req_str);
    std::string ext_id = req.at("extensionId").s;
    std::string handler_name = req.at("handlerName").s;
    std::string kind = req.at("kind").s;

    if (kind == "command") {
      const JVal& args = req.at("args");
      if (handler_name == "echo_insert") {
        std::string suffix =
            (args.has("text") && args.at("text").kind == JVal::Str)
                ? args.at("text").s
                : "ok";
        std::string resp =
            "{\"elapsedUs\":25,\"ops\":[{\"op\":\"insert_text_at_cursor\","
            "\"text\":" +
            json_escape("echo:" + suffix) + "}],\"status\":\"propose\"}";
        return write_str_out(resp, resp_ptr, resp_cap);
      }
      if (handler_name == "insert_custom_block") {
        std::string bt =
            (args.has("blockType") && args.at("blockType").kind == JVal::Str)
                ? args.at("blockType").s
                : "test.pack.callout";
        std::string tx =
            (args.has("text") && args.at("text").kind == JVal::Str)
                ? args.at("text").s
                : "Pack block";
        std::string resp =
            "{\"elapsedUs\":35,\"ops\":[{\"blockType\":" + json_escape(bt) +
            ",\"op\":\"insert_block_after_cursor\",\"properties\":{},\"text\":" +
            json_escape(tx) + "}],\"status\":\"propose\"}";
        return write_str_out(resp, resp_ptr, resp_cap);
      }
      if (handler_name == "throw_error" || handler_name == "panic_now") {
        // Deliberately throw real C++ exception caught by our `extern "C"` shim!
        throw std::runtime_error("simulated handler error");
      }
      if (handler_name == "invalid_empty_proposal") {
        return write_str_out("{\"elapsedUs\":15,\"ops\":[],\"status\":\"propose\"}",
                             resp_ptr, resp_cap);
      }
      if (handler_name == "invalid_unknown_block") {
        return write_str_out(
            "{\"elapsedUs\":15,\"ops\":[{\"blockType\":\"nonexistent.missing_"
            "block\",\"op\":\"insert_block_after_cursor\",\"properties\":{},"
            "\"text\":\"\"}],\"status\":\"propose\"}",
            resp_ptr, resp_cap);
      }
      if (handler_name == "slow_over_budget") {
        return write_str_out(
            "{\"elapsedUs\":50000,\"ops\":[{\"op\":\"insert_text_at_cursor\","
            "\"text\":\"slow\"}],\"status\":\"propose\"}",
            resp_ptr, resp_cap);
      }
      if (handler_name == "reentrant_dispatch") {
        if (ctx->live_handle_for_reentry != 0) {
          std::string re_out = c_call(
              ctx->live_handle_for_reentry,
              "{\"protocol\":\"1.0\",\"batchId\":\"reentry-native\",\"onError\":"
              "\"stop\",\"requests\":[{\"kind\":\"query_capabilities\","
              "\"payload\":{}}]}");
          JVal re_parsed = parse_json(re_out);
          if (re_parsed.has("envelopeError") &&
              re_parsed.at("envelopeError").kind == JVal::Obj &&
              re_parsed.at("envelopeError").at("code").s == "REENTRANT_CALL") {
            ctx->observed_live_reentrant_code = true;
          }
        }
        return write_str_out(
            "{\"detail\":\"REENTRANT_CALL\",\"elapsedUs\":12,\"faultKind\":"
            "\"reentrant\",\"status\":\"fault\"}",
            resp_ptr, resp_cap);
      }
      if (handler_name == "not_applicable") {
        return write_str_out("{\"elapsedUs\":5,\"status\":\"not_applicable\"}",
                             resp_ptr, resp_cap);
      }
      if (handler_name == "reject_with_reason") {
        std::string resp =
            "{\"elapsedUs\":8,\"message\":\"handler rejected execution\","
            "\"reasonCode\":" +
            json_escape(ext_id + ".rejected") + ",\"status\":\"rejected\"}";
        return write_str_out(resp, resp_ptr, resp_cap);
      }
      throw std::runtime_error("unknown test handler: " + handler_name);
    }

    if (kind == "event") {
      if (handler_name == "throw_on_event") {
        throw std::runtime_error("simulated event observer error");
      }
      return write_str_out("{\"elapsedUs\":15,\"status\":\"ok\"}", resp_ptr,
                           resp_cap);
    }

    if (kind == "decorations") {
      if (handler_name == "throw_decorations") {
        throw std::runtime_error("simulated decoration provider error");
      }
      if (handler_name == "provide_sample_decorations") {
        long long first_len = req.at("firstBlockLenUtf8").i;
        long long end = std::min<long long>(first_len, 5);
        if (req.at("firstBlockId").kind == JVal::Str && end > 0) {
          std::string bid = req.at("firstBlockId").s;
          std::string resp =
              "{\"elapsedUs\":20,\"items\":[{\"blockId\":" + json_escape(bid) +
              ",\"end\":" + std::to_string(end) +
              ",\"id\":\"900001\",\"kind\":\"ext.sample_highlight\","
              "\"priority\":10,\"start\":0}],\"status\":\"ok\"}";
          return write_str_out(resp, resp_ptr, resp_cap);
        }
      }
      return write_str_out("{\"elapsedUs\":5,\"items\":[],\"status\":\"ok\"}",
                           resp_ptr, resp_cap);
    }

    return -1;
  } catch (const std::exception& ex) {
    // Catch foreign C++ exception at `extern "C"` boundary (`§10.2`, `BND-011`)
    std::string fault =
        "{\"detail\":" + json_escape(ex.what()) +
        ",\"elapsedUs\":10,\"faultKind\":\"threw\",\"status\":\"fault\"}";
    return write_str_out(fault, resp_ptr, resp_cap);
  } catch (...) {
    return -1;
  }
}

extern "C" void pack_on_drop(void* user_data) {
  auto* ctx = static_cast<ExtPackCtx*>(user_data);
  ctx->drop_count.fetch_add(1, std::memory_order_relaxed);
}

std::pair<std::vector<std::string>, std::string> inspect_exported_doc(
    const std::string& doc_json) {
  JVal doc = parse_json(doc_json);
  std::vector<const JVal*> blocks;
  if (doc.has("blocks") && doc.at("blocks").kind == JVal::Arr) {
    for (const auto& b : doc.at("blocks").arr) blocks.push_back(&b);
  }
  std::sort(blocks.begin(), blocks.end(), [](const JVal* a, const JVal* b) {
    return a->at("position").s < b->at("position").s;
  });
  std::vector<std::string> kinds;
  std::string plain;
  for (const JVal* blk : blocks) {
    if (blk->has("type") && blk->at("type").kind == JVal::Str) {
      kinds.push_back(blk->at("type").s);
    }
    if (blk->has("content") && blk->at("content").kind == JVal::Arr) {
      for (const auto& seg : blk->at("content").arr) {
        if (seg.has("text") && seg.at("text").kind == JVal::Str) {
          plain += seg.at("text").s;
        }
      }
    }
  }
  return {kinds, plain};
}

JVal str_vec_to_jval(const std::vector<std::string>& items) {
  JVal arr = JVal::make_arr();
  for (const auto& s : items) arr.arr.push_back(JVal::make_str(s));
  return arr;
}

JVal query_ext_data(uint64_t handle, const std::string& batch_json) {
  JVal res = parse_json(c_call(handle, batch_json));
  return res.at("results").arr.at(0).at("data");
}

std::string evaluate_ext_vector(const JVal& vec) {
  std::string id = vec.at("id").s;
  const JVal& input = vec.at("input");
  bool use_pack =
      input.has("useTestHandlerPack") && input.at("useTestHandlerPack").b;
  const JVal& create_val = input.at("create");
  std::string create_raw = json_dump(create_val);

  ExtPackCtx pack_ctx{};
  RavzHostServicesVTable vt{};
  vt.user_data = &pack_ctx;
  vt.on_ext_identity = pack_on_ext_identity;
  vt.on_ext_handler = pack_on_ext_handler;
  vt.on_drop = pack_on_drop;
  const RavzHostServicesVTable* vt_ptr = use_pack ? &vt : nullptr;

  if (vec.has("expected_error") && vec.at("expected_error").kind == JVal::Str) {
    RavzRustCallStatus st{};
    RavzRustBuffer out = ravz_uniffi_create(to_buf(create_raw), vt_ptr, &st);
    (void)take_buf(out);
    assert(st.code == 1);
    JVal err = parse_json(take_buf(st.error_buf));
    std::string got = err.at("code").s;
    assert(got == vec.at("expected_error").s);
    return "{\"error\":" + json_escape(got) + "}";
  }

  RavzRustCallStatus cst{};
  RavzRustBuffer cbuf = ravz_uniffi_create(to_buf(create_raw), vt_ptr, &cst);
  if (cst.code != 0) {
    throw std::runtime_error(id + ": create failed: " + take_buf(cst.error_buf));
  }
  JVal created = parse_json(take_buf(cbuf));
  uint64_t handle = std::stoull(created.at("handle").s);

  std::vector<JVal> step_statuses;
  std::vector<std::string> resolved_order;
  std::vector<std::string> canonical_mark_order;
  std::vector<JVal> statuses_summary;
  std::vector<std::string> diag_codes;
  std::vector<std::string> ui_item_ids;
  std::vector<std::string> ui_shortcut_hints;
  std::vector<std::string> keymap_matches;
  std::vector<std::string> exported_block_kinds;
  std::vector<std::string> exported_plain_texts;
  bool has_rmf = false;
  bool rmf_val = false;
  std::vector<std::string> without_diag_codes;
  std::vector<std::string> reloaded_block_kinds;

  if (input.has("steps") && input.at("steps").kind == JVal::Arr) {
    for (const auto& step : input.at("steps").arr) {
      std::string op = step.at("op").s;
      if (op == "call") {
        const JVal& batch_val = step.at("batch");
        JVal res_val = parse_json(c_call(handle, json_dump(batch_val)));
        const auto& results = res_val.at("results").arr;
        const auto& reqs = batch_val.at("requests").arr;
        std::vector<std::string> batch_tags;

        for (size_t i = 0; i < results.size(); ++i) {
          std::string req_kind = reqs.at(i).at("kind").s;
          const JVal& rio = results[i];
          std::string st = rio.at("status").s;
          if (st == "ok") {
            batch_tags.push_back("ok");
            const JVal& data = rio.at("data");
            if (req_kind == "query_extensions") {
              resolved_order.clear();
              for (const auto& x : data.at("resolvedOrder").arr)
                resolved_order.push_back(x.s);
              canonical_mark_order.clear();
              for (const auto& x : data.at("canonicalMarkOrder").arr)
                canonical_mark_order.push_back(x.s);
              diag_codes.clear();
              for (const auto& d : data.at("diagnostics").arr)
                diag_codes.push_back(d.at("code").s);
              statuses_summary.clear();
              for (const auto& s : data.at("statuses").arr) {
                JVal m = JVal::make_obj();
                m.obj["id"] = s.at("id");
                m.obj["quarantined"] = s.at("quarantined");
                m.obj["state"] = s.at("state");
                statuses_summary.push_back(m);
              }
            } else if (req_kind == "query_ui_items") {
              ui_item_ids.clear();
              ui_shortcut_hints.clear();
              for (const auto& it : data.at("items").arr) {
                ui_item_ids.push_back(it.at("id").s);
                if (it.has("shortcutHint") &&
                    it.at("shortcutHint").kind == JVal::Str) {
                  ui_shortcut_hints.push_back(it.at("shortcutHint").s);
                }
              }
            } else if (req_kind == "resolve_keymap") {
              std::string m =
                  (data.has("commandId") && data.at("commandId").kind == JVal::Str)
                      ? data.at("commandId").s
                      : "null";
              keymap_matches.push_back(m);
            } else if (req_kind == "export_document") {
              if (data.has("documentJson") &&
                  data.at("documentJson").kind == JVal::Str) {
                auto [kinds, plain] =
                    inspect_exported_doc(data.at("documentJson").s);
                exported_block_kinds = kinds;
                exported_plain_texts.push_back(plain);
              }
            }
          } else if (st == "rejected" || st == "error") {
            batch_tags.push_back(st + ":" + rio.at("error").at("code").s);
          } else {
            batch_tags.push_back(st);
          }
        }
        step_statuses.push_back(str_vec_to_jval(batch_tags));
      } else if (op == "check_reverse_registration_order") {
        JVal rev_create = create_val;
        if (rev_create.has("extensions") &&
            rev_create.at("extensions").kind == JVal::Arr) {
          auto& exts = rev_create.obj["extensions"].arr;
          std::reverse(exts.begin(), exts.end());
        }
        RavzRustCallStatus rst{};
        RavzRustBuffer rbuf =
            ravz_uniffi_create(to_buf(json_dump(rev_create)), vt_ptr, &rst);
        assert(rst.code == 0);
        uint64_t rev_h = std::stoull(parse_json(take_buf(rbuf)).at("handle").s);
        std::string q_batch =
            "{\"batchId\":\"q-ord\",\"onError\":\"stop\",\"protocol\":\"1.0\","
            "\"requests\":[{\"kind\":\"query_extensions\",\"payload\":{}}]}";
        JVal fwd_q = query_ext_data(handle, q_batch);
        JVal rev_q = query_ext_data(rev_h, q_batch);
        has_rmf = true;
        rmf_val = (json_dump(fwd_q.at("resolvedOrder")) ==
                   json_dump(rev_q.at("resolvedOrder"))) &&
                  (fwd_q.at("schemaFingerprint").s ==
                   rev_q.at("schemaFingerprint").s) &&
                  (json_dump(fwd_q.at("canonicalMarkOrder")) ==
                   json_dump(rev_q.at("canonicalMarkOrder")));
        c_dispose(rev_h);
      } else if (op == "roundtrip_without_extensions") {
        std::string exp1_batch =
            "{\"batchId\":\"rt-exp1\",\"onError\":\"stop\",\"protocol\":\"1.0\","
            "\"requests\":[{\"kind\":\"export_document\",\"payload\":{"
            "\"includeFingerprint\":false}}]}";
        std::string saved_json =
            query_ext_data(handle, exp1_batch).at("documentJson").s;

        JVal no_cfg = JVal::make_obj();
        no_cfg.obj["protocol"] = JVal::make_str("1.0");
        no_cfg.obj["documentJson"] = JVal::make_str(saved_json);
        no_cfg.obj["preserveUnknownBlocks"] = JVal::make_bool(true);
        RavzRustCallStatus nst{};
        RavzRustBuffer nbuf =
            ravz_uniffi_create(to_buf(json_dump(no_cfg)), nullptr, &nst);
        assert(nst.code == 0);
        uint64_t no_h = std::stoull(parse_json(take_buf(nbuf)).at("handle").s);

        JVal q_no = query_ext_data(
            no_h,
            "{\"batchId\":\"rt-q\",\"onError\":\"stop\",\"protocol\":\"1.0\","
            "\"requests\":[{\"kind\":\"query_extensions\",\"payload\":{}}]}");
        without_diag_codes.clear();
        for (const auto& d : q_no.at("diagnostics").arr) {
          std::string code = d.at("code").s;
          if (std::find(without_diag_codes.begin(), without_diag_codes.end(),
                        code) == without_diag_codes.end()) {
            without_diag_codes.push_back(code);
          }
        }

        std::string resaved_json =
            query_ext_data(
                no_h,
                "{\"batchId\":\"rt-exp2\",\"onError\":\"stop\",\"protocol\":"
                "\"1.0\",\"requests\":[{\"kind\":\"export_document\","
                "\"payload\":{\"includeFingerprint\":false}}]}")
                .at("documentJson")
                .s;
        c_dispose(no_h);

        JVal reload_cfg = create_val;
        reload_cfg.obj["documentJson"] = JVal::make_str(resaved_json);
        RavzRustCallStatus rel_st{};
        RavzRustBuffer rel_buf =
            ravz_uniffi_create(to_buf(json_dump(reload_cfg)), vt_ptr, &rel_st);
        assert(rel_st.code == 0);
        uint64_t rel_h =
            std::stoull(parse_json(take_buf(rel_buf)).at("handle").s);
        std::string final_doc_str =
            query_ext_data(
                rel_h,
                "{\"batchId\":\"rt-exp3\",\"onError\":\"stop\",\"protocol\":"
                "\"1.0\",\"requests\":[{\"kind\":\"export_document\","
                "\"payload\":{\"includeFingerprint\":false}}]}")
                .at("documentJson")
                .s;
        reloaded_block_kinds = inspect_exported_doc(final_doc_str).first;
        c_dispose(rel_h);
      }
    }
  }

  c_dispose(handle);

  JVal actual = JVal::make_obj();
  actual.obj["canonicalMarkOrder"] = str_vec_to_jval(canonical_mark_order);
  actual.obj["diagnosticCodes"] = str_vec_to_jval(diag_codes);
  actual.obj["exportedBlockKinds"] = str_vec_to_jval(exported_block_kinds);
  actual.obj["exportedPlainTexts"] = str_vec_to_jval(exported_plain_texts);
  actual.obj["keymapMatches"] = str_vec_to_jval(keymap_matches);
  actual.obj["resolvedOrder"] = str_vec_to_jval(resolved_order);
  actual.obj["statuses"] = JVal::make_arr(statuses_summary);
  actual.obj["stepStatuses"] = JVal::make_arr(step_statuses);
  actual.obj["uiItemIds"] = str_vec_to_jval(ui_item_ids);
  actual.obj["uiShortcutHints"] = str_vec_to_jval(ui_shortcut_hints);
  if (has_rmf) actual.obj["reversedMatchesForward"] = JVal::make_bool(rmf_val);
  if (!without_diag_codes.empty()) {
    actual.obj["withoutDiagnosticCodes"] = str_vec_to_jval(without_diag_codes);
  }
  if (!reloaded_block_kinds.empty()) {
    actual.obj["reloadedBlockKinds"] = str_vec_to_jval(reloaded_block_kinds);
  }
  return json_dump(actual);
}

}  // namespace

int main(int argc, char** argv) {
  if (argc < 3) {
    std::cerr << "Usage: phase5_extension_cabi_test <repo_root> "
                 "<rust_ext_report_json_file>\n";
    return 2;
  }
  fs::path root = argv[1];
  JVal rust_report = parse_json(read_file(argv[2]));
  std::map<std::string, std::string> expected_actuals;
  for (const auto& item : rust_report.at("vectors").arr) {
    expected_actuals[item.at("id").s] = json_dump(item.at("actual"));
  }
  assert(expected_actuals.size() == 25);

  // 1. Cross-binding conformance across all 25 `ext` vectors (`§15.3`, `§17`)
  size_t matched = 0;
  for (const auto& f : walk_json(root / "contracts/vectors/extension")) {
    JVal vec = parse_json(read_file(f));
    std::string id = vec.at("id").s;
    std::string got = evaluate_ext_vector(vec);
    const std::string& want = expected_actuals.at(id);
    if (got != want) {
      std::cerr << "Cross-binding ext C-ABI mismatch on " << id
                << "\n  got:  " << got << "\n  want: " << want << "\n";
      return 1;
    }
    ++matched;
  }
  assert(matched == 25);

  // 2. Live C-ABI T2 re-entrancy (`EXT-016`) without deadlock or editor fault
  ExtPackCtx reentry_ctx{};
  RavzHostServicesVTable rvt{};
  rvt.user_data = &reentry_ctx;
  rvt.on_ext_identity = pack_on_ext_identity;
  rvt.on_ext_handler = pack_on_ext_handler;
  rvt.on_drop = pack_on_drop;

  std::string reentry_cfg =
      "{\"protocol\":\"1.0\",\"extensions\":[{\"id\":\"acme.reentry\","
      "\"version\":\"1.0.0\",\"ravzApi\":\"^1.0.0\",\"usesExperimental\":true,"
      "\"capabilities\":[\"commands\",\"handlers\"],\"handlers\":["
      "\"reentrant_dispatch\"],\"contributes\":{\"commands\":[{\"id\":\"acme."
      "reentry.run\",\"handler\":\"reentrant_dispatch\"}]}}]}";
  RavzRustCallStatus rst{};
  RavzRustBuffer rbuf = ravz_uniffi_create(to_buf(reentry_cfg), &rvt, &rst);
  assert(rst.code == 0);
  uint64_t rh = std::stoull(parse_json(take_buf(rbuf)).at("handle").s);
  reentry_ctx.live_handle_for_reentry = rh;

  JVal re_res = parse_json(
      c_call(rh,
             "{\"protocol\":\"1.0\",\"batchId\":\"re-1\",\"onError\":\"stop\","
             "\"requests\":[{\"kind\":\"ext_command\",\"payload\":{"
             "\"commandId\":\"acme.reentry.run\"}}]}"));
  assert(reentry_ctx.observed_live_reentrant_code);
  assert(re_res.at("results").arr.at(0).at("status").s == "rejected");
  assert(re_res.at("results").arr.at(0).at("error").at("code").s == "EXT-016");
  c_dispose(rh);
  assert(reentry_ctx.drop_count.load() == 1);

  // 3. 10,000-cycle extension handler register/activate/invoke/dispose leak gate
  // under ASan/LSan (`§15.3`, `§18.2`)
  ExtPackCtx leak_ctx{};
  RavzHostServicesVTable lvt{};
  lvt.user_data = &leak_ctx;
  lvt.on_ext_identity = pack_on_ext_identity;
  lvt.on_ext_handler = pack_on_ext_handler;
  lvt.on_drop = pack_on_drop;

  std::string echo_cfg =
      "{\"protocol\":\"1.0\",\"extensions\":[{\"id\":\"acme.echo\","
      "\"version\":\"1.0.0\",\"ravzApi\":\"^1.0.0\",\"usesExperimental\":true,"
      "\"capabilities\":[\"commands\",\"handlers\"],\"handlers\":["
      "\"echo_insert\"],\"contributes\":{\"commands\":[{\"id\":\"acme.echo."
      "run\",\"handler\":\"echo_insert\"}]}}]}";
  std::string echo_call =
      "{\"protocol\":\"1.0\",\"batchId\":\"lk-1\",\"onError\":\"stop\","
      "\"requests\":[{\"kind\":\"ext_command\",\"payload\":{\"commandId\":"
      "\"acme.echo.run\"}}]}";

  for (int i = 0; i < 10000; ++i) {
    RavzRustCallStatus st{};
    RavzRustBuffer b = ravz_uniffi_create(to_buf(echo_cfg), &lvt, &st);
    assert(st.code == 0);
    uint64_t h = std::stoull(parse_json(take_buf(b)).at("handle").s);
    JVal r = parse_json(c_call(h, echo_call));
    assert(r.at("results").arr.at(0).at("status").s == "ok");
    c_dispose(h);
  }
  assert(leak_ctx.drop_count.load() == 10000);

  std::cout << "[PASS] phase5_extension_cabi_test: 25/25 ext vectors "
               "byte-identical, live C-ABI EXT-016 re-entrancy + C++ exception "
               "containment, and 10,000 ASan/LSan handler cycles (0 leaks).\n";
  return 0;
}
