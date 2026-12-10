# Generates a tiny flat x86_64 binary (base 0x40000000) that prints and exits.
import struct
msg = b"Hello from flat userland!\n"
code_len = 30
lea_off = 10
disp = code_len - (lea_off + 7)
code = b''
code += b'\xB8\x01\x00\x00\x00'
code += b'\xBF\x01\x00\x00\x00'
code += b'\x48\x8D\x35' + struct.pack('<i', disp)
code += b'\xBA' + struct.pack('<I', len(msg))
code += b'\x0F\x05'
code += b'\x31\xFF'
code += b'\x31\xC0'
code += b'\x0F\x05'
open('hello.bin','wb').write(code+msg)
print('ok', len(code+msg))
