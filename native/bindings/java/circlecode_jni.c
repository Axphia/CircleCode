/**
 * CircleCode Android JNI Bridge (v1.1.9)
 * Connects org.axphia.circlecode.CircleCode (Java/Kotlin) to circlecode.h (Rust C ABI).
 *
 * On Android, resolves symbols from the loaded `libcirclecode_core.so` via dlopen/dlsym
 * so `libcirclecode_jni.so` never embeds host build-machine paths in DT_NEEDED if
 * `libcirclecode_core.so` was built without DT_SONAME.
 */

#include <jni.h>
#include <stddef.h>
#include <stdint.h>
#include "circlecode.h"

#ifdef __ANDROID__
#include <dlfcn.h>

typedef char* (*fn_encode_svg_t)(const char*, size_t, float, int32_t, const char*);
typedef char* (*fn_scan_rgba_json_t)(const uint8_t*, size_t, size_t, size_t, int32_t);
typedef void  (*fn_free_string_t)(char*);

static fn_encode_svg_t p_encode_svg = NULL;
static fn_scan_rgba_json_t p_scan_rgba_json = NULL;
static fn_free_string_t p_free_string = NULL;

static int ensure_core_symbols(void) {
    if (p_encode_svg && p_scan_rgba_json && p_free_string) {
        return 1;
    }
    void* handle = dlopen("libcirclecode_core.so", RTLD_NOW);
    if (!handle) {
        handle = RTLD_DEFAULT;
    }
    p_encode_svg = (fn_encode_svg_t)dlsym(handle, "circlecode_encode_svg");
    p_scan_rgba_json = (fn_scan_rgba_json_t)dlsym(handle, "circlecode_scan_rgba_json");
    p_free_string = (fn_free_string_t)dlsym(handle, "circlecode_free_string");
    return (p_encode_svg && p_scan_rgba_json && p_free_string) ? 1 : 0;
}

#define CALL_ENCODE_SVG       p_encode_svg
#define CALL_SCAN_RGBA_JSON   p_scan_rgba_json
#define CALL_FREE_STRING      p_free_string
#else
static int ensure_core_symbols(void) { return 1; }
#define CALL_ENCODE_SVG       circlecode_encode_svg
#define CALL_SCAN_RGBA_JSON   circlecode_scan_rgba_json
#define CALL_FREE_STRING      circlecode_free_string
#endif

JNIEXPORT jstring JNICALL
Java_org_axphia_circlecode_CircleCode_encodeSvgNative(
    JNIEnv* env,
    jclass clazz,
    jstring payloadStr,
    jint rings,
    jfloat density,
    jboolean loncle,
    jstring centerStr
) {
    (void)clazz;
    if (payloadStr == NULL || !ensure_core_symbols()) return NULL;

    const char* payload = (*env)->GetStringUTFChars(env, payloadStr, NULL);
    const char* center = centerStr != NULL ? (*env)->GetStringUTFChars(env, centerStr, NULL) : "Pay";

    char* svg_ptr = CALL_ENCODE_SVG(
        payload,
        (size_t)(rings <= 0 ? 5 : rings),
        (float)density,
        loncle ? 1 : 0,
        center
    );

    (*env)->ReleaseStringUTFChars(env, payloadStr, payload);
    if (centerStr != NULL) {
        (*env)->ReleaseStringUTFChars(env, centerStr, center);
    }

    if (svg_ptr == NULL) return NULL;
    jstring out = (*env)->NewStringUTF(env, svg_ptr);
    CALL_FREE_STRING(svg_ptr);
    return out;
}

JNIEXPORT jstring JNICALL
Java_org_axphia_circlecode_CircleCode_scanRgbaJsonNative(
    JNIEnv* env,
    jclass clazz,
    jbyteArray rgbaArray,
    jint width,
    jint height,
    jboolean aggressive
) {
    (void)clazz;
    if (rgbaArray == NULL || width <= 0 || height <= 0) {
        return (*env)->NewStringUTF(env, "{\"ok\":false,\"reason\":\"Invalid arguments\"}");
    }
    if (!ensure_core_symbols()) {
        return (*env)->NewStringUTF(env, "{\"ok\":false,\"reason\":\"libcirclecode_core.so symbols unavailable\"}");
    }

    jsize len = (*env)->GetArrayLength(env, rgbaArray);
    jbyte* elems = (*env)->GetByteArrayElements(env, rgbaArray, NULL);
    if (elems == NULL) {
        return (*env)->NewStringUTF(env, "{\"ok\":false,\"reason\":\"JNI buffer lock failed\"}");
    }

    char* json_ptr = CALL_SCAN_RGBA_JSON(
        (const uint8_t*)elems,
        (size_t)len,
        (size_t)width,
        (size_t)height,
        aggressive ? 1 : 0
    );

    (*env)->ReleaseByteArrayElements(env, rgbaArray, elems, JNI_ABORT);

    if (json_ptr == NULL) {
        return (*env)->NewStringUTF(env, "{\"ok\":false,\"reason\":\"Decode error\"}");
    }

    jstring result = (*env)->NewStringUTF(env, json_ptr);
    CALL_FREE_STRING(json_ptr);
    return result;
}
