// Package bpfagent reports HTTP requests to bpf-agent.
package bpfagent

/*
#cgo CFLAGS: -I${SRCDIR}/../c
#cgo LDFLAGS: ${SRCDIR}/lib/libsdk_c.a -lm -ldl -lpthread
#include <stdlib.h>
#include "bpf_agent.h"
*/
import "C"

import (
	"log"
	"net"
	"net/http"
	"strconv"
	"unsafe"
)

const DefaultSocket = "/var/lib/bpf-agent/agent.sock"

// Middleware reports every request that next handles, over DefaultSocket.
func Middleware(next http.Handler) http.Handler {
	return MiddlewareWithSocket(DefaultSocket, next)
}

func MiddlewareWithSocket(socketPath string, next http.Handler) http.Handler {
	path := C.CString(socketPath)
	defer C.free(unsafe.Pointer(path))

	client := C.bpf_agent_start(path)
	if client == nil {
		log.Print("bpfagent: could not start, requests will not be reported")
		return next
	}

	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		id := requestStart(client, r.RemoteAddr)
		defer C.bpf_agent_request_end(client, id)
		next.ServeHTTP(w, r)
	})
}

func requestStart(client *C.bpf_agent, remoteAddr string) C.uint64_t {
	host, portText, _ := net.SplitHostPort(remoteAddr)
	port, _ := strconv.ParseUint(portText, 10, 16)

	cHost := C.CString(host)
	defer C.free(unsafe.Pointer(cHost))
	return C.bpf_agent_request_start(client, cHost, C.uint16_t(port))
}
