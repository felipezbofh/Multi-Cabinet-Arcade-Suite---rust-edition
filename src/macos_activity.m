// Small ObjC helper for the macOS frame pacer (see src/main.rs, `macos_loop`).
//
// On recent macOS, NSProcessInfo's 2-argument `beginActivityWithOptions:reason:`
// throws NSInvalidArgumentException ("called with a nil expiration block") when the
// options include NSActivityLatencyCritical; the 3-argument
// `beginActivityWithOptions:reason:expirationHandler:` variant accepts any options
// as long as a real expiration block is passed. These wrappers centralize the raw
// objc_msgSend plumbing (and catch any exception so it can't unwind through the
// `extern "C"` NSView draw callback and abort the process).
#include <stdio.h>
#include <string.h>
#include <stdint.h>
#include <Block.h>
#include <objc/runtime.h>
#include <objc/message.h>

// Set to 1 when the last begin call threw, with name/reason recorded (diagnostic).
static int g_threw;
static char g_exc_name[256];
static char g_exc_reason[512];

static void note_exc(id e) {
    g_threw = 1;
    g_exc_name[0] = 0;
    g_exc_reason[0] = 0;
    id n = ((id (*)(id, SEL))objc_msgSend)(e, @selector(name));
    id r = ((id (*)(id, SEL))objc_msgSend)(e, @selector(reason));
    const char* ns = ((const char* (*)(id, SEL))objc_msgSend)(n, @selector(UTF8String));
    const char* rs = ((const char* (*)(id, SEL))objc_msgSend)(r, @selector(UTF8String));
    if (ns) snprintf(g_exc_name, sizeof g_exc_name, "%s", ns);
    if (rs) snprintf(g_exc_reason, sizeof g_exc_reason, "%s", rs);
}

// 2-argument API. Returns the activity token, or NULL if the call threw.
void* arc_activity_begin(void* pinfo, uint64_t opts, void* reason) {
    g_threw = 0;
    void* token = NULL;
    @try {
        token = ((void* (*)(id, SEL, uint64_t, id))objc_msgSend)(
            (id)pinfo,
            sel_registerName("beginActivityWithOptions:reason:"),
            opts,
            (id)reason);
    } @catch (id e) { note_exc(e); }
    return token;
}

// 3-argument API with an expiration block. Returns the activity token, or NULL if it threw.
void* arc_activity_begin3(void* pinfo, uint64_t opts, void* reason, void* exp_block) {
    g_threw = 0;
    void* token = NULL;
    @try {
        token = ((void* (*)(id, SEL, uint64_t, id, id))objc_msgSend)(
            (id)pinfo,
            sel_registerName("beginActivityWithOptions:reason:expirationHandler:"),
            opts,
            (id)reason,
            (id)exp_block);
    } @catch (id e) { note_exc(e); }
    return token;
}

// No-op expiration block (+1 retain; caller releases after the begin call).
void* arc_noop_block(void) {
    void (^b)(void) = ^{};
    return Block_copy(b);
}

// Does pinfo implement the 3-argument begin API (macOS 15+)?
int arc_pinfo_supports3(void* pinfo) {
    return ((char (*)(id, SEL, SEL))objc_msgSend)(
        (id)pinfo,
        sel_registerName("respondsToSelector:"),
        sel_registerName("beginActivityWithOptions:reason:expirationHandler:"));
}

const char* arc_exc_name(void) { return g_exc_name; }
const char* arc_exc_reason(void) { return g_exc_reason; }
int arc_exc_threw(void) { return g_threw; }
