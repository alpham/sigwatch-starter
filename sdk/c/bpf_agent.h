#ifndef BPF_AGENT_H
#define BPF_AGENT_H

#include <stdint.h>

typedef struct bpf_agent bpf_agent;

/* Returns NULL if the client could not start. The client lives until the process exits. */
bpf_agent *bpf_agent_start(const char *socket_path);

uint64_t bpf_agent_request_start(const bpf_agent *client, const char *host, uint16_t port);
void bpf_agent_request_end(const bpf_agent *client, uint64_t id);

#endif
