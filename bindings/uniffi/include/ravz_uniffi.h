#ifndef RAVZ_UNIFFI_H
#define RAVZ_UNIFFI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct RavzRustBuffer {
    uint64_t capacity;
    uint64_t len;
    uint8_t* data;
} RavzRustBuffer;

typedef struct RavzRustCallStatus {
    int8_t code; /* 0 = OK, 1 = ERROR (ApiError JSON in error_buf), 2 = UNEXPECTED_PANIC */
    RavzRustBuffer error_buf;
} RavzRustCallStatus;

typedef int32_t (*RavzHostEntropyFn)(void* user_data, uint8_t* dest_ptr, size_t dest_len);
typedef int32_t (*RavzHostGeometryFn)(
    void* user_data,
    const uint8_t* query_ptr,
    size_t query_len,
    uint8_t* ans_ptr,
    size_t ans_cap
);
typedef void (*RavzHostNotifyFn)(void* user_data, uint64_t handle_id, uint64_t revision);
typedef void (*RavzHostDropUserDataFn)(void* user_data);
typedef int32_t (*RavzHostExtIdentityFn)(
    void* user_data,
    const uint8_t* ext_ptr,
    size_t ext_len,
    uint8_t* out_ptr,
    size_t out_cap
);
typedef int32_t (*RavzHostExtHandlerFn)(
    void* user_data,
    const uint8_t* req_ptr,
    size_t req_len,
    uint8_t* resp_ptr,
    size_t resp_cap
);

typedef struct RavzHostServicesVTable {
    void* user_data;
    RavzHostEntropyFn on_entropy;
    RavzHostGeometryFn on_geometry;
    RavzHostNotifyFn on_notify;
    RavzHostDropUserDataFn on_drop;
    RavzHostExtIdentityFn on_ext_identity;
    RavzHostExtHandlerFn on_ext_handler;
} RavzHostServicesVTable;

RavzRustBuffer ravz_uniffi_rustbuffer_from_bytes(
    const uint8_t* bytes,
    uint64_t len,
    RavzRustCallStatus* out_status
);

void ravz_uniffi_rustbuffer_free(RavzRustBuffer buf, RavzRustCallStatus* out_status);

RavzRustBuffer ravz_uniffi_negotiate(
    RavzRustBuffer hello_json,
    RavzRustCallStatus* out_status
);

RavzRustBuffer ravz_uniffi_create(
    RavzRustBuffer config_json,
    const RavzHostServicesVTable* services_opt,
    RavzRustCallStatus* out_status
);

RavzRustBuffer ravz_uniffi_call(
    uint64_t handle_id,
    RavzRustBuffer batch_json,
    RavzRustCallStatus* out_status
);

RavzRustBuffer ravz_uniffi_drain(
    uint64_t handle_id,
    RavzRustCallStatus* out_status
);

void ravz_uniffi_dispose(
    uint64_t handle_id,
    RavzRustCallStatus* out_status
);

uint8_t ravz_uniffi_cancel(
    uint64_t handle_id,
    RavzRustBuffer token_id_utf8,
    RavzRustCallStatus* out_status
);

uint64_t ravz_uniffi_crossing_count(void);
void ravz_uniffi_reset_crossing_count(void);

#ifdef __cplusplus
}
#endif

#endif /* RAVZ_UNIFFI_H */
