echo "-------- Generating assembly code --------"
RUSTFLAGS=-Awarnings cargo run --quiet -- -o hello.s hello.ox

echo "-------- Generating Binary --------"
riscv64-linux-gnu-gcc -nostdlib -static hello.s -o hello

echo "-------- Running --------"
qemu-riscv64 -L /usr/riscv64-linux-gnu hello
status=$?

echo "-------- Result --------"
echo $status
