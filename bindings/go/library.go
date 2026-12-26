// Package logifos binds the logifos math formula engine through its C ABI
// (crates/logifos-ffi) with dlopen: the engine library is loaded at run time
// by path, no compile-time coupling — the Ruby ffi tier's shape.
//
// The transport is logifos_request_v1: length-delimited UTF-8 JSON request
// and reply envelopes (ABI 1, schema 1), every reply owned by the library and
// released through the same loaded library's logifos_buffer_free_v1.
package logifos

/*
#cgo linux LDFLAGS: -ldl
#include <dlfcn.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct logifos_buffer {
    uint8_t *ptr;
    size_t len;
} logifos_buffer;

typedef uint32_t (*logifos_u32_fn)(void);
typedef uint64_t (*logifos_u64_fn)(void);
typedef const char *(*logifos_cstr_fn)(void);
typedef uint32_t (*logifos_request_fn)(const uint8_t *input, size_t len, logifos_buffer *out);
typedef void (*logifos_free_fn)(logifos_buffer reply);

static void *lf_dlopen(const char *path) { return dlopen(path, RTLD_NOW | RTLD_LOCAL); }
static void *lf_dlsym(void *handle, const char *name) { return dlsym(handle, name); }
static const char *lf_dlerror(void) { return dlerror(); }

// Function and object pointers are not interchangeable in strict C: move the
// dlsym result through memcpy into a typed function pointer.
static uint32_t lf_u32(void *fn) { logifos_u32_fn f; memcpy(&f, &fn, sizeof f); return f(); }
static uint64_t lf_u64(void *fn) { logifos_u64_fn f; memcpy(&f, &fn, sizeof f); return f(); }
static const char *lf_cstr(void *fn) { logifos_cstr_fn f; memcpy(&f, &fn, sizeof f); return f(); }
static uint32_t lf_request(void *fn, const uint8_t *input, size_t len, logifos_buffer *out) {
    logifos_request_fn f; memcpy(&f, &fn, sizeof f); return f(input, len, out);
}
static void lf_free(void *fn, logifos_buffer reply) {
    logifos_free_fn f; memcpy(&f, &fn, sizeof f); f(reply);
}
*/
import "C"

import (
	"fmt"
	"os"
	"runtime"
	"unsafe"
)

// Feature bits logifos_features advertises (logifos.h): the length-delimited
// transport, the JSON envelope, and MathML-to-SVG rendering.
const (
	FeatureBufferV1 uint64 = 1
	FeatureJSONV1   uint64 = 2
	FeatureRender   uint64 = 4
)

// requiredFeatures is what this binding's request path relies on.
const requiredFeatures = FeatureBufferV1 | FeatureJSONV1

// Transport status codes of logifos_request_v1 (logifos.h).
const (
	statusInvalidRequest   = 1
	statusAllocationFailed = 2
	statusInternalError    = 3
)

// TransportError is a failure below the JSON envelope: the library refused the
// call itself. OK replies (including JSON refusals) never surface here.
type TransportError struct {
	Status uint32
}

func (e *TransportError) Error() string {
	name := "UNKNOWN_TRANSPORT_STATUS"
	switch e.Status {
	case statusInvalidRequest:
		name = "INVALID_REQUEST"
	case statusAllocationFailed:
		name = "ALLOCATION_FAILED"
	case statusInternalError:
		name = "INTERNAL_ERROR"
	}
	return fmt.Sprintf("logifos native transport failed: %s (%d)", name, e.Status)
}

// CompatibilityError: the loaded library does not speak ABI 1 and schema 1,
// or lacks a transport feature this binding requires.
type CompatibilityError struct {
	Message string
}

func (e *CompatibilityError) Error() string { return e.Message }

// ProtocolError: the library answered something that is not the pinned
// envelope or the result shape it promised.
type ProtocolError struct {
	Message string
}

func (e *ProtocolError) Error() string { return e.Message }

// Refusal is the engine's typed refusal: the code, the JSON path inside the
// request, the stage and the bounded message. Every operation returns it as
// an error when the engine refuses the request.
type Refusal struct {
	Code    string
	Message string
	Path    string
	Stage   string
}

func (e *Refusal) Error() string {
	return fmt.Sprintf("%s at %s (%s): %s", e.Code, e.Path, e.Stage, e.Message)
}

type symbols struct {
	abiVersion, schemaVersion, features, engineVersion unsafe.Pointer
	requestV1, bufferFreeV1                            unsafe.Pointer
}

type library struct {
	handle unsafe.Pointer
	syms   symbols
}

func openLibrary(path string) (*library, error) {
	cpath := C.CString(path)
	defer C.free(unsafe.Pointer(cpath))
	handle := C.lf_dlopen(cpath)
	if handle == nil {
		message := C.GoString(C.lf_dlerror())
		if message == "" {
			message = "the loader gave no reason"
		}
		return nil, fmt.Errorf("cannot load %s: %s", path, message)
	}
	lib := &library{handle: handle}
	for name, target := range map[string]*unsafe.Pointer{
		"logifos_abi_version":    &lib.syms.abiVersion,
		"logifos_schema_version": &lib.syms.schemaVersion,
		"logifos_engine_version": &lib.syms.engineVersion,
		"logifos_features":       &lib.syms.features,
		"logifos_request_v1":     &lib.syms.requestV1,
		"logifos_buffer_free_v1": &lib.syms.bufferFreeV1,
	} {
		cname := C.CString(name)
		symbol := C.lf_dlsym(handle, cname)
		C.free(unsafe.Pointer(cname))
		if symbol == nil {
			return nil, fmt.Errorf("%s does not export %s", path, name)
		}
		*target = symbol
	}
	return lib, nil
}

// exchange sends one request and copies the reply out before the library
// frees it: the reply is freed by the same loaded library that allocated it.
func (l *library) exchange(request []byte) ([]byte, error) {
	var input *C.uint8_t
	if len(request) > 0 {
		buffer := C.CBytes(request)
		defer C.free(buffer)
		input = (*C.uint8_t)(buffer)
	}
	var out C.logifos_buffer
	status := C.lf_request(l.syms.requestV1, input, C.size_t(len(request)), &out)
	if status != 0 {
		return nil, &TransportError{Status: uint32(status)}
	}
	reply := C.GoBytes(unsafe.Pointer(out.ptr), C.int(out.len))
	C.lf_free(l.syms.bufferFreeV1, out)
	return reply, nil
}

// Runtime is one loaded engine library.
type Runtime struct {
	lib           *library
	path          string
	ABI           uint32
	Schema        uint32
	Features      uint64
	EngineVersion string
}

// defaultLibraryNames are the plain library names the system loader resolves
// when neither a path nor LOGIFOS_LIBRARY_PATH is given: the logifos-ffi
// cdylib's artifact name, then the portable-tier name.
func defaultLibraryNames() []string {
	switch runtime.GOOS {
	case "darwin":
		return []string{"liblogifos_ffi.dylib", "liblogifos.dylib"}
	case "windows":
		return []string{"logifos_ffi.dll", "logifos.dll"}
	default:
		return []string{"liblogifos_ffi.so", "liblogifos.so"}
	}
}

// New loads the engine library: the explicit path, else LOGIFOS_LIBRARY_PATH,
// else the platform's plain library name through the system loader. The ABI
// version, the schema version and the required feature bits are checked
// before any request.
func New(libraryPath string) (*Runtime, error) {
	if libraryPath == "" {
		libraryPath = os.Getenv("LOGIFOS_LIBRARY_PATH")
	}
	candidates := defaultLibraryNames()
	if libraryPath != "" {
		candidates = []string{libraryPath}
	}
	var lastErr error
	for _, path := range candidates {
		lib, err := openLibrary(path)
		if err != nil {
			lastErr = err
			continue
		}
		rt := &Runtime{lib: lib, path: path}
		rt.ABI = uint32(C.lf_u32(lib.syms.abiVersion))
		rt.Schema = uint32(C.lf_u32(lib.syms.schemaVersion))
		rt.Features = uint64(C.lf_u64(lib.syms.features))
		rt.EngineVersion = C.GoString(C.lf_cstr(lib.syms.engineVersion))
		if rt.ABI != 1 {
			return nil, &CompatibilityError{Message: fmt.Sprintf("unsupported ABI version: %d", rt.ABI)}
		}
		if rt.Schema != 1 {
			return nil, &CompatibilityError{Message: fmt.Sprintf("unsupported schema version: %d", rt.Schema)}
		}
		if rt.Features&requiredFeatures != requiredFeatures {
			return nil, &CompatibilityError{
				Message: fmt.Sprintf("native library lacks required features: %d", requiredFeatures),
			}
		}
		return rt, nil
	}
	return nil, fmt.Errorf("logifos: cannot load the native library: %w", lastErr)
}

// Path is the loaded library's path or plain name.
func (r *Runtime) Path() string { return r.path }

// Exchange sends one v1 request envelope (UTF-8 JSON) and returns the reply
// envelope bytes unchanged: OK includes JSON refusals.
func (r *Runtime) Exchange(request []byte) ([]byte, error) {
	return r.lib.exchange(request)
}
