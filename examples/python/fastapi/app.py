import asyncio

from bpf_agent_sdk import BpfAgentMiddleware
from fastapi import FastAPI

app = FastAPI()
app.add_middleware(BpfAgentMiddleware)


@app.get("/")
async def index():
    return {"ok": True}


@app.get("/slow")
async def slow():
    await asyncio.sleep(3)
    return {"ok": True}


async def run(command):
    process = await asyncio.create_subprocess_shell(command)
    await process.wait()
    return {"ok": True}


@app.get("/shell")
async def shell():
    return await run("id")


@app.get("/shell-late")
async def shell_late():
    return await run("(sleep 2; id) &")
