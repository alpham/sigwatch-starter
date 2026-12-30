const { Client } = require("./native.node");

function bpfAgent(socketPath = "/var/lib/bpf-agent/agent.sock") {
  const client = new Client(socketPath);

  return (req, res, next) => {
    const { remoteAddress = "", remotePort = 0 } = req.socket;
    const id = client.requestStart(remoteAddress, remotePort);
    res.once("close", () => client.requestEnd(id));
    next();
  };
}

module.exports = { bpfAgent };
