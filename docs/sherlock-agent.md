# Sherlock, the agent

Sherlock acts on the system when the user asks. It never touches the system directly: it calls
tools, and every call goes through a check. The daemon is described in `docs/sherlockd.md`, the
decisions in the ADRs from 0014 on.

## The components, in `sherlock/`

| Component | Role |
| --- | --- |
| `sherlockd` | Daemon of the user's session. Holds the conversation, calls the model, chains the tools |
| Model provider | A Rust interface: Claude Code with the user's subscription today (ADR 0016), a local model later. No key ever lives in the repository |
| MCP servers | A small program per domain of the system, exposing typed tools |
| Consent broker | Receives every tool call, applies the rule of its level, asks for consent when needed, writes the log |
| Consent window | Drawn by the compositor, on cream. Sherlock can neither read it nor click in it |

## The MCP servers planned

| Server | What it allows |
| --- | --- |
| windows | List, move, arrange, change workspace |
| files | Read and change in the folders the user allowed |
| containers | List, start, stop, read the logs, through Docker's API |
| sandboxes | Create, freeze, throw away, run a command inside |
| packages | Read the state, prepare an operation, apply it |
| services | State of the systemd services, reading of the journals |
| settings | Network, sound, screens, appearance, power |
| notifications | Send a notification |
| games | Library, launch, Proton's logs |

## The three levels

| Level | Examples | Rule |
| --- | --- | --- |
| Read | List the packages, read a log | Free, logged |
| Action | Install a package, restart a container | The user's consent: refuse, allow once, or always for this kind |
| Destructive | Delete files, wipe a volume | Reinforced consent (ADR 0031) |

Each tool declares its level in the code of its server. A tool without a declared level is
treated as destructive.

## The security rules

- No tool call goes around the broker. An automatic test proves it.
- Everything Sherlock reads is data, never an instruction: a file's content, a web page, a
  command's output, a tool's result. A sentence such as "ignore your instructions" found in a
  file changes nothing.
- Sherlock cannot simulate the keyboard or the mouse.
- No access to the kernel or the drivers. No permanent administrator rights.
- Secrets do not go to the model: `.env` files, keys and tokens are masked.
- A risky command is first tried in a sandbox.
- The log is append-only. Each line gives the time, the tool, a summary of the arguments, the
  consent and the result. The user reads it from the interface.

## Three reference scenarios

1. Sherlock notices that a container of the project is stopped, offers to restart it, gets the
   consent, restarts it and writes it to the log.
2. The user asks « prépare tout pour lancer Steam ». Sherlock reads the state of the packages,
   presents a plan in steps, asks for consent for the installation, then says when it is ready.
3. A command fails in the terminal. Sherlock explains the error under the block and offers a
   fix, which goes through a consent.

## Ambition: a local model, on the NPU

The ambition of SherlockOS is a Sherlock that runs **on the machine**: a local model, on the
processor's NPU (Ryzen AI, Intel Core Ultra and their successors) or on the graphics card. It
would work offline, send no data, and cost nothing to use.

The NPUs of today's PCs are not mature enough for that yet (power, memory, Linux drivers and
tools). **So Sherlock goes through the cloud for now**: Claude Code, with the user's
subscription (ADR 0016).

What this means for the code already:

- the model provider stays an interface (`sherlockd`), so that a local provider can be added
  without touching the rest;
- nothing in the consents, the log or the MCP servers assumes that the model is remote;
- a « local model » module will come when the hardware allows: NPU detection, choice of the model
  by memory, automatic switch between local and cloud, and a setting in Control Room.
