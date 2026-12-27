// Starts the Copyard that is installed on this computer as an MCP server. The bundle has no copy of
// Copyard, because the clips belong to the one that is running.
"use strict";

const { spawn } = require("node:child_process");
const { existsSync } = require("node:fs");
const { homedir } = require("node:os");
const { delimiter, join } = require("node:path");

const places = {
  win32: [
    [process.env.LOCALAPPDATA, "Programs", "Copyard", "copyard.exe"],
    [process.env.ProgramFiles, "Copyard", "copyard.exe"],
  ],
  darwin: [
    ["/Applications", "Copyard.app", "Contents", "MacOS", "copyard"],
    [homedir(), "Applications", "Copyard.app", "Contents", "MacOS", "copyard"],
  ],
};

const name = process.platform === "win32" ? "copyard.exe" : "copyard";
const onPath = (process.env.PATH ?? "").split(delimiter).filter(Boolean).map((folder) => [folder, name]);
const program = [...(places[process.platform] ?? []), ...onPath]
  .filter(([first]) => first)
  .map((parts) => join(...parts))
  .find((file) => existsSync(file));

if (!program) {
  console.error("Copyard is not installed here. Get it from https://github.com/umutkocak/copyard/releases/latest");
  process.exit(1);
}

const server = spawn(program, ["mcp"], { stdio: "inherit", windowsHide: true });
server.on("error", (error) => {
  console.error(`Copyard could not be started: ${error.message}`);
  process.exit(1);
});
server.on("exit", (code) => process.exit(code ?? 1));
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => server.kill(signal));
}
