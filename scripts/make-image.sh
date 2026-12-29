#!/bin/sh
# Builds a flashable image for wchisp. The program is linked to start at 0x0
# (link/memory.x), and wchisp writes the file from 0x0, so a plain binary works.
set -eu

ELF=target/riscv32imac-unknown-none-elf/release/rust-firmware
OUT=target/image.bin

cargo build --release
llvm-objcopy -O binary "$ELF" "$OUT"
ls -l "$OUT"
