#ifndef VESPER_DESKTOP_H
#define VESPER_DESKTOP_H

#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

typedef struct DesktopDownloadPlan DesktopDownloadPlan;

typedef struct DesktopDownloads DesktopDownloads;

typedef struct DesktopOpen DesktopOpen;

typedef struct DesktopSession DesktopSession;

typedef struct TexturePlayer TexturePlayer;

typedef struct DesktopFrame {
  uint8_t *bytes;
  size_t len;
  uint32_t width;
  uint32_t height;
  uint8_t transfer;
  uint8_t primaries;
} DesktopFrame;

struct DesktopOpen *vesper_desktop_open_token(void);

/**
 * # Safety
 * The token stays live through the call. Cancellation can run concurrently with open.
 */
void vesper_desktop_cancel(const struct DesktopOpen *token);

/**
 * # Safety
 * Release an open token exactly once after every open/cancel operation finishes.
 */
void vesper_desktop_free_token(struct DesktopOpen *token);

/**
 * # Safety
 * Supply a live token, a UTF-8 C string, writable error output, and a retained
 * thread-safe callback context. Its release callback runs once, including after failed opens.
 */
struct DesktopSession *vesper_desktop_open(const struct DesktopOpen *token,
                                           const char *source,
                                           void *context,
                                           void (*ready)(void*),
                                           void (*release)(void*),
                                           char **error);

/**
 * Opens a source with its own media headers and external subtitle declarations.
 *
 * # Safety
 * Same ownership contract as vesper_desktop_open. Both source and options are
 * borrowed UTF-8 C strings through this call. Options is a JSON object.
 */
struct DesktopSession *vesper_desktop_open_with_options(const struct DesktopOpen *token,
                                                        const char *source,
                                                        const char *options,
                                                        void *context,
                                                        void (*ready)(void*),
                                                        void (*release)(void*),
                                                        char **error);

/**
 * # Safety
 * Transfer a live, exclusively owned session from open exactly once.
 */
void vesper_desktop_close(struct DesktopSession *session);

/**
 * # Safety
 * The caller serializes access to the live session and supplies valid C strings.
 * Free each non-null result using vesper_desktop_free_string. An idle poll returns null.
 */
char *vesper_desktop_request(struct DesktopSession *session,
                             const char *name,
                             const char *arguments);

/**
 * # Safety
 * The caller owns the live session exclusively and supplies an empty frame output.
 * Free any returned pixels exactly once, independently of the session lifetime.
 */
char *vesper_desktop_take_frame(struct DesktopSession *session, struct DesktopFrame *out);

/**
 * # Safety
 * Return the exact pointer and length received from vesper_desktop_take_frame, once.
 */
void vesper_desktop_free_pixels(uint8_t *bytes, size_t len);

/**
 * # Safety
 * Return a string allocated by this library exactly once.
 */
void vesper_desktop_free_string(char *value);

/**
 * # Safety
 * Supply a live NUL-terminated directory and an error output. Free the returned session once.
 */
struct DesktopDownloads *vesper_downloads_open(const char *directory,
                                               bool auto_start,
                                               char **error);

/**
 * # Safety
 * The caller retains the strings and cancellation token until planning returns.
 * Free a returned plan once, or transfer it to vesper_downloads_create.
 */
struct DesktopDownloadPlan *vesper_downloads_plan(const char *args,
                                                  const struct DesktopOpen *token,
                                                  char **error);

/**
 * # Safety
 * The session is exclusively borrowed. Ownership of the live plan transfers on every outcome.
 */
char *vesper_downloads_create(struct DesktopDownloads *session, struct DesktopDownloadPlan *plan);

/**
 * # Safety
 * Release a plan not submitted to create exactly once.
 */
void vesper_downloads_discard_plan(struct DesktopDownloadPlan *plan);

/**
 * # Safety
 * Caller serializes requests and retains the method string. Free each non-null returned string.
 */
char *vesper_downloads_request(struct DesktopDownloads *session,
                               const char *name,
                               uint64_t task_id);

/**
 * # Safety
 * Dispose a live session once, after all requests have finished.
 */
void vesper_downloads_close(struct DesktopDownloads *session);

/**
 * # Safety
 * The host transfers a retained context supporting thread-safe ready/release callbacks.
 */
struct TexturePlayer *vesper_texture_create(void *context,
                                            void (*ready)(void*),
                                            void (*release)(void*));

/**
 * # Safety
 * Submit and destroy must be serialized on the platform thread. The UTF-8 JSON is borrowed.
 */
bool vesper_texture_submit(const struct TexturePlayer *player, const char *wire);

/**
 * # Safety
 * Supply the live handle. Free non-null results with vesper_desktop_free_string.
 */
char *vesper_texture_drain(const struct TexturePlayer *player);

/**
 * # Safety
 * Called on the raster thread with a live handle. 1 returns owned RGBA pixels, 0
 * retains the prior frame, and -1 clears it. Return pixels with vesper_desktop_free_pixels.
 */
int32_t vesper_texture_pixels(const struct TexturePlayer *player, struct DesktopFrame *out);

/**
 * # Safety
 * Release exactly once after the last host access, including raster callbacks.
 */
void vesper_texture_destroy(struct TexturePlayer *player);

#endif  /* VESPER_DESKTOP_H */
