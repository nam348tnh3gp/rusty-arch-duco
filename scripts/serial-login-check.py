#!/usr/bin/env python3
"""Đăng nhập vào VM qua unix socket (serial), chạy vài lệnh chẩn đoán và in kết quả.

QEMU: -chardev socket,id=ser,path=SOCK,server=on,wait=off -serial chardev:ser
Dùng: serial-login-check.py SOCK [user] [password]
Exit 0 = đăng nhập được và vào shell; 1 = lỗi (login loop, timeout...).
"""
import codecs
import re
import socket
import sys
import time

path = sys.argv[1]
user = sys.argv[2] if len(sys.argv) > 2 else "root"
password = sys.argv[3] if len(sys.argv) > 3 else "duco"

sock = socket.socket(socket.AF_UNIX)
for _ in range(60):
    try:
        sock.connect(path)
        break
    except OSError:
        time.sleep(1)
else:
    sys.exit("không kết nối được socket serial")
sock.settimeout(1)
buf = ""
pre = ""
dec = codecs.getincrementaldecoder("utf-8")("replace")
ANSI = re.compile(r"\x1b\][^\x07\x1b]*(\x07|\x1b\\)|\x1b\[[0-9;?]*[A-Za-z]")


def pump():
    global buf
    try:
        d = sock.recv(65536)
        if d:
            buf += ANSI.sub("", dec.decode(d))
    except socket.timeout:
        pass


def wait(pattern, timeout):
    """Chờ regex xuất hiện trong buffer; trả về match rồi cắt buffer tới đó."""
    global buf, pre
    end = time.time() + timeout
    while time.time() < end:
        pump()
        m = re.search(pattern, buf)
        if m:
            pre = buf[: m.start()]
            buf = buf[m.end():]
            return m
    return None


def send(s):
    sock.sendall(s.encode() + b"\r")


print(">> chờ login prompt", flush=True)
if not wait(r"login: ", 480):
    print("TIMEOUT: không thấy 'login:'\n--- cuối buffer ---\n" + buf[-2000:])
    sys.exit(1)
time.sleep(1)
send(user)
if not wait(r"[Pp]assword: ", 30):
    print("không thấy prompt Password\n" + buf[-1000:])
    sys.exit(1)
send(password)
print(">> đã gửi mật khẩu, chờ shell...", flush=True)

end = time.time() + 180
got_shell = False
while time.time() < end:
    pump()
    if re.search(r"\[\w+@[\w-]+ [^\]]*\][#$] ", buf):
        got_shell = True
        break
    if re.search(r"login: $", buf.replace("\r", "")) and "Password" not in buf[-200:]:
        break  # quay lại màn đăng nhập = login loop
    if "Login incorrect" in buf:
        break

print("---- output sau khi gửi mật khẩu ----\n" + buf[-1500:] + "\n--------------------------------------")
if not got_shell:
    print("❌ KHÔNG vào được shell (login loop / sai mật khẩu / timeout)")
    sys.exit(1)

print("✅ vào được shell, chạy chẩn đoán...", flush=True)
buf = ""
cmds = (
    "id; echo HOME=$HOME SHELL=$SHELL; "
    "systemctl is-active duco-firstboot duco-miner systemd-logind NetworkManager; "
    "systemctl --failed --no-pager; "
    "lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINT; df -h / /boot/efi; "
    "journalctl -b --no-pager -p warning | tail -40; "
    "journalctl -b --no-pager -u duco-firstboot -u duco-miner | tail -25; "
    "if systemctl cat lightdm >/dev/null 2>&1; then sleep 30; "
    "echo '--- LIGHTDM ---'; systemctl is-active lightdm; id miner; "
    "loginctl list-sessions --no-legend; "
    "journalctl -b --no-pager -u lightdm | tail -30; "
    "grep -nE 'return value|Running command|Logging to|Failed|rror|wrapper' /var/log/lightdm/lightdm.log | head -40; "
    "echo '--- lightdm.conf ---'; grep -v '^#' /etc/lightdm/lightdm.conf | grep -v '^$'; "
    "ls -la /etc/lightdm /usr/bin/lightdm-session 2>&1 | head -15; "
    "for c in startxfce4 xfce4-session xfwm4 xfdesktop xfce4-panel; do command -v $c || echo MISSING:$c; done; "
    "cat /usr/share/xsessions/xfce.desktop | head -12; head -30 /etc/lightdm/Xsession; "
    "tail -20 /var/log/lightdm/lightdm.log 2>&1; "
    "echo '--- X / SESSION ---'; ls /usr/share/xsessions; ls -la /home/miner; "
    "tail -30 /var/log/lightdm/x-0.log 2>&1; tail -40 /home/miner/.xsession-errors 2>&1; "
    "journalctl -b --no-pager -p err | tail -30; fi"
)
send(f"echo __S_$((1+1))__; ({cmds}) 2>&1; echo __E_$((1+1))__")
m = wait(r"__E_2__", 180)
print(pre if m else "(timeout khi chạy chẩn đoán)\n" + buf)
sys.exit(0)
