#!/usr/bin/env bash
# boot-test.sh NAME [-t giây] -- <lệnh qemu...>
# Chạy QEMU, chờ 'login:' trên serial. Exit 0 = boot OK.
set -u
name=$1; shift
timeout=480
if [ "${1:-}" = -t ]; then timeout=$2; shift 2; fi
[ "${1:-}" = -- ] && shift
log=serial-$name.log
rm -f "$log" "qemu-$name.log"
"$@" -display none -serial "file:$log" >"qemu-$name.log" 2>&1 &
pid=$!
stop() { kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; }
for ((i = 1; i * 4 <= timeout; i++)); do
  if grep -q 'login:' "$log" 2>/dev/null; then
    stop; echo "✅ $name boot OK sau ~$((i * 4))s"; exit 0
  fi
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "❌ $name: QEMU thoát sớm"; cat "qemu-$name.log"; tail -40 "$log" 2>/dev/null; exit 1
  fi
  if [ $((i % 8)) -eq 0 ]; then
    echo "… $name đang boot ($((i * 4))s) — serial: $(tr -d '\000\r' < "$log" 2>/dev/null | tail -n 2 | tr '\n' '|' | cut -c1-200)"
  fi
  sleep 4
done
stop
echo "❌ $name không boot tới login sau ${timeout}s"; cat "qemu-$name.log"; tail -60 "$log" 2>/dev/null
exit 1
