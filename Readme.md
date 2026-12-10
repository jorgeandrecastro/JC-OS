# JC-OS  Bare-Metal Operating System Kernel

A minimalist x86_64 operating system kernel written in Rust (`no_std`), booted via `bootloader` 0.9.x.  
**JC-OS v0.4 — Andre Edition** | License: Apache-2.0

![Tiny Kernel](assets/tinykernel.png)

## What it is

JC-OS is a hobby bare-metal kernel: VGA shell, RAM filesystem, auth, RTC, PS/2 keyboard/mouse, async executor, and Ring 3 userland (syscalls + flat/ELF loader).

## Documentation

- [Features](docs/features.md)
- [Architecture](docs/architecture.md)
- [Getting started (build, run, login)](docs/getting-started.md)
- [Shell commands](docs/shell.md)
- [Components (internals)](docs/components.md)
- [Troubleshooting & bug fixes](docs/troubleshooting.md)
- [Roadmap & security](docs/roadmap.md)
- [Robotics/AI direction](docs/robotics-ai.md)
- [Benchmark vs Linux](docs/benchmark.md)

## Quick start

```bash
rustup toolchain install nightly-2023-08-01 --component rust-src --component llvm-tools-preview
cargo install bootimage --version 0.10.3 --locked
cargo +nightly-2023-08-01 bootimage
qemu-system-x86_64 -drive format=raw,file=target/x86_64-jc-os/debug/bootimage-jc-os.bin -serial stdio
```

Login: `andre` / `admin123`. Try: `help`, `ls`, `mkdir home`, `cd home`, `mouse`, `run`.

## Project layout

```text
src/        kernel (gdt, interrupts, memory, fs, shell, syscalls, user, drivers/)
tools/      ai_bridge.py
docs/       detailed documentation
x86_64-jc-os.json
```

## Contributing

Issues and pull requests are welcome.

## Userland

- `run` : programme Ring 3 intégré (test).
- `run demo` : binaire flat embarqué (console write + exit).
- `run <path>` : exécute un binaire flat/ELF64 depuis le RAMFS.
- `loadbin <name> <size>` + `tools/loadbin.py` : charge un binaire brut via serial.

Syscalls: `exit`, `write`, `read`, `open`, `close` (voir [Shell/Userland](docs/shell.md)).  
Exemple FS depuis userland: `loadbin demo_file.bin 152` puis `run demo_file.bin` puis `cat hello.txt`.

## Direction (focus)

JC-OS se recentre sur la niche où un tiny kernel peut battre Linux: **robotique + IA embarquée déterministe** (latence/jitter/boot/surface d'attaque). Voir [docs/robotics-ai.md](docs/robotics-ai.md).

Démo intégrée: `rt` / `control [ms]` (tick 1kHz PIT, stats jitter, boucle sensor -> tinyML int8 -> PID), IPC capteur/actuateur (`inject`/`act`), modèle tinyML chargeable (`ml load /models/pid.bin`).
