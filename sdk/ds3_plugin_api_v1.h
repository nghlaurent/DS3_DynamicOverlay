#ifndef DS3_PLUGIN_API_V1_H
#define DS3_PLUGIN_API_V1_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
/* Windows x64 only; C ABI. Both functions must be exported by the DLL.
 * Input JSON and config TOML are immutable UTF-8 buffers with explicit
 * lengths. Caller owns all buffers. No retaining pointers beyond a call.
 * Output UTF-8 JSON in caller memory. Return written byte count, or 0
 * on error; no NUL terminator required. Never write beyond capacity.
 * Called sequentially on render thread ~4Hz; no blocking or game writes.
 */
#define DS3_API_VERSION 1u
#define DS3_MAX_INPUT (1024u * 1024u)
#define DS3_MAX_CONFIG (64u * 1024u)
#define DS3_MAX_OUTPUT (64u * 1024u)
#if defined(_WIN32)
#define DS3_EXPORT __declspec(dllexport)
#else
#define DS3_EXPORT
#endif
DS3_EXPORT uint32_t ds3_plugin_api_version(void);
DS3_EXPORT uint32_t ds3_plugin_update_v1(const uint8_t* input, uint32_t input_len,
    const uint8_t* config, uint32_t config_len, uint8_t* output, uint32_t capacity);
#ifdef __cplusplus
}
#endif
#endif
