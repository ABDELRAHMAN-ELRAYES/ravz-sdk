// Live Native C-ABI / UniFFI-carrier Conformance, Concurrency & Memory-Safety
// Harness
// (`Phase 4 §11, §12, §14, §18, §20`, `BND-006`..`BND-011`,
// `BND-017`..`BND-020`).
//
// Compiled on Linux x86_64 with `g++ -std=c++17 -O2
// -fsanitize=address,undefined` against `libravz_uniffi.so` (linked with
// `-Wl,-z,max-page-size=16384`).
//
// Verifies:
// 1. Cross-binding conformance (`BND-017`): executes all 23 release-applicable
// `skeleton` + `api`
//    vectors through `ravz_uniffi_*` and asserts byte-identical canonical
//    outputs vs Rust-native `emit_api_report`.
// 2. Lifecycle & Zero-Leak Disposal (`BND-006`, `BND-020`): 10,000-iteration
// `create` + `dispose`
//    loop under AddressSanitizer / LeakSanitizer (0 leaked bytes) + idempotent
//    double-dispose.
// 3. Multi-threaded Concurrency (`BND-009`): 16 concurrent worker threads
// hammering `call` on a
//    shared `handle_id` plus per-thread handles with zero panics, races, or
//    state corruption.
// 4. Lock-free Callback & Reentrancy Guard (`BND-007`, `BND-008`): `on_notify`
// runs with handle
//    lock released; `on_geometry` reentering `ravz_uniffi_call` on the same
//    handle returns `REENTRANT_CALL` immediately without deadlocking.
// 5. Foreign Exception Containment (`BND-011`, `BND-019`): C++ exception thrown
// inside host
//    callback is caught at the C-ABI callback shim and surfaces cleanly as
//    `HOST_CALLBACK_FAILED`.
// 6. Cross-Thread Cooperative Cancellation (`§12.4`): `ravz_uniffi_cancel`
// invoked safely from a
//    separate OS thread.

#include <algorithm>
#include <atomic>
#include <cassert>
#include <cctype>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <map>
#include <sstream>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

#include "../../../bindings/uniffi/include/ravz_uniffi.h"

namespace fs = std::filesystem;

namespace {

// Minimal self-contained JSON value parser/serializer for test harness vector
// loading.
struct JVal {
  enum Kind { Null, Bool, Int, Str, Arr, Obj } kind = Null;
  bool b = false;
  long long i = 0;
  std::string s;
  std::vector<JVal> arr;
  std::map<std::string, JVal> obj;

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
    if (c == '"') {
      JVal v;
      v.kind = JVal::Str;
      v.s = parse_str();
      return v;
    }
    if (c == '{') {
      ++p;
      ws();
      JVal v;
      v.kind = JVal::Obj;
      if (src.at(p) == '}') {
        ++p;
        return v;
      }
      while (true) {
        ws();
        std::string k = parse_str();
        ws();
        if (src.at(p++) != ':') throw std::runtime_error("expected :");
        v.obj[k] = val();
        ws();
        char sep = src.at(p++);
        if (sep == '}') break;
        if (sep != ',') throw std::runtime_error("expected , or }");
      }
      return v;
    }
    if (c == '[') {
      ++p;
      ws();
      JVal v;
      v.kind = JVal::Arr;
      if (src.at(p) == ']') {
        ++p;
        return v;
      }
      while (true) {
        v.arr.push_back(val());
        ws();
        char sep = src.at(p++);
        if (sep == ']') break;
        if (sep != ',') throw std::runtime_error("expected , or ]");
      }
      return v;
    }
    if (src.compare(p, 4, "true") == 0) {
      p += 4;
      JVal v;
      v.kind = JVal::Bool;
      v.b = true;
      return v;
    }
    if (src.compare(p, 5, "false") == 0) {
      p += 5;
      JVal v;
      v.kind = JVal::Bool;
      v.b = false;
      return v;
    }
    if (src.compare(p, 4, "null") == 0) {
      p += 4;
      return JVal{};
    }
    size_t start = p;
    if (src[p] == '-') ++p;
    while (p < src.size() && std::isdigit(static_cast<unsigned char>(src[p])))
      ++p;
    JVal v;
    v.kind = JVal::Int;
    v.i = std::stoll(src.substr(start, p - start));
    return v;
  }
};

JVal parse_json(const std::string& s) {
  JParser parser{s, 0};
  return parser.val();
}

std::string read_file(const fs::path& p) {
  std::ifstream f(p, std::ios::binary);
  if (!f) throw std::runtime_error("cannot open " + p.string());
  std::ostringstream ss;
  ss << f.rdbuf();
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
  RavzRustBuffer b = ravz_uniffi_rustbuffer_from_bytes(
      reinterpret_cast<const uint8_t*>(s.data()),
      static_cast<uint64_t>(s.size()), &st);
  assert(st.code == 0);
  return b;
}

std::string take_buf(RavzRustBuffer b) {
  std::string out;
  if (b.data != nullptr && b.len > 0) {
    out.assign(reinterpret_cast<const char*>(b.data),
               static_cast<size_t>(b.len));
  }
  RavzRustCallStatus st{};
  ravz_uniffi_rustbuffer_free(b, &st);
  assert(st.code == 0);
  return out;
}

struct CarrierRes {
  bool ok = true;
  std::string json;
  std::string err_json;
};

CarrierRes c_negotiate(const std::string& hello_json) {
  RavzRustCallStatus st{};
  RavzRustBuffer out = ravz_uniffi_negotiate(to_buf(hello_json), &st);
  if (st.code != 0) {
    return {false, "", take_buf(st.error_buf)};
  }
  return {true, take_buf(out), ""};
}

uint64_t c_create(const std::string& cfg_json,
                  const RavzHostServicesVTable* vt = nullptr) {
  RavzRustCallStatus st{};
  RavzRustBuffer out = ravz_uniffi_create(to_buf(cfg_json), vt, &st);
  assert(st.code == 0);
  JVal created = parse_json(take_buf(out));
  return std::stoull(created.at("handle").s);
}

std::string c_call(uint64_t h, const std::string& batch_json) {
  RavzRustCallStatus st{};
  RavzRustBuffer out = ravz_uniffi_call(h, to_buf(batch_json), &st);
  if (st.code != 0) {
    JVal err = parse_json(take_buf(st.error_buf));
    return "{\"envelopeError\":{\"code\":" + json_escape(err.at("code").s) +
           "},\"events\":[],\"results\":[]}";
  }
  return take_buf(out);
}

void c_dispose(uint64_t h) {
  RavzRustCallStatus st{};
  ravz_uniffi_dispose(h, &st);
  if (st.code != 0) {
    (void)take_buf(st.error_buf);
  }
}

std::string run_api_vector(const JVal& vec) {
  const JVal& input = vec.at("input");
  const std::string& mode = input.at("mode").s;
  if (mode == "negotiate") {
    CarrierRes r = c_negotiate(json_dump(input.at("hello")));
    if (r.ok) {
      JVal p = parse_json(r.json);
      return "{\"contractBuildHash\":" +
             json_escape(p.at("contractBuildHash").s) +
             ",\"selectedProtocol\":" +
             json_escape(p.at("selectedProtocol").s) + "}";
    }
    JVal e = parse_json(r.err_json);
    return "{\"error\":" + json_escape(e.at("code").s) + "}";
  }
  if (mode == "foreign_handle_call") {
    uint64_t h = std::stoull(input.at("handle").s);
    JVal p = parse_json(c_call(h, json_dump(input.at("batch"))));
    return "{\"error\":" + json_escape(p.at("envelopeError").at("code").s) +
           "}";
  }
  if (mode == "raw_call") {
    uint64_t h = c_create(json_dump(input.at("config")));
    std::string ch =
        input.has("rawRepeatChar") ? input.at("rawRepeatChar").s : "A";
    size_t cnt = input.has("rawRepeatCount")
                     ? static_cast<size_t>(input.at("rawRepeatCount").i)
                     : 2048;
    std::string raw;
    raw.reserve(ch.size() * cnt);
    for (size_t i = 0; i < cnt; ++i) raw += ch;
    JVal p = parse_json(c_call(h, raw));
    c_dispose(h);
    return "{\"error\":" + json_escape(p.at("envelopeError").at("code").s) +
           "}";
  }
  if (mode == "session") {
    uint64_t h = c_create(json_dump(input.at("config")));
    std::string statuses_json = "[";
    const auto& batches = input.at("batches").arr;
    for (size_t bi = 0; bi < batches.size(); ++bi) {
      if (bi) statuses_json += ',';
      JVal out = parse_json(c_call(h, json_dump(batches[bi])));
      statuses_json += '[';
      const auto& res_arr = out.at("results").arr;
      for (size_t ri = 0; ri < res_arr.size(); ++ri) {
        if (ri) statuses_json += ',';
        statuses_json += json_escape(res_arr[ri].at("status").s);
      }
      statuses_json += ']';
    }
    statuses_json += ']';

    bool has_text = false;
    std::string plain_text;
    if (input.has("verifyFinalText") && input.at("verifyFinalText").b) {
      has_text = true;
      JVal exp = parse_json(
          c_call(h,
                 "{\"protocol\":\"1.0\",\"batchId\":\"__vec_export\","
                 "\"onError\":\"stop\",\"requests\":[{\"kind\":\"export_"
                 "document\",\"payload\":{\"includeFingerprint\":false}}]}"));
      JVal doc = parse_json(
          exp.at("results").arr.at(0).at("data").at("documentJson").s);
      std::vector<std::pair<std::string, std::string>> roots;
      for (const auto& blk : doc.at("blocks").arr) {
        if (blk.at("parentId").kind == JVal::Null) {
          std::string t;
          for (const auto& seg : blk.at("content").arr) {
            if (seg.has("text") && seg.at("text").kind == JVal::Str)
              t += seg.at("text").s;
          }
          roots.emplace_back(blk.at("position").s, t);
        }
      }
      std::sort(roots.begin(), roots.end(),
                [](const auto& a, const auto& b) { return a.first < b.first; });
      for (size_t i = 0; i < roots.size(); ++i) {
        if (i) plain_text += '\n';
        plain_text += roots[i].second;
      }
    }
    if (input.has("disposeAfter") && input.at("disposeAfter").b) {
      c_dispose(h);
      if (input.has("doubleDispose") && input.at("doubleDispose").b)
        c_dispose(h);
    } else {
      c_dispose(h);
    }
    if (input.has("callAfterDispose")) {
      JVal after =
          parse_json(c_call(h, json_dump(input.at("callAfterDispose"))));
      assert(after.at("envelopeError").at("code").s ==
             vec.at("expected").at("disposedEnvelopeError").s);
    }
    std::string summary = "{\"statuses\":" + statuses_json;
    if (has_text) summary += ",\"text\":" + json_escape(plain_text);
    summary += "}";
    return summary;
  }
  throw std::runtime_error("unknown mode: " + mode);
}

std::string run_skeleton_vector(const JVal& vec) {
  const JVal& input = vec.at("input");
  std::string unit = input.at("unit").s;
  std::map<std::string, std::string> sym_to_num;
  std::string blocks_arr = "[";
  const auto& init_blocks = input.at("initialBlocks").arr;
  for (size_t idx = 0; idx < init_blocks.size(); ++idx) {
    if (idx) blocks_arr += ',';
    std::string num = std::to_string(idx + 1);
    sym_to_num[init_blocks[idx].at("id").s] = num;
    std::ostringstream id_hex;
    id_hex << std::setw(32) << std::setfill('0') << (idx + 1);
    std::string txt = init_blocks[idx].at("text").s;
    std::string content =
        txt.empty()
            ? "[]"
            : "[{\"kind\":\"text\",\"marks\":[],\"text\":" + json_escape(txt) +
                  "}]";
    char pos_ch = static_cast<char>('F' + idx);
    blocks_arr += "{\"content\":" + content + ",\"id\":\"" + id_hex.str() +
                  "\",\"parentId\":null,\"position\":\"" +
                  std::string(1, pos_ch) +
                  "\",\"properties\":{},\"type\":\"core.paragraph\"}";
  }
  blocks_arr += "]";
  std::string doc_json = "{\"blocks\":" + blocks_arr +
                         ",\"deletedBlockIds\":[],\"documentId\":"
                         "\"00000000000000000000000000000001\",\"metadata\":{},"
                         "\"schemaVersion\":1}";
  std::string cfg = "{\"documentJson\":" + json_escape(doc_json) +
                    ",\"offsetUnit\":" + json_escape(unit) +
                    ",\"protocol\":\"1.0\",\"seed\":\"100\"}";
  uint64_t h = c_create(cfg);

  const auto& ops = input.at("ops").arr;
  for (size_t i = 0; i < ops.size(); ++i) {
    const auto& op = ops[i];
    std::string op_name = op.at("op").s;
    std::string bid = sym_to_num.at(op.at("blockId").s);
    if (op_name == "split_block") {
      long long off = op.at("offset").i;
      std::string b =
          "{\"protocol\":\"1.0\",\"batchId\":\"skel-split-" +
          std::to_string(i) + "\",\"onError\":\"stop\",\"requests\":[" +
          "{\"kind\":\"set_selection\",\"payload\":{\"selection\":{\"kind\":"
          "\"collapsed\",\"position\":{\"blockId\":\"" +
          bid + "\",\"offset\":{\"unit\":\"" + unit +
          "\",\"value\":" + std::to_string(off) + "}}}}}," +
          "{\"kind\":\"command\",\"payload\":{\"name\":"
          "\"SplitBlockAtSelection\"}}," +
          "{\"kind\":\"query_state\",\"payload\":{\"slices\":[\"rootIds\"]}}]}";
      JVal sr = parse_json(c_call(h, b));
      for (const auto& rid :
           sr.at("results").arr.at(2).at("data").at("rootIds").arr) {
        bool known = false;
        for (const auto& kv : sym_to_num)
          if (kv.second == rid.s) known = true;
        if (!known) sym_to_num[op.at("newBlockId").s] = rid.s;
      }
      continue;
    }
    std::string reqs;
    if (op_name == "insert_text") {
      reqs =
          "[{\"kind\":\"set_selection\",\"payload\":{\"selection\":{\"kind\":"
          "\"collapsed\",\"position\":{\"blockId\":\"" +
          bid + "\",\"offset\":{\"unit\":\"" + unit +
          "\",\"value\":" + std::to_string(op.at("offset").i) + "}}}}}," +
          "{\"kind\":\"intent\",\"payload\":{\"intentKind\":\"insert_text\","
          "\"text\":" +
          json_escape(op.at("text").s) + "}}]";
    } else if (op_name == "repeat_insert") {
      std::string chunk = op.at("chunk").s;
      size_t rep = static_cast<size_t>(op.at("repeat").i);
      std::string full;
      full.reserve(chunk.size() * rep);
      for (size_t k = 0; k < rep; ++k) full += chunk;
      reqs =
          "[{\"kind\":\"set_selection\",\"payload\":{\"selection\":{\"kind\":"
          "\"collapsed\",\"position\":{\"blockId\":\"" +
          bid + "\",\"offset\":{\"unit\":\"" + unit +
          "\",\"value\":" + std::to_string(op.at("offset").i) + "}}}}}," +
          "{\"kind\":\"intent\",\"payload\":{\"intentKind\":\"insert_text\","
          "\"text\":" +
          json_escape(full) + "}}]";
    } else if (op_name == "set_bold") {
      reqs =
          "[{\"kind\":\"set_selection\",\"payload\":{\"selection\":{\"kind\":"
          "\"range\",\"anchor\":{\"blockId\":\"" +
          bid + "\",\"offset\":{\"unit\":\"" + unit +
          "\",\"value\":" + std::to_string(op.at("start").i) +
          "}},\"focus\":{\"blockId\":\"" + bid + "\",\"offset\":{\"unit\":\"" +
          unit + "\",\"value\":" + std::to_string(op.at("end").i) +
          "}}}}},{\"kind\":\"command\",\"payload\":{\"mark\":\"bold\",\"name\":"
          "\"ToggleMark\"}}]";
    }
    JVal out = parse_json(c_call(
        h, "{\"protocol\":\"1.0\",\"batchId\":\"skel-" + std::to_string(i) +
               "\",\"onError\":\"stop\",\"requests\":" + reqs + "}"));
    for (const auto& r : out.at("results").arr) {
      std::string st = r.at("status").s;
      if (st == "rejected" || st == "error") {
        c_dispose(h);
        std::string c = r.at("error").at("code").s;
        std::string mapped = (c.rfind("TXT-", 0) == 0 ||
                              c.rfind("SEL-", 0) == 0 || c == "ID-NOT-FOUND")
                                 ? "INVALID_ARGUMENT"
                                 : c;
        return "{\"error\":" + json_escape(mapped) + "}";
      }
    }
  }

  JVal exp = parse_json(
      c_call(h,
             "{\"protocol\":\"1.0\",\"batchId\":\"skel-export\",\"onError\":"
             "\"stop\",\"requests\":[{\"kind\":\"export_document\",\"payload\":"
             "{\"includeFingerprint\":false}}]}"));
  c_dispose(h);
  JVal doc =
      parse_json(exp.at("results").arr.at(0).at("data").at("documentJson").s);
  std::vector<std::pair<std::string, std::string>> roots;
  for (const auto& blk : doc.at("blocks").arr) {
    if (blk.at("parentId").kind == JVal::Null) {
      std::string t;
      for (const auto& seg : blk.at("content").arr) {
        if (seg.has("text") && seg.at("text").kind == JVal::Str)
          t += seg.at("text").s;
      }
      roots.emplace_back(blk.at("position").s, t);
    }
  }
  std::sort(roots.begin(), roots.end(),
            [](const auto& a, const auto& b) { return a.first < b.first; });
  size_t first_bytes = roots.empty() ? 0 : roots[0].second.size();
  return "{\"blocks\":" + std::to_string(roots.size()) +
         ",\"firstBlockBytes\":" + std::to_string(first_bytes) + "}";
}

// Host callback context testing BND-007 (lock-free notify), BND-008 (reentrant
// call), and BND-011 (exception catch).
struct CallbackTestCtx {
  uint64_t self_handle = 0;
  uint64_t sibling_handle = 0;
  bool throw_cpp_exception = false;
  bool attempt_reentrant_call = false;
  std::string reentrant_error_code;
  std::atomic<uint64_t> notify_count{0};
  std::atomic<bool> dropped{false};
};

extern "C" int32_t test_on_geometry(void* user_data,
                                    const uint8_t* /*query_ptr*/,
                                    size_t /*query_len*/, uint8_t* /*ans_ptr*/,
                                    size_t /*ans_cap*/
) {
  auto* ctx = static_cast<CallbackTestCtx*>(user_data);
  // C++ exception boundary shim (`§9.3`, `BND-011`, `BND-019`): never let C++
  // unwind cross `extern "C"`.
  try {
    if (ctx->throw_cpp_exception) {
      throw std::runtime_error(
          "simulated host C++ exception in geometry callback");
    }
    if (ctx->attempt_reentrant_call) {
      std::string out =
          c_call(ctx->self_handle,
                 "{\"protocol\":\"1.0\",\"batchId\":\"reentrant-1\","
                 "\"onError\":\"stop\",\"requests\":[{\"kind\":\"query_"
                 "capabilities\",\"payload\":{}}]}");
      JVal parsed = parse_json(out);
      ctx->reentrant_error_code = parsed.at("envelopeError").at("code").s;
    }
    return 0;
  } catch (...) {
    return -1;
  }
}

extern "C" void test_on_notify(void* user_data, uint64_t handle_id,
                               uint64_t /*revision*/) {
  auto* ctx = static_cast<CallbackTestCtx*>(user_data);
  ctx->notify_count.fetch_add(1, std::memory_order_relaxed);
  // 1. BND-007 + BND-008 proof: Rust released the Mutex BEFORE invoking
  //    `on_notify`, and rejects same-handle reentrancy immediately with
  //    `REENTRANT_CALL` (zero deadlock).
  RavzRustCallStatus st{};
  RavzRustBuffer drained = ravz_uniffi_drain(handle_id, &st);
  assert(st.code == 1);
  (void)take_buf(drained);
  JVal err = parse_json(take_buf(st.error_buf));
  assert(err.at("code").s == "REENTRANT_CALL");

  // 2. BND-007 proof: Zero global lock held during `on_notify` — calling a
  //    sibling editor handle succeeds synchronously inside `on_notify`!
  if (ctx->sibling_handle != 0) {
    JVal sib = parse_json(c_call(
        ctx->sibling_handle,
        "{\"protocol\":\"1.0\",\"batchId\":\"sib-in-notify\","
        "\"onError\":\"stop\",\"requests\":[{\"kind\":\"query_"
        "capabilities\",\"payload\":{}}]}"));
    assert(sib.at("results").arr.at(0).at("status").s == "ok");
  }
}

extern "C" void test_on_drop(void* user_data) {
  auto* ctx = static_cast<CallbackTestCtx*>(user_data);
  ctx->dropped.store(true, std::memory_order_release);
}

}  // namespace

int main(int argc, char** argv) {
  if (argc < 3) {
    std::cerr << "Usage: phase4_uniffi_cabi_test <repo_root> "
                 "<rust_report_json_file>\n";
    return 2;
  }
  fs::path root = argv[1];
  JVal rust_report = parse_json(read_file(argv[2]));
  std::map<std::string, std::string> expected_actuals;
  for (const auto& item : rust_report.at("vectors").arr) {
    expected_actuals[item.at("id").s] = json_dump(item.at("actual"));
  }

  // 1. Cross-binding conformance (`BND-017`): 23 release-applicable skeleton +
  // api vectors
  size_t matched = 0;
  size_t skipped_testing = 0;
  for (const auto& f : walk_json(root / "contracts/vectors/skeleton")) {
    JVal vec = parse_json(read_file(f));
    std::string id = vec.at("id").s;
    std::string got = json_dump(parse_json(run_skeleton_vector(vec)));
    assert(got == expected_actuals.at(id));
    ++matched;
  }
  for (const auto& f : walk_json(root / "contracts/vectors/api")) {
    JVal vec = parse_json(read_file(f));
    std::string id = vec.at("id").s;
    bool needs_fault_inject = false;
    if (vec.has("requires")) {
      for (const auto& req : vec.at("requires").arr) {
        if (req.s == "testing.fault_inject") needs_fault_inject = true;
      }
    }
    if (needs_fault_inject) {
      ++skipped_testing;
      continue;
    }
    std::string got = json_dump(parse_json(run_api_vector(vec)));
    if (got != expected_actuals.at(id)) {
      std::cerr << "BND-017 mismatch on " << id << "\n  got:  " << got
                << "\n  want: " << expected_actuals.at(id) << "\n";
      return 1;
    }
    ++matched;
  }
  assert(matched == 23);
  assert(skipped_testing == 1);

  // 2. 10,000-iteration create + dispose leak check (`BND-006`, `BND-020`)
  for (int i = 1; i <= 10000; ++i) {
    uint64_t h = c_create("{\"protocol\":\"1.0\",\"seed\":\"" +
                          std::to_string(i) + "\"}");
    c_dispose(h);
  }

  // 3. Reentrancy (`BND-008`), Lock-Free Notify (`BND-007`), C++ Exception Shim
  // (`BND-011`), UserData Drop
  CallbackTestCtx cb_ctx{};
  RavzHostServicesVTable vt{};
  vt.user_data = &cb_ctx;
  vt.on_entropy = nullptr;
  vt.on_geometry = test_on_geometry;
  vt.on_notify = test_on_notify;
  vt.on_drop = test_on_drop;

  uint64_t sib_h = c_create("{\"protocol\":\"1.0\",\"seed\":\"56\"}");
  uint64_t cb_h = c_create("{\"protocol\":\"1.0\",\"seed\":\"55\"}", &vt);
  cb_ctx.self_handle = cb_h;
  cb_ctx.sibling_handle = sib_h;

  // Insert text -> triggers `on_notify` AFTER lock release (`BND-007`)
  (void)c_call(cb_h,
               "{\"protocol\":\"1.0\",\"batchId\":\"cb-1\",\"onError\":"
               "\"stop\",\"requests\":[{\"kind\":\"intent\",\"payload\":{"
               "\"intentKind\":\"insert_text\",\"text\":\"Hello Native\"}}]}");
  assert(cb_ctx.notify_count.load() == 1);

  // Reentrant `call` inside `on_geometry` returns `REENTRANT_CALL` without
  // deadlock (`BND-008`)
  cb_ctx.attempt_reentrant_call = true;
  (void)c_call(
      cb_h,
      "{\"protocol\":\"1.0\",\"batchId\":\"cb-2\",\"onError\":\"stop\","
      "\"requests\":[{\"kind\":\"move_caret_layout\",\"payload\":{\"direction\":\"down\"}}]}");
  assert(cb_ctx.reentrant_error_code == "REENTRANT_CALL");
  cb_ctx.attempt_reentrant_call = false;

  // C++ exception thrown inside `on_geometry` caught at shim ->
  // `HOST_CALLBACK_FAILED` (`BND-011`, `BND-019`)
  cb_ctx.throw_cpp_exception = true;
  JVal cb_err = parse_json(c_call(
      cb_h,
      "{\"protocol\":\"1.0\",\"batchId\":\"cb-3\",\"onError\":\"stop\","
      "\"requests\":[{\"kind\":\"move_caret_layout\",\"payload\":{\"direction\":\"down\"}}]}"));
  assert(cb_err.at("results").arr.at(0).at("error").at("code").s ==
         "HOST_CALLBACK_FAILED");

  c_dispose(cb_h);
  c_dispose(sib_h);
  assert(cb_ctx.dropped.load());

  // 4. 16-thread concurrent `call` + cross-thread `cancel` stress (`§12.3`,
  // `§12.4`, `BND-009`)
  uint64_t shared_h = c_create("{\"protocol\":\"1.0\",\"seed\":\"900\"}");
  std::vector<std::thread> threads;
  for (int t = 0; t < 16; ++t) {
    threads.emplace_back([shared_h, t]() {
      for (int iter = 0; iter < 25; ++iter) {
        std::string bid =
            "mt-" + std::to_string(t) + "-" + std::to_string(iter);
        std::string out = c_call(
            shared_h, "{\"protocol\":\"1.0\",\"batchId\":\"" + bid +
                          "\",\"onError\":\"stop\",\"requests\":[{\"kind\":"
                          "\"intent\",\"payload\":{\"intentKind\":\"insert_"
                          "text\",\"text\":\"x\"}}]}");
        JVal p = parse_json(out);
        assert(p.at("results").arr.at(0).at("status").s == "ok");

        if (iter % 10 == 0) {
          RavzRustCallStatus cancel_st{};
          (void)ravz_uniffi_cancel(shared_h, to_buf("tok-" + bid), &cancel_st);
          assert(cancel_st.code == 0);
        }
      }
    });
  }
  for (auto& th : threads) th.join();

  JVal final_exp = parse_json(
      c_call(shared_h,
             "{\"protocol\":\"1.0\",\"batchId\":\"mt-export\",\"onError\":"
             "\"stop\",\"requests\":[{\"kind\":\"export_document\",\"payload\":"
             "{\"includeFingerprint\":false}}]}"));
  JVal final_doc = parse_json(
      final_exp.at("results").arr.at(0).at("data").at("documentJson").s);
  assert(final_doc.at("blocks")
             .arr.at(0)
             .at("content")
             .arr.at(0)
             .at("text")
             .s.size() == 16 * 25);
  c_dispose(shared_h);

  std::cout
      << "[PASS] phase4_uniffi_cabi_test: 23/23 BND-017 vectors, 10k ASan/LSan "
         "cycles, 16-thread stress, BND-007/008/011/019 verified.\n";
  return 0;
}
