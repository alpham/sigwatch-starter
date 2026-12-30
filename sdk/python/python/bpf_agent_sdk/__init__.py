from ._native import Client


class BpfAgentMiddleware:
    def __init__(self, app, socket_path="/var/lib/bpf-agent/agent.sock"):
        self.app = app
        self.client = Client(socket_path)

    async def __call__(self, scope, receive, send):
        if scope["type"] != "http":
            await self.app(scope, receive, send)
            return

        host, port = scope.get("client") or ("", 0)
        request_id = self.client.request_start(host, port)

        try:
            await self.app(scope, receive, send)
        finally:
            self.client.request_end(request_id)
