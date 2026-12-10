#!/usr/bin/env python3
# Generate JC-OS tinyML model (v1, 13 bytes): 4xi8 weights, 4xi16le biases, i16le scale
import argparse, struct
p = argparse.ArgumentParser()
p.add_argument('out')
p.add_argument('--w', default='3,-2,1,4')
p.add_argument('--b', default='0,5,-3,2')
p.add_argument('--scale', type=int, default=16)
a = p.parse_args()
w = [int(x) for x in a.w.split(',')]
b = [int(x) for x in a.b.split(',')]
assert len(w)==4 and len(b)==4
data = struct.pack('<4b4hh', *w, *b, a.scale)
open(a.out,'wb').write(data)
print(f'wrote {a.out} ({len(data)} bytes): w={w} b={b} scale={a.scale}')
